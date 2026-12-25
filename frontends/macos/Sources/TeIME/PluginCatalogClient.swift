import Dispatch
import Foundation
import SettingsModel

struct PluginCatalogClientError: LocalizedError, Sendable {
    let message: String

    init(_ message: String) {
        self.message = message
    }

    var errorDescription: String? { message }
}

struct ProcessOutput: Sendable {
    let stdout: String
    /// Without surrounding white space.
    let stderr: String
    let status: Int32
}

enum PluginCatalogClient {
    /// Release builds run only the helper inside the bundle; the override is for debug builds.
    static func findHelperURL() throws -> URL {
        #if DEBUG
            if let custom = ProcessInfo.processInfo.environment["TE_PLUGIN_BIN"], !custom.isEmpty {
                let url = URL(fileURLWithPath: custom)
                if FileManager.default.isExecutableFile(atPath: url.path) {
                    return url
                }
                throw PluginCatalogClientError("TE_PLUGIN_BIN 指向的檔案不存在或無法執行：\(custom)")
            }
        #endif

        let helperURL = Bundle.main.bundleURL
            .appendingPathComponent("Contents", isDirectory: true)
            .appendingPathComponent("Helpers", isDirectory: true)
            .appendingPathComponent("te-plugin")
        if FileManager.default.isExecutableFile(atPath: helperURL.path) {
            return helperURL
        }
        throw PluginCatalogClientError("找不到 te-plugin")
    }

    static func run(helperURL: URL, imeDirURL: URL, arguments: [String]) async throws -> String {
        let output = try await runProcess(
            executableURL: helperURL, arguments: ["--ime-dir", imeDirURL.path] + arguments,
            environment: nil)
        if !output.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return output.stdout
        }
        if !output.stderr.isEmpty {
            throw PluginCatalogClientError(output.stderr)
        }
        throw PluginCatalogClientError("te-plugin 沒有回應（結束碼 \(output.status)）")
    }

    /// Waits on a Dispatch thread, so the main thread keeps serving keys. Without an
    /// `environment` the process gets the one of te.ime.
    static func runProcess(
        executableURL: URL, arguments: [String], environment: [String: String]?
    ) async throws -> ProcessOutput {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                let process = Process()
                process.executableURL = executableURL
                process.arguments = arguments
                if let environment {
                    process.environment = environment
                }
                process.standardInput = FileHandle.nullDevice

                let stdoutPipe = Pipe()
                let stderrPipe = Pipe()
                process.standardOutput = stdoutPipe
                process.standardError = stderrPipe

                do {
                    try process.run()
                } catch {
                    continuation.resume(
                        throwing: PluginCatalogClientError(
                            "無法執行 \(executableURL.lastPathComponent)：\(error.localizedDescription)")
                    )
                    return
                }

                final class DataBox: @unchecked Sendable {
                    var data = Data()
                }

                let group = DispatchGroup()
                let stdoutBox = DataBox()
                let stderrBox = DataBox()

                group.enter()
                DispatchQueue.global(qos: .utility).async {
                    stdoutBox.data = stdoutPipe.fileHandleForReading.readDataToEndOfFile()
                    group.leave()
                }

                group.enter()
                DispatchQueue.global(qos: .utility).async {
                    stderrBox.data = stderrPipe.fileHandleForReading.readDataToEndOfFile()
                    group.leave()
                }

                process.waitUntilExit()
                group.wait()

                let stdout = String(data: stdoutBox.data, encoding: .utf8) ?? ""
                let stderr = (String(data: stderrBox.data, encoding: .utf8) ?? "")
                    .trimmingCharacters(in: .whitespacesAndNewlines)

                continuation.resume(
                    returning: ProcessOutput(
                        stdout: stdout, stderr: stderr, status: process.terminationStatus))
            }
        }
    }

    static func fetchCatalog(imeDirURL: URL, catalogURL: String?) async throws -> CatalogResponse {
        let helper = try findHelperURL()
        var args = ["catalog"]
        if let catalogURL, !catalogURL.isEmpty, catalogURL != CatalogModel.officialCatalogURL {
            args.append(contentsOf: ["--catalog", catalogURL])
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try CatalogModel.parseCatalog(output)
    }

    static func checkUpdate(imeDirURL: URL) async throws -> UpdateCheck {
        let helper = try findHelperURL()
        let output = try await run(
            helperURL: helper, imeDirURL: imeDirURL, arguments: ["check-update", "--json"])
        return try UpdateModel.parse(output)
    }

    static func updateChannel(imeDirURL: URL, set channel: UpdateChannel?) async throws
        -> UpdateChannel
    {
        let helper = try findHelperURL()
        var args = ["update-channel"]
        if let channel {
            args.append(channel.rawValue)
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try UpdateModel.parseChannel(output)
    }

    /// nil when the user has not chosen.
    static func autoUpdate(imeDirURL: URL, set auto: AutoUpdate?) async throws -> AutoUpdate? {
        let helper = try findHelperURL()
        var args = ["auto-update"]
        if let auto {
            args.append(auto.rawValue)
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try UpdateModel.parseAuto(output)
    }

    /// The daily check, which te-plugin skips unless it is chosen and due.
    static func backgroundUpdate(imeDirURL: URL, metered: Bool) async throws -> UpdateCheck? {
        let helper = try findHelperURL()
        var args = ["background-update"]
        if metered {
            args.append("--metered")
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try UpdateModel.parseBackground(output)
    }

    static func downloadUpdate(imeDirURL: URL) async throws -> UpdateDownload {
        let helper = try findHelperURL()
        let output = try await run(
            helperURL: helper, imeDirURL: imeDirURL, arguments: ["download-update", "--json"])
        return try UpdateModel.parseDownload(output)
    }

    static func installFromCatalog(
        imeDirURL: URL,
        id: String,
        catalogURL: String?,
        overwrite: Bool
    ) async throws -> CatalogInstallResult {
        let helper = try findHelperURL()
        var args = ["install", id]
        if let catalogURL, !catalogURL.isEmpty, catalogURL != CatalogModel.officialCatalogURL {
            args.append(contentsOf: ["--catalog", catalogURL])
        }
        if overwrite {
            args.append("--overwrite")
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try CatalogModel.parseInstall(output)
    }

    static func inspectSource(
        imeDirURL: URL,
        spec: String,
        sha256: String?
    ) async throws -> InspectedSource {
        let helper = try findHelperURL()
        var args = ["inspect-source", spec]
        if let sha256, !sha256.isEmpty {
            args.append(contentsOf: ["--sha256", sha256])
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try CatalogModel.parseInspectedSource(output)
    }

    static func installSource(
        imeDirURL: URL,
        spec: String,
        sha256: String,
        overwrite: Bool
    ) async throws -> CatalogInstallResult {
        let helper = try findHelperURL()
        var args = ["install-source", spec, "--sha256", sha256]
        if overwrite {
            args.append("--overwrite")
        }
        args.append("--json")
        let output = try await run(helperURL: helper, imeDirURL: imeDirURL, arguments: args)
        return try CatalogModel.parseInstall(output)
    }
}
