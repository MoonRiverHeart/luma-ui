import AVFoundation
import Foundation
import UniformTypeIdentifiers

/// AVFoundation owns demuxing, playback and seek decisions. Only HTTP byte
/// delivery is delegated so every request carries the source and app identity.
final class VideoResourceLoader: NSObject, AVAssetResourceLoaderDelegate, URLSessionDataDelegate, @unchecked Sendable {
    private final class Transfer {
        let request: AVAssetResourceLoadingRequest
        let start: Int64
        let end: Int64?
        let source: Int
        let remaining: Int
        var responseEnd: Int64?
        var received: Int64 = 0

        init(_ request: AVAssetResourceLoadingRequest, start: Int64, end: Int64?, source: Int, remaining: Int) {
            self.request = request
            self.start = start
            self.end = end
            self.source = source
            self.remaining = remaining
        }
    }

    // Both delegates run on the same serial queue. No decoding, disk cache,
    // shared cookies, or unbounded response buffers on the main thread.
    private let queue = DispatchQueue(label: "dev.luma.video.http", qos: .userInitiated)
    private let sources: [URL]
    private var session: URLSession!
    private var active: [URLSessionDataTask: Transfer] = [:]
    private var preferred = 0
    private var contentLength: Int64?
    private var stopped = false

    init?(sources: [URL], configuration: URLSessionConfiguration = .ephemeral) {
        self.sources = sources.filter(Self.allowed)
        guard !self.sources.isEmpty else { return nil }
        super.init()
        let callbacks = OperationQueue()
        callbacks.maxConcurrentOperationCount = 1
        callbacks.underlyingQueue = queue
        configuration.httpCookieStorage = nil
        configuration.httpShouldSetCookies = false
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.timeoutIntervalForRequest = 8
        session = URLSession(configuration: configuration, delegate: self, delegateQueue: callbacks)
    }

    func asset() -> AVURLAsset {
        // Keep the signed query untouched and out of AVFoundation's asset URL.
        let asset = AVURLAsset(url: URL(string: "luma-video://stream/\(UUID().uuidString).mp4")!)
        asset.resourceLoader.setDelegate(self, queue: queue)
        return asset
    }

    func stop() {
        queue.async {
            guard !self.stopped else { return }
            self.stopped = true
            self.session.invalidateAndCancel()
            self.active.removeAll()
        }
    }

    private static func allowed(_ url: URL) -> Bool {
        url.scheme == "https" && url.host?.lowercased().hasSuffix(".bilivideo.com") == true
            && url.user == nil && url.password == nil && url.port == nil && url.fragment == nil
    }

    private func request(_ url: URL, _ transfer: Transfer) -> URLRequest {
        var req = URLRequest(url: url)
        req.setValue("https://www.bilibili.com/", forHTTPHeaderField: "Referer")
        req.setValue("Mozilla/5.0 LumaUI/0.4.1", forHTTPHeaderField: "User-Agent")
        req.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        let end = transfer.end.map { String($0 - 1) } ?? ""
        req.setValue("bytes=\(transfer.start)-\(end)", forHTTPHeaderField: "Range")
        return req
    }

    func resourceLoader(_ resourceLoader: AVAssetResourceLoader,
                        shouldWaitForLoadingOfRequestedResource loading: AVAssetResourceLoadingRequest) -> Bool {
        guard !stopped, loading.request.url?.scheme == "luma-video" else { return false }
        load(loading, source: preferred, remaining: sources.count - 1)
        return true
    }

    private func load(_ loading: AVAssetResourceLoadingRequest, source: Int, remaining: Int) {
        guard !loading.isCancelled && !loading.isFinished else { return }
        let data = loading.dataRequest
        let start = max(data?.currentOffset ?? 0, data?.requestedOffset ?? 0)
        var end: Int64?
        if let data {
            if !data.requestsAllDataToEndOfResource {
                let (limit, overflow) = data.requestedOffset.addingReportingOverflow(Int64(data.requestedLength))
                if !overflow { end = limit }
            }
        } else {
            end = 2 // Metadata probe. A response header gives us the full length.
        }
        if let length = contentLength {
            describe(loading, length: length)
            if data == nil || start >= length { loading.finishLoading(); return }
        }
        if let end, start >= end { loading.finishLoading(); return }
        let part = Transfer(loading, start: start, end: end, source: source, remaining: remaining)
        let task = session.dataTask(with: request(sources[source], part))
        active[task] = part
        task.resume()
    }

    private func describe(_ loading: AVAssetResourceLoadingRequest, length: Int64) {
        guard let info = loading.contentInformationRequest else { return }
        info.contentType = UTType.mpeg4Movie.identifier
        info.contentLength = length
        info.isByteRangeAccessSupported = true
    }

    func resourceLoader(_ resourceLoader: AVAssetResourceLoader, didCancel loading: AVAssetResourceLoadingRequest) {
        if let task = active.first(where: { $0.value.request === loading })?.key {
            active.removeValue(forKey: task)
            task.cancel()
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest redirected: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        guard let task = task as? URLSessionDataTask, let part = active[task],
              let url = redirected.url, Self.allowed(url) else {
            completionHandler(nil)
            return
        }
        completionHandler(request(url, part))
    }

    // Accept only the requested bytes of the same file, including on failover.
    func urlSession(_ session: URLSession, dataTask task: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let part = active[task], let http = response as? HTTPURLResponse,
              http.statusCode == 206,
              let header = http.value(forHTTPHeaderField: "Content-Range"),
              header.hasPrefix("bytes ") else {
            completionHandler(.cancel)
            retry(task, error: URLError(.badServerResponse))
            return
        }
        let numbers = header.dropFirst(6).split(whereSeparator: { $0 == "-" || $0 == "/" })
        guard numbers.count == 3, let first = Int64(numbers[0]), let last = Int64(numbers[1]),
              let size = Int64(numbers[2]), first == part.start, last >= first, last < size,
              last < (part.end ?? size), contentLength == nil || contentLength == size else {
            completionHandler(.cancel)
            retry(task, error: URLError(.cannotParseResponse))
            return
        }
        contentLength = size
        preferred = part.source
        part.responseEnd = last + 1
        describe(part.request, length: size)
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask task: URLSessionDataTask, didReceive data: Data) {
        guard let part = active[task], let last = part.responseEnd else { return }
        guard Int64(data.count) <= last - part.start - part.received else {
            task.cancel()
            retry(task, error: URLError(.badServerResponse))
            return
        }
        part.received += Int64(data.count)
        if !part.request.isCancelled { part.request.dataRequest?.respond(with: data) }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let task = task as? URLSessionDataTask, let part = active[task] else { return }
        guard error == nil, let end = part.responseEnd, part.start + part.received == end else {
            retry(task, error: error ?? URLError(.networkConnectionLost))
            return
        }
        active.removeValue(forKey: task)
        guard !part.request.isCancelled else { return }
        if let size = contentLength, end < min(size, part.end ?? size), part.request.dataRequest != nil {
            load(part.request, source: part.source, remaining: part.remaining)
        } else {
            part.request.finishLoading()
        }
    }

    private func retry(_ task: URLSessionDataTask, error: Error) {
        guard let part = active.removeValue(forKey: task), !part.request.isCancelled, !stopped else { return }
        if part.remaining > 0 {
            load(part.request, source: (part.source + 1) % sources.count, remaining: part.remaining - 1)
        } else {
            part.request.finishLoading(with: error)
        }
    }
}
