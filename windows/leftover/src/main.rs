#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Leftover for Windows: how much of your AI coding tools' limits is left, from the tray.
//!
//! The provider readers come from codenotch's Windows port (see LICENSE); the tray icon, the panel
//! and the settings window are Leftover's own.

mod activity;
mod agy_cli;
mod antigravity;
mod autostart;
mod claude_accounts;
mod claude_auth;
mod claude_desktop_cache;
mod codex;
mod commandcode;
mod config;
mod copilot;
mod cursor;
mod deepseek_harness;
mod doctor;
mod focus;
mod glm;
mod glyphs;
mod grok;
mod i18n;
mod mistral;
mod notifier;
mod opencode;
mod panel;
mod readings;
mod reset_watch;
mod sessions;
mod settings_window;
mod state;
mod tray;
mod trayicon;
mod usage;
mod watcher;
mod workbuddy;

use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

type Reading = Mutex<usage::UsageSnapshot>;

pub struct AppState {
    pub store: Mutex<state::Store>,
    pub cfg: Mutex<config::Config>,
    pub usage: Reading,
    pub codex: Reading,
    pub cursor: Reading,
    pub grok: Reading,
    pub copilot: Reading,
    pub antigravity: Reading,
    pub glm: Reading,
    pub deepseek: Reading,
    pub opencode: Reading,
    pub commandcode: Reading,
    pub mistral: Reading,
    pub workbuddy: Reading,
    /// What the tools other than Claude are working on
    pub activity: Mutex<Vec<activity::Activity>>,
}

impl AppState {
    /// A provider's latest reading, by the ids in `readings::PROVIDERS`.
    pub fn reading(&self, provider: &str) -> &Reading {
        match provider {
            "codex" => &self.codex,
            "cursor" => &self.cursor,
            "grok" => &self.grok,
            "copilot" => &self.copilot,
            "gemini" => &self.antigravity,
            "glm" => &self.glm,
            "deepseek" => &self.deepseek,
            "opencode" => &self.opencode,
            "commandcode" => &self.commandcode,
            "mistral" => &self.mistral,
            "workbuddy" => &self.workbuddy,
            _ => &self.usage,
        }
    }
}

/// `LEFTOVER_DEMO=1`: sample accounts in a panel that stays open, and nothing real is read.
pub fn demo() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEFTOVER_DEMO").is_some_and(|v| v == "1"))
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Recovers the inner value from a poisoned mutex rather than cascading a panic across every
/// background thread that touches shared state (#316).
pub(crate) fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    let raw = if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    };
    raw.chars().take(300).collect()
}

/// Release builds run with `windows_subsystem = "windows"` and have no stderr, so an unhandled
/// panic on a background thread would otherwise vanish without leaving a trace in run.log (#316).
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let where_at = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".into());
        let msg = panic_message(info.payload());
        applog(&format!("PANIC on thread {thread} at {where_at}: {msg}"));
        default_hook(info);
    }));
}

const RUN_LOG_MAX_BYTES: u64 = 1024 * 1024;

pub fn applog(line: &str) {
    use std::io::Write;
    let log = config::config_path().with_file_name("run.log");
    // Past the cap the log starts again rather than growing for as long as the app runs.
    let full = std::fs::metadata(&log).map(|m| m.len() > RUN_LOG_MAX_BYTES).unwrap_or(false);
    let opened = if full {
        std::fs::File::create(&log)
    } else {
        std::fs::OpenOptions::new().create(true).append(true).open(&log)
    };
    if let Ok(mut f) = opened {
        let _ = writeln!(f, "{line}");
    }
}

/// The transcript watcher's nudge: `panel::start` picks the change up on its next pass.
pub fn broadcast(_app: &AppHandle) {}

/// Holds a provider's poller while it is switched off in Settings, so nothing of it is read.
pub fn wait_until_shown(app: &AppHandle, provider: &str) {
    while lock_or_recover(&app.state::<AppState>().cfg).hidden.iter().any(|h| h == provider) {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Asks one provider to read again. Each keeps its own wait after a rate limit.
pub fn refresh_provider(app: &AppHandle, provider: &str) {
    if demo() || lock_or_recover(&app.state::<AppState>().cfg).hidden.iter().any(|h| h == provider) {
        return;
    }
    match provider {
        "claude" => usage::request_refresh(),
        "codex" => codex::request_refresh(),
        "cursor" => cursor::request_refresh(),
        "grok" => grok::request_refresh(),
        "copilot" => copilot::request_refresh(),
        "gemini" => antigravity::request_refresh(),
        "glm" => glm::request_refresh(),
        "deepseek" => deepseek_harness::request_refresh(),
        "opencode" => opencode::request_refresh(),
        "commandcode" => commandcode::request_refresh(),
        "mistral" => mistral::request_refresh(),
        "workbuddy" => workbuddy::request_refresh(),
        _ => {}
    }
}

pub fn refresh_all(app: &AppHandle) {
    refresh_provider(app, "claude");
    for (id, _) in readings::PROVIDERS {
        refresh_provider(app, id);
    }
}

#[tauri::command]
fn refresh(app: AppHandle, provider: String) {
    refresh_provider(&app, &provider);
}

/// None follows Windows.
pub fn window_theme(app: &AppHandle) -> Option<tauri::Theme> {
    match lock_or_recover(&app.state::<AppState>().cfg).theme.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

#[cfg(windows)]
fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
#[cfg(not(windows))]
fn attach_console() {}

#[cfg(windows)]
fn init_hidden_console() {
    use windows::Win32::System::Console::{AllocConsole, GetConsoleWindow, SetConsoleCtrlHandler};
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe {
        unsafe extern "system" fn handler(_: u32) -> windows::Win32::Foundation::BOOL {
            windows::Win32::Foundation::BOOL(1)
        }
        if AllocConsole().is_ok() {
            let hwnd = GetConsoleWindow();
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            let _ = SetConsoleCtrlHandler(Some(handler), true);
        }
    }
}
#[cfg(not(windows))]
fn init_hidden_console() {}

/// ureq reads a proxy only from the environment. Started from Explorer or the Run key that
/// variable is usually absent even where a system proxy is configured, and a machine that reaches
/// api.anthropic.com only through that proxy then reads nothing at all — so the WinINet setting
/// (Internet Options) is copied into the environment before the first request.
/// An explicit HTTPS_PROXY/HTTP_PROXY always wins.
#[cfg(windows)]
fn adopt_system_proxy() {
    if let Some(k) = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"].iter().find(|k| std::env::var_os(k).is_some()) {
        applog(&format!("proxy: using {k} from the environment"));
        return;
    }
    let query = |v: &str| -> Option<String> {
        let mut c = std::process::Command::new("reg");
        c.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings", "/v", v]);
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash on the GUI path
        let out = c.output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines().find(|l| l.trim_start().starts_with(v)).and_then(|l| l.split_whitespace().last().map(str::to_string))
    };
    let enable = query("ProxyEnable");
    if enable.as_deref() != Some("0x1") {
        applog(&format!("proxy: none in the environment, system proxy disabled (ProxyEnable={enable:?})"));
        return;
    }
    let Some(server) = query("ProxyServer") else {
        applog("proxy: system proxy enabled but ProxyServer is unset");
        return;
    };
    // "host:port", or "http=host:port;https=host:port;..." when it is set per scheme
    let https = server
        .split(';')
        .find_map(|e| e.strip_prefix("https="))
        .or_else(|| if server.contains('=') { server.split(';').find_map(|e| e.strip_prefix("http=")) } else { Some(server.as_str()) });
    if let Some(h) = https {
        let url = if h.contains("://") { h.to_string() } else { format!("http://{h}") };
        std::env::set_var("HTTPS_PROXY", &url);
        std::env::set_var("HTTP_PROXY", &url);
        applog(&format!("proxy: adopted system proxy {url}"));
    }
}

fn main() {
    install_panic_hook();
    #[cfg(windows)]
    adopt_system_proxy();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "doctor") {
        attach_console();
        let out = doctor::run();
        println!("{out}");
        let log = config::config_path().with_file_name("doctor.log");
        let _ = log.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(log, &out);
        return;
    }
    // Started by Windows at sign-in: wait in the tray without opening the panel.
    let silent = args.iter().any(|a| a == "--silent");
    init_hidden_console();

    let mut cfg = config::load();
    if demo() {
        cfg = config::Config::default();
        for (key, value) in [("lang", "LEFTOVER_LANG"), ("theme", "LEFTOVER_THEME")] {
            if let Ok(value) = std::env::var(value) {
                let _ = cfg.set(key, &value.into());
            }
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|a| a == "--settings") { settings_window::open(app) } else { panel::show(app) }
        }))
        .plugin(tauri_plugin_notification::init())
        .manage(AppState {
            store: Default::default(),
            cfg: Mutex::new(cfg),
            usage: Mutex::new(usage::load_persisted()),
            codex: Mutex::new(codex::load_persisted()),
            cursor: Mutex::new(cursor::load_persisted()),
            grok: Mutex::new(grok::load_persisted()),
            copilot: Mutex::new(copilot::load_persisted()),
            antigravity: Mutex::new(antigravity::load_persisted()),
            glm: Mutex::new(glm::load_persisted()),
            deepseek: Mutex::new(deepseek_harness::load_persisted()),
            opencode: Mutex::new(opencode::load_persisted()),
            commandcode: Mutex::new(commandcode::load_persisted()),
            mistral: Mutex::new(mistral::load_persisted()),
            workbuddy: Mutex::new(workbuddy::load_persisted()),
            activity: Default::default(),
        })
        .invoke_handler(tauri::generate_handler![
            glyphs::get_glyphs,
            refresh,
            panel::get_panel,
            panel::panel_height,
            panel::hide_panel,
            settings_window::open_settings,
            settings_window::get_settings,
            settings_window::set_setting,
            settings_window::set_provider,
            settings_window::set_autostart,
            settings_window::open_page,
            settings_window::quit,
            claude_accounts::add_claude_account,
            claude_accounts::set_claude_account_enabled,
            claude_accounts::connect_claude_account,
        ])
        .setup(move |app| {
            let app = app.handle().clone();
            tray::setup(&app)?;
            panel::create(&app)?;
            if !demo() {
                start_readers(&app);
            }
            panel::start(app.clone());
            if !silent {
                panel::show(&app);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Leftover failed to start")
        .run(|_, event| {
            // Closing Settings must not end the app; Quit exits with a code.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}

fn start_readers(app: &AppHandle) {
    for start in [
        watcher::start, usage::start, codex::start, cursor::start, grok::start, copilot::start, antigravity::start,
        glm::start, deepseek_harness::start, opencode::start, commandcode::start, mistral::start, workbuddy::start,
        activity::start,
    ] {
        start(app.clone());
    }
    // Sessions that ended without saying so
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        lock_or_recover(&app.state::<AppState>().store).sweep();
    });
}
