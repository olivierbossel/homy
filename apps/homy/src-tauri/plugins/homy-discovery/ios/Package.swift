// swift-tools-version:5.5
import PackageDescription

let package = Package(
    name: "tauri-plugin-homy-discovery",
    platforms: [.macOS(.v11), .iOS(.v15)],
    products: [
        .library(
            name: "tauri-plugin-homy-discovery",
            type: .static,
            targets: ["tauri-plugin-homy-discovery"])
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api"),
    ],
    targets: [
        .target(
            name: "tauri-plugin-homy-discovery",
            dependencies: [
                .byName(name: "Tauri"),
            ],
            path: "Sources/HomyDiscovery")
    ]
)
