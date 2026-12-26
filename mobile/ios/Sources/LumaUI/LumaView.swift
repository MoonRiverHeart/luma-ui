import UIKit
import AVKit
import UniformTypeIdentifiers
import AVFoundation
import PhotosUI
import LumaCore

/// The full view is painted. Controls respect the window's safe area.
public final class LumaView: UIView {
    private let handle: UInt32
    private let desktop: Bool
    public var onFullscreenChange: ((Bool) -> Void)?
    private var fullscreen = false
    private var wake: DispatchWorkItem?
    private var interactionLink: CADisplayLink?
    private var interactionUntil: CFTimeInterval = 0
    private var framePending = false

    @objc private func interactionFrame() {
        if CACurrentMediaTime() >= interactionUntil {
            interactionLink?.invalidate()
            interactionLink = nil
        }
        if framePending {
            framePending = false
            setNeedsDisplay()
        }
    }

    private func scheduleInteraction() {
        interactionUntil = CACurrentMediaTime() + 0.35
        if interactionLink == nil {
            let link = CADisplayLink(target: self, selector: #selector(interactionFrame))
            link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
            link.add(to: .main, forMode: .common)
            interactionLink = link
        }
        framePending = true
    }

    public var onDarkModeChange: ((Bool) -> Void)?
    private var dark = false
    private var audio: AVAudioEngine?
    private var player: AVPlayer?
    private var movie: AVPlayerLayer?
    private var videoSource: VideoResourceLoader?
    private var playerURL = [CChar](repeating: 0, count: 4096)
    private var clipboard = [UInt8](repeating: 0, count: 4096)

    private func reportVideo() {
        guard let player, let item = player.currentItem else { return }
        if item.status == .failed || player.status == .failed {
            luma_video_status(handle, 0, 0, 4)
            removePlayer()
            return
        }
        guard movie?.isReadyForDisplay == true else { return }
        let t = player.currentTime().seconds
        let duration = item.duration.seconds
        guard t.isFinite, duration.isFinite else { return }
        let paused = player.timeControlStatus == .paused
        let state: Int32 = paused ? (t >= duration - 0.1 ? 3 : 2) : 1
        luma_video_status(handle, t, duration, state)
    }

    private func syncPlayer() {
        let full = luma_video_fullscreen(handle) != 0
        if fullscreen != full {
            fullscreen = full
            onFullscreenChange?(full)
        }
        let top = full ? 0 : CGFloat(luma_video_top(handle))
        let bottom = CGFloat(luma_video_bottom(handle))
        guard full || top > 0, let host = layer.superlayer, window != nil else {
            removePlayer()
            return
        }
        if player == nil {
            guard luma_take_video(handle, &playerURL, 4096) > 0 else { return }
            var sources = [URL(string: String(cString: playerURL))].compactMap { $0 }
            while luma_take_video_backup(handle, &playerURL, 4096) > 0 {
                if let url = URL(string: String(cString: playerURL)) { sources.append(url) }
            }
            guard let source = VideoResourceLoader(sources: sources) else {
                luma_video_status(handle, 0, 0, 4)
                setNeedsDisplay()
                return
            }
            videoSource = source
            let native = AVPlayer(playerItem: AVPlayerItem(asset: source.asset()))
            let video = AVPlayerLayer(player: native)
            video.backgroundColor = UIColor.black.cgColor
            video.videoGravity = .resizeAspect
            host.insertSublayer(video, below: layer)
            movie = video
            player = native
            native.volume = luma_video_volume(handle)
            native.play()
        }
        guard let player else { return }
        let gain = luma_video_volume(handle)
        if player.volume != gain { player.volume = gain }
        let left = CGFloat(luma_video_left(handle))
        let area = CGRect(x: left, y: top, width: max(0, bounds.width - left),
                          height: max(0, bounds.height - top - bottom))
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        movie?.frame = layer.convert(area, to: host)
        CATransaction.commit()
        let cmd = luma_video_command(handle)
        if cmd == -2 {
            if let item = player.currentItem, player.currentTime().seconds >= item.duration.seconds - 0.1 {
                player.seek(to: .zero)
            }
            player.play()
        } else if cmd == -1 {
            player.pause()
        } else if cmd >= 0 {
            player.seek(to: CMTime(value: Int64(cmd), timescale: 1000)) { [weak self] _ in
                DispatchQueue.main.async { self?.setNeedsDisplay() }
            }
        }
        if cmd != -3 { setNeedsDisplay() }
    }

    private func removePlayer() {
        player?.pause()
        videoSource?.stop()
        videoSource = nil
        movie?.removeFromSuperlayer()
        movie = nil
        player = nil
    }

    private func syncAudio() {
        guard luma_playing(handle) != 0 else {
            audio?.stop()
            audio = nil
            return
        }
        guard audio == nil else { return }
        let engine = AVAudioEngine()
        let id = handle
        let pcm = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 32000,
                                channels: 1, interleaved: false)!
        let source = AVAudioSourceNode(format: pcm) { _, _, count, buffers in
            let buffer = UnsafeMutableAudioBufferListPointer(buffers)[0]
            guard let bytes = buffer.mData, buffer.mDataByteSize >= count * 2 else { return -1 }
            luma_audio_read(id, bytes.assumingMemoryBound(to: Int16.self), Int(count))
            return noErr
        }
        engine.attach(source)
        engine.connect(source, to: engine.mainMixerNode,
                       format: AVAudioFormat(standardFormatWithSampleRate: 32000, channels: 1))
        do {
            try engine.start()
            audio = engine
        } catch {
            luma_audio_failed(id)
        }
    }

    public override convenience init(frame: CGRect) {
        self.init(frame: frame, videoOnly: false)
    }

    public enum Edition {
        case demo, video, moments, desktop
    }

    public convenience init(frame: CGRect, videoOnly: Bool) {
        self.init(frame: frame, edition: videoOnly ? .video : .demo)
    }

    public init(frame: CGRect, edition: Edition) {
        desktop = edition == .desktop
        switch edition {
        case .demo: handle = luma_create()
        case .video: handle = luma_create_video()
        case .moments: handle = luma_create_moments()
        case .desktop:
            let path = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?.path ?? ""
            handle = path.withCString { luma_create_desktop($0) }
        }
        super.init(frame: frame)
        isMultipleTouchEnabled = true
        isOpaque = false
        contentMode = .redraw
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(suspendView),
                           name: UIApplication.didEnterBackgroundNotification, object: nil)
        center.addObserver(self, selector: #selector(resumeView),
                           name: UIApplication.willEnterForegroundNotification, object: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    deinit {
        wake?.cancel()
        audio?.stop()
        videoSource?.stop()
        movie?.removeFromSuperlayer()
        luma_destroy(handle)
    }

    @objc private func suspendView() {
        interactionLink?.invalidate()
        interactionLink = nil
        framePending = false
        if fullscreen { fullscreen = false; onFullscreenChange?(false) }
        removePlayer()
        wake?.cancel()
        audio?.stop()
        audio = nil
        luma_suspend(handle)
    }

    @objc private func resumeView() { setNeedsDisplay() }

    public override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { suspendView() } else { resumeView() }
    }

    public override func safeAreaInsetsDidChange() {
        super.safeAreaInsetsDidChange()
        setNeedsDisplay()
    }

    private func updateInsets(_ scale: CGFloat) {
        var safe = bounds.inset(by: safeAreaInsets)
        // SwiftUI can zero the view's own insets when ignoring safe areas.
        if let window, !window.safeAreaLayoutGuide.layoutFrame.isEmpty {
            safe = safe.intersection(convert(window.safeAreaLayoutGuide.layoutFrame, from: window))
        }
        guard !safe.isEmpty else { return }
        func px(_ distance: CGFloat) -> UInt32 { UInt32(ceil(max(0, distance) * scale)) }
        luma_set_safe_insets(handle, px(safe.minX - bounds.minX), px(safe.minY - bounds.minY),
                             px(bounds.maxX - safe.maxX), px(bounds.maxY - safe.maxY))
    }

    public override func draw(_ rect: CGRect) {
        wake?.cancel()
        let scale = contentScaleFactor
        let w = Int((bounds.width * scale).rounded())
        let h = Int((bounds.height * scale).rounded())
        guard w > 0, h > 0, w <= 16384, h <= 16384 else { return }
        updateInsets(scale)
        reportVideo()
        guard let ptr = luma_render(handle, UInt32(w), UInt32(h), Float(scale)) else { return }
        let isDark = ptr[0] < 128
        if dark != isDark {
            dark = isDark
            DispatchQueue.main.async { [weak self] in self?.onDarkModeChange?(isDark) }
        }

        // UIKit may retain the image after draw returns. Snapshot the Rust buffer.
        let data = Data(bytes: ptr, count: w * h * 4) as CFData
        guard let provider = CGDataProvider(data: data),
              let image = CGImage(width: w, height: h, bitsPerComponent: 8,
                                  bitsPerPixel: 32, bytesPerRow: w * 4,
                                  space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                                  provider: provider, decode: nil, shouldInterpolate: false,
                                  intent: .defaultIntent) else { return }
        UIImage(cgImage: image, scale: scale, orientation: .up).draw(in: bounds, blendMode: .copy, alpha: 1)
        let copied = luma_take_copy(handle, &clipboard, 4096)
        if copied > 0 {
            UIPasteboard.general.string = String(decoding: clipboard.prefix(copied), as: UTF8.self)
        }
        let request = luma_take_image_request(handle)
        let count = desktop ? luma_take_desktop_intent(handle, &clipboard, 4096) : 0
        if count > 0 {
            let target = String(decoding: clipboard.prefix(count), as: UTF8.self)
            DispatchQueue.main.async { [weak self] in self?.openDesktopTarget(target) }
        }
        if request != 0 {
            DispatchQueue.main.async { [weak self] in self?.chooseImage(camera: request == 2) }
        }
        syncAudio()
        if player != nil || fullscreen || luma_video_top(handle) > 0 {
            DispatchQueue.main.async { [weak self] in self?.syncPlayer() }
        }
        let delay = luma_delay(handle)
        guard delay >= 0 else { return }
        if delay == 0 && interactionLink != nil {
            framePending = true
            return
        }
        let task = DispatchWorkItem { [weak self] in self?.setNeedsDisplay() }
        wake = task
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(Int(delay)), execute: task)
    }

    private func send(_ touches: Set<UITouch>, phase: UInt32) {
        for touch in touches {
            let point = touch.location(in: self)
            let x = Float(point.x * contentScaleFactor)
            let y = Float(point.y * contentScaleFactor)
            let finger = UInt32(truncatingIfNeeded: ObjectIdentifier(touch).hashValue)
            if luma_touch(handle, phase, finger, x, y) != 0 {
                if desktop && phase == 1 && (window?.screen.maximumFramesPerSecond ?? 60) > 60 {
                    scheduleInteraction()
                } else {
                    setNeedsDisplay()
                }
            }
        }
    }

    public override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 0) }
    public override func touchesMoved(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 1) }
    public override func touchesEnded(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 2) }
    public override func touchesCancelled(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 3) }
}

extension LumaView: UIDocumentPickerDelegate {
    private func openDesktopTarget(_ target: String) {
        if target.hasPrefix("edit:") {
            let dialog = UIAlertController(title: "编辑", message: nil, preferredStyle: .alert)
            dialog.addTextField { $0.text = String(target.dropFirst(5)) }
            dialog.addAction(UIAlertAction(title: "取消", style: .cancel))
            dialog.addAction(UIAlertAction(title: "完成", style: .default) { [weak self, weak dialog] _ in
                guard let self = self, let value = dialog?.textFields?.first?.text else { return }
                let data = Array(value.utf8) + [UInt8(0)]
                luma_desktop_commit(self.handle, data, data.count - 1)
                self.setNeedsDisplay()
            })
            window?.rootViewController?.present(dialog, animated: true)
        } else if target == "audio" || target == "video" {
            let type: UTType = target == "audio" ? .audio : .movie
            let picker = UIDocumentPickerViewController(forOpeningContentTypes: [type], asCopy: true)
            picker.delegate = self
            window?.rootViewController?.present(picker, animated: true)

        }
    }

    public func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let first = urls.first else { return }
        let player = AVPlayerViewController()
        player.player = AVPlayer(url: first)
        window?.rootViewController?.present(player, animated: true) { player.player?.play() }
    }
}

extension LumaView: PHPickerViewControllerDelegate, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    public func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
    }

    public func imagePickerController(_ picker: UIImagePickerController,
                                      didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
        picker.dismiss(animated: true)
        if let image = info[.originalImage] as? UIImage { loadSample(image) }
    }

    private func chooseImage(camera: Bool) {
        guard var host = window?.rootViewController else { return }
        while let presented = host.presentedViewController { host = presented }
        if camera && UIImagePickerController.isSourceTypeAvailable(.camera) {
            let picker = UIImagePickerController()
            picker.sourceType = .camera
            picker.delegate = self
            host.present(picker, animated: true)
            return
        }
        var config = PHPickerConfiguration()
        config.filter = .images
        config.selectionLimit = 1
        let picker = PHPickerViewController(configuration: config)
        picker.delegate = self
        host.present(picker, animated: true)
    }

    public func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        results.first?.itemProvider.loadObject(ofClass: UIImage.self) { [weak self] object, _ in
            guard let image = object as? UIImage else { return }
            DispatchQueue.main.async { self?.loadSample(image) }
        }
    }

    private func loadSample(_ image: UIImage) {
        let width = image.size.width * image.scale
        let height = image.size.height * image.scale
        guard width > 0, height > 0 else { return }
        let scale = min(1, sqrt((desktop ? 2097152 : 8388608) / (width * height)), 16384 / max(width, height))
        let w = max(1, Int(width * scale)), h = max(1, Int(height * scale))
        guard let dst = luma_image_buffer(handle, UInt32(w), UInt32(h)),
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let canvas = CGContext(data: dst, width: w, height: h, bitsPerComponent: 8,
                                     bytesPerRow: w * 4, space: space,
                                     bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return }
        canvas.translateBy(x: 0, y: CGFloat(h))
        canvas.scaleBy(x: 1, y: -1)
        UIGraphicsPushContext(canvas)
        image.draw(in: CGRect(x: 0, y: 0, width: w, height: h))
        UIGraphicsPopContext()
        setNeedsDisplay()
    }
}
