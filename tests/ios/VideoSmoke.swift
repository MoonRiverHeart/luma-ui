// This test uses actual AVFoundation on the Apple builder. No Bilibili account,
// network or third-party media. Generate the silent test pattern with
// ffmpeg -f lavfi -i testsrc2=size=240x136:rate=12:duration=4 -an -c:v libx264
//   -profile:v baseline -pix_fmt yuv420p -g 12 -crf 26 -movflags +faststart range.mp4
import AVFoundation
import Foundation

private final class CDN: URLProtocol {
    static let bytes = try! Data(contentsOf: URL(fileURLWithPath: "tests/ios/range.mp4"))
    static let lock = NSLock()
    static var rejected = false
    static var partial = false

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        let url = request.url!
        precondition(url.query == "sig=a%2Fb%3D")
        precondition(request.value(forHTTPHeaderField: "Cookie") == nil)
        precondition(request.value(forHTTPHeaderField: "Referer") == "https://www.bilibili.com/")
        precondition(request.value(forHTTPHeaderField: "User-Agent")?.hasPrefix("Mozilla/5.0 LumaUI/") == true)
        let range = request.value(forHTTPHeaderField: "Range")!
        precondition(range.hasPrefix("bytes="))
        if url.host == "primary.bilivideo.com" {
            Self.lock.lock()
            Self.rejected = true
            Self.lock.unlock()
            let response = HTTPURLResponse(url: url, statusCode: 403, httpVersion: nil, headerFields: nil)!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocolDidFinishLoading(self)
            return
        }
        let bounds = range.dropFirst(6).split(separator: "-", omittingEmptySubsequences: false)
        let first = Int(bounds[0])!
        let size = Self.bytes.count
        let last = min(Int(bounds[1]) ?? size - 1, size - 1, first + 8191)
        precondition(first <= last)
        if first > 0 {
            Self.lock.lock()
            Self.partial = true
            Self.lock.unlock()
        }
        let response = HTTPURLResponse(url: url, statusCode: 206, httpVersion: nil, headerFields: [
            "Content-Type": "video/mp4", "Accept-Ranges": "bytes",
            "Content-Length": String(last - first + 1),
            "Content-Range": "bytes \(first)-\(last)/\(size)"
        ])!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Self.bytes.subdata(in: first..<(last + 1)))
        client?.urlProtocolDidFinishLoading(self)
    }
}

@main
struct VideoSmoke {
    static func main() {
        DispatchQueue.global().asyncAfter(deadline: .now() + 35) {
            fatalError("AVFoundation timed out")
        }
        DispatchQueue.global().async {
            let config = URLSessionConfiguration.ephemeral
            config.protocolClasses = [CDN.self]
            let sources = ["primary", "backup"].map { URL(string: "https://\($0).bilivideo.com/clip.mp4?sig=a%2Fb%3D")! }
            let loader = VideoResourceLoader(sources: sources, configuration: config)!
            let generator = AVAssetImageGenerator(asset: loader.asset())
            generator.requestedTimeToleranceBefore = .zero
            generator.requestedTimeToleranceAfter = .zero
            do {
                for second in [0, 3, 1] {
                    var actual = CMTime.invalid
                    let frame = try generator.copyCGImage(at: CMTime(value: Int64(second), timescale: 1),
                                                          actualTime: &actual)
                    precondition(frame.width == 240 && frame.height == 136 && abs(actual.seconds - Double(second)) < 0.1)
                    print("Decoded MP4 frame at \(actual.seconds)s")
                }
            } catch {
                fatalError("Failed to decode test pattern: \(error)")
            }
            loader.stop()
            CDN.lock.lock()
            precondition(CDN.rejected && CDN.partial)
            CDN.lock.unlock()
            print("AVFoundation video smoke test passed (403 fallback, range delivery, forward/backward seeks)")
            exit(0)
        }
        dispatchMain()
    }
}
