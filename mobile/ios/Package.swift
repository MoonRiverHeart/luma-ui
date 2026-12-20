// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "LumaUI",
    platforms: [.iOS(.v15)],
    products: [.library(name: "LumaUI", targets: ["LumaUI"])],
    targets: [
        .binaryTarget(name: "LumaCore", path: "LumaCore.xcframework"),
        .target(name: "LumaUI", dependencies: ["LumaCore"], resources: [.copy("OFL.txt")],
                linkerSettings: [.linkedFramework("Security")])
    ]
)
