import SwiftUI
import LumaUI

struct Gallery: UIViewRepresentable {
    func makeUIView(context: Context) -> LumaView { LumaView(frame: .zero) }
    func updateUIView(_ view: LumaView, context: Context) {}
}

@main
struct LumaDemoApp: App {
    var body: some Scene {
        WindowGroup {
            if #available(iOS 16.0, *) {
                Gallery().ignoresSafeArea(.container)
                    .statusBarHidden(true)
                    .persistentSystemOverlays(.hidden)
            } else {
                Gallery().ignoresSafeArea(.container).statusBar(hidden: true)
            }
        }
    }
}
