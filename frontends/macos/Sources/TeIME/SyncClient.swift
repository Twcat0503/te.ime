import Dispatch
import Foundation
import SettingsModel

final class SyncClient: @unchecked Sendable {
    let programURL: URL
    let imeDirURL: URL

    init(programURL: URL, imeDirURL: URL) {
        self.programURL = programURL
        self.imeDirURL = imeDirURL
    }

    func status() async throws -> SyncStatus {
        let out = try await run(args: ["status", "--json"], stdinText: nil)
        return try SyncModel.parseStatus(out)
    }

    func groupExists(isHub: Bool, target: String, serverSecret: String) async throws -> Bool {
        if isHub {
            let out = try await run(
                args: ["group-exists", "hub", target, "--stdin-secrets", "--json"],
                stdinText: "\(serverSecret)\n")
            return try SyncModel.parseGroupExists(out)
        } else {
            let out = try await run(
                args: ["group-exists", "folder", target, "--json"],
                stdinText: nil)
            return try SyncModel.parseGroupExists(out)
        }
    }

    func setup(
        isHub: Bool, target: String, serverSecret: String, passphrase: String
    ) async throws -> SyncSetupResult {
        if isHub {
            let out = try await run(
                args: ["setup", "hub", target, "--stdin-secrets", "--json"],
                stdinText: "\(serverSecret)\n\(passphrase)\n")
            return try SyncModel.parseSetup(out)
        } else {
            let out = try await run(
                args: ["setup", "folder", target, "--stdin-secrets", "--json"],
                stdinText: "\(passphrase)\n")
            return try SyncModel.parseSetup(out)
        }
    }

    func syncNow() async throws -> SyncReport {
        let out = try await run(args: ["now", "--json"], stdinText: nil)
        return try SyncModel.parseReport(out)
    }

    func saveConfig(
        settings: Bool, keymaps: Bool, customWords: Bool, learned: Bool, localSpec: String
    ) async throws -> SyncOptions {
        let flag = { (b: Bool) in b ? "on" : "off" }
        let out = try await run(
            args: [
                "config", "set",
                "--settings", flag(settings),
                "--keymaps", flag(keymaps),
                "--custom-words", flag(customWords),
                "--learned", flag(learned),
                "--local-settings", localSpec,
                "--json",
            ],
            stdinText: nil)
        return try SyncModel.parseOptions(out)
    }

    func setAutostart(enabled: Bool, every: UInt64) async throws -> SyncMessageResult {
        let args =
            enabled
            ? ["autostart", "enable", "--every", "\(every)", "--json"]
            : ["autostart", "disable", "--json"]
        let out = try await run(args: args, stdinText: nil)
        return try SyncModel.parseMessage(out)
    }

    func forget() async throws -> SyncMessageResult {
        let out = try await run(args: ["forget", "--json"], stdinText: nil)
        return try SyncModel.parseMessage(out)
    }

    private func run(args: [String], stdinText: String?) async throws -> String {
        let executable = programURL
        let imePath = imeDirURL.path
        return try await Task.detached(priority: .userInitiated) {
            let process = Process()
            process.executableURL = executable
            process.arguments = ["--ime-dir", imePath] + args

            let stdoutPipe = Pipe()
            let stderrPipe = Pipe()
            process.standardOutput = stdoutPipe
            process.standardError = stderrPipe

            var stdinPipe: Pipe?
            if stdinText != nil {
                let pipe = Pipe()
                process.standardInput = pipe
                stdinPipe = pipe
            } else {
                process.standardInput = FileHandle.nullDevice
            }

            try process.run()

            if let stdinPipe, let stdinText {
                if let data = stdinText.data(using: .utf8) {
                    try stdinPipe.fileHandleForWriting.write(contentsOf: data)
                }
                try? stdinPipe.fileHandleForWriting.close()
            }

            // Drain stdout and stderr concurrently before waitUntilExit() to avoid pipe deadlocks.
            let group = DispatchGroup()
            var stdoutData = Data()
            var stderrData = Data()

            group.enter()
            DispatchQueue.global(qos: .userInitiated).async {
                stdoutData = stdoutPipe.fileHandleForReading.readDataToEndOfFile()
                group.leave()
            }
            group.enter()
            DispatchQueue.global(qos: .userInitiated).async {
                stderrData = stderrPipe.fileHandleForReading.readDataToEndOfFile()
                group.leave()
            }

            process.waitUntilExit()
            group.wait()

            let stdoutStr = String(data: stdoutData, encoding: .utf8) ?? ""
            if !stdoutStr.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return stdoutStr
            }
            let stderrStr = String(data: stderrData, encoding: .utf8)?.trimmingCharacters(
                in: .whitespacesAndNewlines)
            throw SyncModelError(
                stderrStr?.isEmpty == false ? stderrStr! : "te-sync 未回傳資料（exit \(process.terminationStatus)）")
        }.value
    }
}
