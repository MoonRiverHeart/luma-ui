import SwiftUI
import LumaUI

struct Gallery: UIViewRepresentable {
    @Binding var dark: Bool
    func makeUIView(context: Context) -> LumaView {
        let view = LumaView(frame: .zero)
        view.onDarkModeChange = { dark = $0 }
        return view
    }
    func updateUIView(_ view: LumaView, context: Context) {}
}

@main
struct LumaDemoApp: App {
    @State private var dark = false
    var body: some Scene {
        WindowGroup {
            Gallery(dark: $dark)
                .ignoresSafeArea(.container)
                .preferredColorScheme(dark ? .dark : .light)
        }
    }
}
