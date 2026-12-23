import Foundation

/// What one release changed, in the app's own words.
struct ReleaseNote: Equatable {
    /// Matched against `CFBundleShortVersionString`, so it has to be exactly
    /// the string `MARKETING_VERSION` is set to.
    let version: String
    /// One line under the title. What this release is *about*.
    let headline: String
    let changes: [Change]

    /// A title carries the change; the detail is optional, so a small fix can
    /// be a single line rather than a line padded out to match its neighbours.
    struct Change: Equatable {
        let title: String
        let detail: String

        init(title: String, detail: String = "") {
            self.title = title
            self.detail = detail
        }
    }
}

/// The release history the app ships with.
///
/// Written here rather than fetched: it has to be there on a
/// first launch with no network, and it belongs to the build it describes.
/// Add an entry here whenever `MARKETING_VERSION` is bumped.
enum ReleaseNotes {
    static var all: [ReleaseNote] {
        [
            ReleaseNote(
                version: "1.1.0",
                headline: L10n.t("A redesigned panel, seven new usage sources, and Windows."),
                changes: [
                    ReleaseNote.Change(
                        title: L10n.t("Every account at a glance"),
                        detail: L10n.t("The menu bar panel is now a grid of compact cards, each with its percentage. Pick one and its limits open below.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Clearer account setup"),
                        detail: L10n.t("Settings shows which accounts are connected and what each one still needs.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Seven more usage sources"),
                        detail: L10n.t("OpenRouter, OpenAI API, Anthropic API, Warp, JetBrains AI / Junie, Cline and Mistral Vibe. All start off; add the ones you use in Settings → Accounts.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Antigravity quotas are back"),
                        detail: L10n.t("Antigravity’s limits are read again.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Leftover for Windows"),
                        detail: L10n.t("The same panel, now next to the clock on Windows 10 and 11. Download it from the GitHub releases page.")
                    ),
                ]
            ),
            ReleaseNote(
                version: "1.0.2",
                headline: L10n.t("GLM usage for cprov users."),
                changes: [
                    ReleaseNote.Change(
                        title: L10n.t("Reads the Z.ai key behind a cprov profile"),
                        detail: L10n.t("Switching Claude Code between providers with cprov? Leftover now finds the GLM Coding Plan key in your cprov profile when no other tool holds it. macOS asks once for access to it.")
                    ),
                ]
            ),
            ReleaseNote(
                version: "1.0.1",
                headline: L10n.t("A maintenance release."),
                changes: [
                    ReleaseNote.Change(
                        title: L10n.t("Updates through Homebrew"),
                        detail: L10n.t("Installed with Homebrew? brew upgrade --cask leftover brings each new version.")
                    ),
                ]
            ),
            ReleaseNote(
                version: "1.0.0",
                headline: L10n.t("The first release."),
                changes: [
                    ReleaseNote.Change(
                        title: L10n.t("Your limits in the menu bar"),
                        detail: L10n.t("Click the menu bar item for a panel with a ring for every connected account.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Read from the tools already signed in"),
                        detail: L10n.t("Claude Code, Codex, Cursor, Antigravity, Copilot, Grok, OpenCode and more, each read from the sign-in already on this Mac. Leftover never asks for a password.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Details when you want them"),
                        detail: L10n.t("Hover a ring for its limits and when they reset, open More for the full card and the sessions running, and click a ring to read it again.")
                    ),
                    ReleaseNote.Change(
                        title: L10n.t("Told when a limit resets or runs out"),
                        detail: L10n.t("Notifications in Settings chooses which you want.")
                    ),
                ]
            ),
        ]
    }

    /// The note worth showing on this launch, if there is one.
    ///
    /// `notes` is a parameter so the rule can be tested against a fixed history
    /// rather than against whatever the app happens to ship this week.
    static func unseen(in version: String,
                       lastSeen: String?,
                       notes: [ReleaseNote] = ReleaseNotes.all) -> ReleaseNote? {
        guard lastSeen != version else { return nil }
        return notes.first { $0.version == version }
    }
}
