// swift-tools-version:5.5
// What Phone backup decides, apart from PhotoKit and the network, so it can be tested on a Mac
// with `swift test`.
import PackageDescription

let package = Package(
    name: "HomyPhotosCore",
    platforms: [.macOS(.v11), .iOS(.v15)],
    products: [.library(name: "HomyPhotosCore", targets: ["HomyPhotosCore"])],
    targets: [
        .target(name: "HomyPhotosCore"),
        .testTarget(name: "HomyPhotosCoreTests", dependencies: ["HomyPhotosCore"]),
    ]
)
