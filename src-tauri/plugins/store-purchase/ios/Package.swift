// swift-tools-version:5.5

import PackageDescription

let package = Package(
    name: "tauri-plugin-store-purchase",
    platforms: [
        .macOS(.v10_13),
        .iOS(.v15),
    ],
    products: [
        .library(
            name: "tauri-plugin-store-purchase",
            type: .static,
            targets: ["tauri-plugin-store-purchase"]),
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api")
    ],
    targets: [
        .target(
            name: "tauri-plugin-store-purchase",
            dependencies: [
                .byName(name: "Tauri")
            ],
            path: "Sources")
    ]
)
