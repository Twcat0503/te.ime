// swift-tools-version: 5.10
import PackageDescription

// Build with frontends/macos/build.sh: it builds the Rust static library first and passes
// its directory to the linker, then assembles TeIME.app. HintLayout (popup geometry) and
// SettingsModel (settings window choices) need no AppKit, so their tests run with `swift test`
// (see CONTRIBUTING.md).
let package = Package(
    name: "TeIME",
    platforms: [.macOS(.v13)],
    targets: [
        .systemLibrary(name: "CTeIME", path: "Sources/CTeIME"),
        .target(name: "HintLayout", path: "Sources/HintLayout"),
        .target(name: "KeyMapping", path: "Sources/KeyMapping"),
        .target(name: "SettingsModel", path: "Sources/SettingsModel"),
        .executableTarget(
            name: "TeIME",
            dependencies: ["CTeIME", "HintLayout", "KeyMapping", "SettingsModel"],
            path: "Sources/TeIME",
            linkerSettings: [.linkedFramework("InputMethodKit")]
        ),
        .testTarget(name: "HintLayoutTests", dependencies: ["HintLayout"], path: "Tests/HintLayoutTests"),
        .testTarget(name: "KeyMappingTests", dependencies: ["KeyMapping"], path: "Tests/KeyMappingTests"),
        .testTarget(
            name: "SettingsModelTests", dependencies: ["SettingsModel"], path: "Tests/SettingsModelTests"),
        .testTarget(name: "InstallUpdateTests", path: "Tests/InstallUpdateTests"),
    ]
)
