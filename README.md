<p align="center">
  <img src="docs/icon.png" width="128" alt="Leftover icon">
</p>

<h1 align="center">Leftover</h1>

<p align="center">
  See how much of your AI coding tools' usage limits is left,<br>from the macOS menu bar or the Windows tray.
</p>

<p align="center">
  <a href="https://github.com/falconsw/Leftover/releases/latest"><img src="https://img.shields.io/github/v/release/falconsw/Leftover" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/macOS-15%2B-blue" alt="macOS 15 or later">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-blue" alt="Windows 10 or 11">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/falconsw/Leftover" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/panel.png" width="446" alt="The Leftover panel: a card per account, and the selected account's limits below">
</p>

Leftover sits in the menu bar on a Mac and by the clock on Windows. Click it for
a panel with every connected account; pick one for its limits and when they
reset.

The rest of this page describes the Mac app. The [Windows version](windows/README.md)
has the same panel with fewer tools: Claude Code, Codex, Cursor, GitHub Copilot,
Grok, GLM, OpenCode, Command Code, DeepSeek, Mistral, WorkBuddy and Antigravity.

## Features

**Usage limits**
- A card per account with its percentage and a ring coloured by how close it is
  to the limit. Click a card for its details.
- Every limit window an account has (session, weekly, per model, monthly
  credits), each with how much is used, how much is left and when it resets.
- **More** opens the full card: the agent sessions running now, reset credits,
  Codex token usage and a DeepSeek cost breakdown.
- What used a Claude or Codex allowance: the projects behind it this week, and
  what that share is worth.

**Supported tools**
- Coding agents and editors: Claude Code (and Claude Desktop), Codex, Cursor,
  Antigravity, GitHub Copilot, Grok, OpenCode, Kiro, Kilo, Amp, Devin,
  Command Code, Gemini CLI and API.
- Model platforms: GLM (Z.ai), Kimi, MiniMax, DeepSeek, Qwen, Qoder, Apify,
  Higgsfield.
- Local model servers: Ollama, LM Studio and oMLX, with the loaded model,
  its context use and tokens per second.

**Optional usage sources**

In Settings → Accounts → Add to panel, select a source. All seven start off.
For the four API sources, paste the key into its own row. Leftover saves it
in the macOS login keychain and removes it when you turn the row off.

| Source | Scope and setup |
| --- | --- |
| [OpenRouter](https://openrouter.ai/docs/api_reference/limits) | Standard key. Shows daily, weekly and monthly spend for that key. A configured key limit takes priority over a local budget. |
| [OpenAI API](https://developers.openai.com/api/reference/resources/admin/subresources/organization/subresources/usage/methods/costs) | Organization admin key. Monthly organization costs and completion tokens, separate from ChatGPT and Codex subscriptions. |
| [Anthropic API](https://platform.claude.com/docs/en/manage-claude/usage-cost-analytics-api) | Claude Console organization admin key. Monthly token usage and cost before credits. Reporting can lag. |
| [Warp](https://docs.warp.dev/enterprise/enterprise-features/analytics-api/) | Enterprise team admin’s personal key with Enterprise Usage Reporting enabled. Monthly team credits for local and cloud runs. |
| JetBrains AI / Junie | Shared quota from the latest local IDE report in `options/AIAssistantQuotaManager2.xml`. Open the IDE to refresh it. |
| Cline | Monthly local task input and output tokens and recorded costs from `state/taskHistory.json` in VS Code, Cursor, VSCodium or Cline. |
| Mistral Vibe | Monthly session input and output tokens from `$VIBE_HOME/logs/session` or `~/.vibe/logs/session`. Reads session metadata only. |

Cloud reports use UTC. Local token counts use the Mac’s calendar and attribute
each task or session to its recorded timestamp. When there is no provider limit,
you can set a monthly display budget. This does not enforce a spending cap.
Local counts may overlap with API organization totals.

**No passwords**
- Every reading comes from the sign-in already on your Mac: the CLI's or app's
  own credentials, read and never written. Platforms with only a web console
  (DeepSeek, Qwen, MiniMax) sign in inside Leftover's own browser window.

**Notifications**
- When a limit runs out, when it resets, and when an agent finishes its turn or
  stops to ask you something. Each one can be switched on or off, with or
  without sound.

**Your way**
- Menu bar title: logo only, a percentage, or name and percentage, for the
  provider you pick or the most used one; show what is used or what is left.
- Ring order: by hand, by what is left, or by how far ahead of pace you are.
- Light, dark or system theme, adjustable panel transparency, English and
  Turkish, open at login.

## Credits

Leftover is a fork of [**codenotch**](https://github.com/vinzdg/codenotch) by
Vinz, which pins the same usage readings to a screen edge. Nearly all of the
provider integrations, session monitors and cost tracking come from codenotch.
Leftover replaces the notch with a menu bar panel and trims what that no longer
needs. Thank you, Vinz.

The Windows version reads its providers with code from codenotch's
[Windows port](https://github.com/vinzdg/codenotch/tree/main/windows) by Im-Midi
and contributors.

## Requirements

macOS 15 or later, or Windows 10 or 11 (64-bit).

## Install

### macOS

With [Homebrew](https://brew.sh):

```sh
brew trust falconsw/tap      # recent Homebrew asks you to trust a tap once
brew install --cask falconsw/tap/leftover
```

Leftover goes to `/Applications`. Open it and its ring appears in the menu bar.

| | |
|---|---|
| Update | `brew upgrade --cask leftover` |
| Uninstall | `brew uninstall --cask leftover` |
| Uninstall and remove its settings, caches and sign-ins | `brew uninstall --zap --cask leftover` |

Without Homebrew, download the DMG from
[Releases](https://github.com/falconsw/Leftover/releases) and drag Leftover to
Applications. It is signed and notarized.

### Windows

Download [Leftover-Setup.exe](https://github.com/falconsw/Leftover/releases/latest/download/Leftover-Setup.exe)
and run it. The installer is not code signed yet, so SmartScreen may warn about
it: choose **More info**, then **Run anyway**. See [windows/README.md](windows/README.md)
for what it reads and how to build it.

### Build from source

To build from source you need Xcode and [XcodeGen](https://github.com/yonaskolb/XcodeGen)
(`brew install xcodegen`):

```sh
make run
```

`make run` generates the Xcode project, builds a Debug copy and launches it.
Builds are ad-hoc signed, so they run on your own Mac.

`make test` runs the unit tests.

### Signing with a Developer ID

Leftover reads Claude Code's token from the login keychain, and the keychain
remembers which signed binary you allowed. An ad-hoc build gets a new identity
every time, so macOS asks again after each rebuild. To avoid that, sign with
your own Developer ID:

```sh
cp Local.xcconfig.example Local.xcconfig   # then set DEVELOPMENT_TEAM
```

`make release` builds a signed, notarized DMG in `dist/` (it also needs a
`notarytool` keychain profile; see `Scripts/release.sh`).

`make publish` releases the version in `project.yml`: it builds and notarizes
the DMG, tags it, creates the GitHub Release from the version's entry in
`ReleaseNotes.swift`, and updates the Homebrew cask. `DRY_RUN=1 make publish`
only runs the checks and prints the notes.

### Demo mode

`LEFTOVER_DEMO=1` fills the panel with sample data and also shows it in a window
on your sharpest display, ready for a screenshot (`docs/panel.png` is one):

```sh
LEFTOVER_DEMO=1 build/DerivedData/Build/Products/Debug/Leftover.app/Contents/MacOS/Leftover
```

## License

[MIT](LICENSE).

Bundled third-party components keep their own licenses:

- [Zstandard](https://github.com/facebook/zstd) decoder, BSD, `Sources/Vendor/zstd/LICENSE`
- [holiday-cn](https://github.com/NateScarlet/holiday-cn) data, MIT, `Sources/Resources/holiday-cn-LICENSE.txt`
- [Lobe Icons](https://github.com/lobehub/lobe-icons), MIT, `Sources/Resources/LobeIcons-LICENSE.txt`

Product names and logos belong to their owners and are used only to identify
the services Leftover reads. Leftover is not affiliated with or endorsed by any
of them.
