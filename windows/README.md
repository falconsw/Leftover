# Leftover for Windows

The Windows version of [Leftover](../README.md): an icon by the clock whose ring shows how much of
your AI coding tools' limits is used. Click it for a panel with every account it found, and each
limit's percentage and reset time.

Rust and Tauri 2, drawn by the WebView2 that Windows 10 and 11 already have.

## Install

Download `Leftover-Setup.exe` from the
[latest release](https://github.com/falconsw/Leftover/releases/latest) and run it. It installs for
your user only and needs no administrator.

The installer is not code signed yet, so SmartScreen may say *Windows protected your PC*. Choose
**More info**, then **Run anyway**.

Windows may keep the icon under the **^** arrow. Drag it onto the taskbar to keep it in sight.

To update, run the newer installer over the old one. To remove, use Settings → Apps in Windows.

## What it reads

Nothing asks for a password: each reading uses the sign-in the tool itself left on the PC.

| Tool | Read from |
| --- | --- |
| Claude Code, Claude Desktop | `~/.claude` and each `~/.claude-<name>` account; Desktop's cache when it is newer |
| Codex | the sign-in in `~/.codex`, or its session files |
| Cursor | the editor's own sign-in |
| GitHub Copilot | the GitHub CLI (`gh`), `GH_TOKEN` or `GITHUB_TOKEN` |
| Grok | the Grok CLI |
| GLM (Z.ai) | the plan key in Claude Code, ZCode or `GLM_API_KEY` |
| OpenCode, Command Code | their own sign-ins |
| DeepSeek | DeepSeek Harness session files in `~/.dsh`: tokens and cost |
| Mistral | the key in Mistral Vibe, OpenCode or `MISTRAL_API_KEY` |
| WorkBuddy | its local database |
| Antigravity | its own CLI. Off until you switch it on, because that CLI can open a Google sign-in page |

The Mac app reads more: Kimi, MiniMax, Qwen, Kiro, local model servers and the API spending sources
are not on Windows yet.

## Settings and files

Settings and the last readings are kept in `%APPDATA%\leftover`. `leftover.exe doctor` prints what
it can see on this PC and saves the same text there as `doctor.log`.

## Build

You need Rust, the Visual Studio C++ build tools and Node.

```sh
cd windows
cargo test
cd leftover
npx @tauri-apps/cli@2.11.4 build
```

The installer lands in `windows/target/release/bundle/nsis`. GitHub Actions does the same for each
push, then installs it, opens it and keeps a screenshot (`.github/workflows/windows.yml`).

`LEFTOVER_DEMO=1` opens the panel with sample accounts and reads nothing real. `LEFTOVER_LANG`
(`en`, `tr`) and `LEFTOVER_THEME` (`light`, `dark`) choose how it looks.

## Credits

The provider readers come from the Windows port of [codenotch](https://github.com/vinzdg/codenotch)
by Im-Midi and contributors ([MIT](LICENSE)). The tray icon, panel and settings are Leftover's own.
