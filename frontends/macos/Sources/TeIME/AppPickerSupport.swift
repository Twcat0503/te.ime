import AppKit
import Foundation
import UniformTypeIdentifiers

struct ResolvedAppInfo: Identifiable, Hashable {
    let id: String
    let name: String
    let icon: NSImage?
    let isBuiltIn: Bool
}

func friendlyAppName(for appId: String) -> String {
    if !appId.contains("*"),
        let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: appId)
    {
        return FileManager.default.displayName(atPath: url.path)
    }
    return appId
}

func resolveAppInfo(for pattern: String, isBuiltIn: Bool) -> ResolvedAppInfo {
    if !pattern.contains("*"),
        let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: pattern)
    {
        let name = FileManager.default.displayName(atPath: url.path)
        let icon = NSWorkspace.shared.icon(forFile: url.path)
        return ResolvedAppInfo(id: pattern, name: name, icon: icon, isBuiltIn: isBuiltIn)
    }
    return ResolvedAppInfo(id: pattern, name: pattern, icon: nil, isBuiltIn: isBuiltIn)
}

func runningRegularApps(isBuiltIn: (String) -> Bool) -> [ResolvedAppInfo] {
    let ownId = Bundle.main.bundleIdentifier?.lowercased()
    var seen = Set<String>()
    var apps: [ResolvedAppInfo] = []
    for app in NSWorkspace.shared.runningApplications where app.activationPolicy == .regular {
        guard let bundleId = app.bundleIdentifier, !bundleId.isEmpty else { continue }
        let lower = bundleId.lowercased()
        if lower == ownId || !seen.insert(lower).inserted {
            continue
        }
        let name = app.localizedName?.isEmpty == false ? app.localizedName! : bundleId
        let icon = app.icon
            ?? NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId).map {
                NSWorkspace.shared.icon(forFile: $0.path)
            }
        apps.append(
            ResolvedAppInfo(
                id: bundleId, name: name, icon: icon, isBuiltIn: isBuiltIn(bundleId)))
    }
    return apps.sorted {
        $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
    }
}

@MainActor
func chooseApplicationsPanel() -> [String] {
    let panel = NSOpenPanel()
    panel.canChooseFiles = true
    panel.canChooseDirectories = false
    panel.allowsMultipleSelection = true
    panel.allowedContentTypes = [.applicationBundle]
    panel.directoryURL = URL(fileURLWithPath: "/Applications")
    panel.prompt = "加入"
    guard panel.runModal() == .OK else { return [] }
    return panel.urls.compactMap { Bundle(url: $0)?.bundleIdentifier }
}

func bundleIdentifier(fromDropProviders providers: [NSItemProvider], onFound: @escaping @MainActor (String) -> Void)
    -> Bool
{
    var accepted = false
    for provider in providers where provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
        accepted = true
        provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { item, _ in
            let url: URL? =
                if let data = item as? Data {
                    URL(dataRepresentation: data, relativeTo: nil)
                } else if let direct = item as? URL {
                    direct
                } else if let nsurl = item as? NSURL {
                    nsurl as URL
                } else {
                    nil
                }
            guard let url, let bundleId = Bundle(url: url)?.bundleIdentifier else { return }
            Task { @MainActor in
                onFound(bundleId)
            }
        }
    }
    return accepted
}

@MainActor
func choosePluginFolderPanel() -> URL? {
    let panel = NSOpenPanel()
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.allowsMultipleSelection = false
    panel.prompt = "選擇外掛資料夾"
    guard panel.runModal() == .OK else { return nil }
    return panel.url
}

func folderURL(fromDropProviders providers: [NSItemProvider], onFound: @escaping @MainActor (URL) -> Void)
    -> Bool
{
    guard let provider = providers.first(where: { $0.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) })
    else { return false }
    provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { item, _ in
        let url: URL? =
            if let data = item as? Data {
                URL(dataRepresentation: data, relativeTo: nil)
            } else if let direct = item as? URL {
                direct
            } else if let nsurl = item as? NSURL {
                nsurl as URL
            } else {
                nil
            }
        guard let url else { return }
        Task { @MainActor in
            onFound(url)
        }
    }
    return true
}
