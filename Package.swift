// swift-tools-version:5.9
//
// Root manifest so SwiftPM consumers can depend on this repository by git URL:
//
//   .package(url: "https://github.com/wmetcalf/rosetta-squint", from: "1.2.0")
//
// and then use any of the products RosettaSquint, RosettaSquintDecode or
// RosettaSquintHash. The targets point into the per-product packages under
// hash/swift, decode/swift and squint/swift, which remain the place to build,
// test and develop each port (their CI runs there). Keep the dependency pins
// below in step with those three manifests.
import PackageDescription

let package = Package(
    name: "RosettaSquint",
    platforms: [
        // swift-png 4.x requires macOS 10.15+.
        .macOS(.v10_15),
    ],
    products: [
        .library(name: "RosettaSquint", targets: ["RosettaSquint"]),
        .library(name: "RosettaSquintDecode", targets: ["RosettaSquintDecode"]),
        .library(name: "RosettaSquintHash", targets: ["RosettaSquintHash"]),
    ],
    dependencies: [
        .package(url: "https://github.com/tayloraswift/swift-png", "4.0.0"..<"4.4.0"),
        .package(url: "https://github.com/swiftwasm/WasmKit", exact: "0.1.6"),
        // Pin swift-system below 1.5.0: its IORing.swift fails to compile under
        // newer Swift parsers. WasmKit allows >= 1.3.0.
        .package(url: "https://github.com/apple/swift-system", "1.3.0"..<"1.5.0"),
    ],
    targets: [
        // --- hash ---
        .target(
            name: "RosettaSquintHash",
            dependencies: [
                .product(name: "PNG", package: "swift-png"),
            ],
            path: "hash/swift/RosettaSquintHash/Sources/RosettaSquintHash"
        ),

        // --- decode ---
        .systemLibrary(
            name: "Cjpeg",
            path: "decode/swift/RosettaSquintDecode/Sources/Cjpeg",
            pkgConfig: "libturbojpeg",
            providers: [.apt(["libturbojpeg0-dev"]), .brew(["jpeg-turbo"])]
        ),
        .systemLibrary(
            name: "Cwebp",
            path: "decode/swift/RosettaSquintDecode/Sources/Cwebp",
            pkgConfig: "libwebp",
            providers: [.apt(["libwebp-dev"]), .brew(["webp"])]
        ),
        .systemLibrary(
            name: "Ctiff",
            path: "decode/swift/RosettaSquintDecode/Sources/Ctiff",
            pkgConfig: "libtiff-4",
            providers: [.apt(["libtiff-dev"]), .brew(["libtiff"])]
        ),
        .target(
            name: "RosettaSquintDecode",
            dependencies: [
                .product(name: "PNG", package: "swift-png"),
                "Cjpeg",
                "Cwebp",
                "Ctiff",
                .product(name: "WasmKit", package: "WasmKit"),
                .product(name: "WasmKitWASI", package: "WasmKit"),
            ],
            path: "decode/swift/RosettaSquintDecode/Sources/RosettaSquintDecode",
            resources: [
                .copy("Resources/libheif_decode.wasm")
            ]
        ),

        // --- squint (umbrella) ---
        .target(
            name: "RosettaSquint",
            dependencies: ["RosettaSquintHash", "RosettaSquintDecode"],
            path: "squint/swift/RosettaSquint/Sources/RosettaSquint"
        ),
    ]
)
