// swift-tools-version: 5.10
import PackageDescription

// Build with frontends/macos/build.sh: it builds the Rust static library first and passes
// its directory to the linker, then assembles TeIME.app.
let package = Package(
    name: "TeIME",
    platforms: [.macOS(.v13)],
    targets: [
        .systemLibrary(name: "CTeIME", path: "Sources/CTeIME"),
        .executableTarget(
            name: "TeIME",
            dependencies: ["CTeIME"],
            path: "Sources/TeIME",
            linkerSettings: [.linkedFramework("InputMethodKit")]
        ),
    ]
)
