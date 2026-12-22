// swift-tools-version:5.5
import PackageDescription

let package = Package(
    name: "tauri-plugin-homy-photos",
    platforms: [.macOS(.v11), .iOS(.v15)],
    products: [
        .library(
            name: "tauri-plugin-homy-photos",
            type: .static,
            targets: ["tauri-plugin-homy-photos"])
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api"),
        .package(name: "HomyPhotosCore", path: "Core"),
    ],
    targets: [
        .target(
            name: "tauri-plugin-homy-photos",
            dependencies: [
                .byName(name: "Tauri"),
                .product(name: "HomyPhotosCore", package: "HomyPhotosCore"),
            ],
            path: "Sources/HomyPhotos")
    ]
)
