import SwiftUI

struct UsageSourceSettings: View {
    let source: UsageSource
    let reload: () -> Void
    @State private var secret = ""
    @State private var budget = ""
    @State private var saved = false
    @State private var failed = false
    @State private var hasKey = false

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(source.guidance).fixedSize(horizontal: false, vertical: true)
            if source.requiresKey {
                HStack {
                    SecureField(hasKey ? L10n.t("Replace saved key") : L10n.t("Paste your key"), text: $secret)
                        .textFieldStyle(.roundedBorder).frame(maxWidth: 300)
                    if hasKey {
                        Button(L10n.t("Remove key")) {
                            failed = !source.removeKey()
                            if !failed {
                                hasKey = false
                                saved = false
                                secret = ""
                                reload()
                            }
                        }
                    }
                }
                Text(L10n.t("Stored in your login keychain. Switching off removes this key."))
                    .foregroundStyle(.secondary)
            }
            if source != .jetBrains {
                HStack(spacing: 6) {
                    Text(L10n.t("Monthly budget"))
                    TextField(L10n.t("None"), text: $budget)
                        .textFieldStyle(.roundedBorder).frame(width: 104)
                    Text(source.unit)
                    Button(L10n.t("Save"), action: save)
                        .disabled(amount == nil || (source.requiresKey && !hasKey && trimmedKey.isEmpty))
                    if saved { Text(L10n.t("Saved")).foregroundStyle(.green) }
                }
                if source == .openRouter {
                    Text(L10n.t("A key limit takes priority over this budget."))
                }
                if failed { Text(L10n.t("Could not update Keychain.")).foregroundStyle(.orange) }
                if amount == nil { Text(L10n.t("Enter a positive number or leave it blank.")).foregroundStyle(.orange) }
            }
        }
        .onAppear {
            hasKey = source.hasKey
            let value = UserDefaults.standard.double(forKey: source.budgetKey)
            budget = value > 0 ? String(value) : ""
        }
        .onChange(of: secret) { if !secret.isEmpty { saved = false } }
        .onChange(of: budget) { saved = false }
        .onDisappear { secret = "" }
    }

    private var trimmedKey: String { secret.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var amount: Double? {
        let text = budget.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return 0 }
        guard let value = Double(text.replacingOccurrences(of: ",", with: ".")),
              value.isFinite, value > 0 else { return nil }
        return value
    }

    private func save() {
        guard let amount else { return }
        if source.requiresKey && !trimmedKey.isEmpty {
            guard !trimmedKey.contains(where: { $0.isWhitespace }), source.saveKey(trimmedKey) else { failed = true; return }
            hasKey = true
            secret = ""
        }
        UserDefaults.standard.set(amount, forKey: source.budgetKey)
        failed = false
        saved = true
        reload()
    }
}
