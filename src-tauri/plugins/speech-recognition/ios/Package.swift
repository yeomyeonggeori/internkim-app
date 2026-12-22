// swift-tools-version:5.5

import PackageDescription

let package = Package(
    name: "tauri-plugin-speech-recognition",
    platforms: [
        .macOS(.v10_13),
        .iOS(.v15),
    ],
    products: [
        .library(
            name: "tauri-plugin-speech-recognition",
            type: .static,
            targets: ["tauri-plugin-speech-recognition"]),
    ],
    dependencies: [
        .package(name: "Tauri", path: "../.tauri/tauri-api")
    ],
    targets: [
        .target(
            name: "tauri-plugin-speech-recognition",
            dependencies: [
                .byName(name: "Tauri")
            ],
            path: "Sources")
    ]
)
