import SettingsModel
import SwiftUI

/// What the settings file has that cannot be used, at the top of every page.
struct ProblemsSection: SettingsRows {
    @ObservedObject var store: SettingsStore
    @State private var showingProblems = false

    var body: some View {
        if !store.problems.isEmpty {
            Section {
                HStack(spacing: 8) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(.yellow)
                        .accessibilityHidden(true)
                    Text(verbatim: SettingsText.problemsSummary(count: store.problems.count))
                    Spacer()
                    button("查看…") { showingProblems = true }
                }
                .alert(
                    Text(verbatim: SettingsText.problemsSummary(count: store.problems.count)),
                    isPresented: $showingProblems
                ) {
                    Button {
                        store.openSettingsFile()
                    } label: {
                        Text(verbatim: "開啟設定檔")
                    }
                    Button(role: .cancel) {
                    } label: {
                        Text(verbatim: "關閉")
                    }
                } message: {
                    Text(verbatim: SettingsText.problemsDetail(store.problems))
                }
            }
        }
    }
}
