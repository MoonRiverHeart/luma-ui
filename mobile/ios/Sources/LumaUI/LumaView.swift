import UIKit
import LumaCore

/// The full view is painted. Controls respect the window's safe area.
public final class LumaView: UIView {
    private let handle = luma_create()
    private var wake: DispatchWorkItem?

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
