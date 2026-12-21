// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Hush",
    platforms: [
        .macOS(.v15)
    ],
    products: [
        .executable(name: "Hush", targets: ["HushApp"]),
        .library(name: "HushCore", targets: ["HushCore"]),
        .library(name: "HushMarkdown", targets: ["HushMarkdown"]),
        .library(name: "HushVim", targets: ["HushVim"])
    ],
    targets: [
        .target(
            name: "HushCore",
            dependencies: [],
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .target(
            name: "HushMarkdown",
            dependencies: ["HushCore"],
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .target(
            name: "HushVim",
            dependencies: ["HushCore"],
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .executableTarget(
            name: "HushApp",
            dependencies: ["HushCore", "HushMarkdown", "HushVim"],
            linkerSettings: [
                .linkedFramework("AppKit"),
                .linkedFramework("SwiftUI"),
                .linkedFramework("Carbon")
            ]
        ),
        .testTarget(
            name: "HushTests",
            dependencies: ["HushCore", "HushMarkdown", "HushVim"]
        )
    ]
)
