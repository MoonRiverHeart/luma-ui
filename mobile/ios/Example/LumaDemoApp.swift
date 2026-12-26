import SwiftUI
import LumaUI

struct Gallery: UIViewRepresentable {
    @Binding var dark: Bool
    @Binding var fullscreen: Bool
    func makeUIView(context: Context) -> LumaView {
        #if LUMA_DESKTOP
        let view = LumaView(frame: .zero, edition: .desktop)
        #elseif LUMA_MOMENTS
        let view = LumaView(frame: .zero, edition: .moments)
        #elseif LUMA_VIDEO
        let view = LumaView(frame: .zero, videoOnly: true)
        #else
        let view = LumaView(frame: .zero)
        #endif
        view.onFullscreenChange = { fullscreen = $0 }
        view.onDarkModeChange = { dark = $0 }
        return view
    }
    func updateUIView(_ view: LumaView, context: Context) {}
}

@main
struct LumaDemoApp: App {
    @State private var dark = false
    @State private var fullscreen = false
    var body: some Scene {
        WindowGroup {
            Gallery(dark: $dark, fullscreen: $fullscreen)
                .statusBarHidden(fullscreen)
                .ignoresSafeArea(.container)
                .preferredColorScheme(dark ? .dark : .light)
        }
    }
}
