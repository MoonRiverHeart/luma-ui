import UIKit
import PhotosUI
import LumaCore

/// The full view is painted. Controls respect the window's safe area.
public final class LumaView: UIView {
    private let handle = luma_create()
    private var wake: DispatchWorkItem?
    public var onDarkModeChange: ((Bool) -> Void)?
    private var dark = false

    public override init(frame: CGRect) {
        super.init(frame: frame)
        isMultipleTouchEnabled = false
        isOpaque = true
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
        luma_destroy(handle)
    }

    @objc private func suspendView() {
        wake?.cancel()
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
        UIImage(cgImage: image, scale: scale, orientation: .up).draw(in: bounds)
        if luma_take_image_request(handle) != 0 {
            DispatchQueue.main.async { [weak self] in self?.chooseImage() }
        }
        let delay = luma_delay(handle)
        guard delay >= 0 else { return }
        let task = DispatchWorkItem { [weak self] in self?.setNeedsDisplay() }
        wake = task
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(Int(delay)), execute: task)
    }

    private func send(_ touches: Set<UITouch>, phase: UInt32) {
        guard let point = touches.first?.location(in: self) else { return }
        let x = Float(point.x * contentScaleFactor)
        let y = Float(point.y * contentScaleFactor)
        if luma_touch(handle, phase, 0, x, y) != 0 { setNeedsDisplay() }
    }

    public override func touchesBegan(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 0) }
    public override func touchesMoved(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 1) }
    public override func touchesEnded(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 2) }
    public override func touchesCancelled(_ t: Set<UITouch>, with e: UIEvent?) { send(t, phase: 3) }
}

extension LumaView: PHPickerViewControllerDelegate {
    private func chooseImage() {
        guard var host = window?.rootViewController else { return }
        while let presented = host.presentedViewController { host = presented }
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
        let scale = min(1, sqrt(8388608 / (width * height)), 16384 / max(width, height))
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
