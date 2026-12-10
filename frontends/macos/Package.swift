// swift-tools-version: 5.10
import PackageDescription

// Build with frontends/macos/build.sh: it builds the Rust static library first and passes
// its directory to the linker, then assembles TeIME.app. HintLayout holds the popup geometry
// without AppKit, so its tests run with `swift test` (see CONTRIBUTING.md).
let package = Package(
    name: "TeIME",
    platforms: [.macOS(.v13)],
    targets: [
        .systemLibrary(name: "CTeIME", path: "Sources/CTeIME"),
        .target(name: "HintLayout", path: "Sources/HintLayout"),
        .executableTarget(
            name: "TeIME",
            dependencies: ["CTeIME", "HintLayout"],
            path: "Sources/TeIME",
            linkerSettings: [.linkedFramework("InputMethodKit")]
        ),
        .testTarget(name: "HintLayoutTests", dependencies: ["HintLayout"], path: "Tests/HintLayoutTests"),
    ]
)
