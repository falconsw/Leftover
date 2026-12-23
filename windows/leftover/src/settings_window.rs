//! The settings window: created when it is opened, gone when it is closed.

use crate::{autostart, claude_accounts, config, i18n, lock_or_recover, panel, readings, tray, AppState};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "settings";

#[derive(Serialize)]
pub struct View {
    config: config::Config,
    lang: &'static str,
    version: &'static str,
    autostart: bool,
    accounts: Vec<claude_accounts::AccountView>,
    providers: Vec<Provider>,
}

#[derive(Serialize)]
struct Provider {
    id: &'static str,
    name: &'static str,
    on: bool,
    status: String,
    note: String,
}

/// A window built inside a command deadlocks WebView2, so it is asked for from another thread.
pub fn open(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = handle.get_webview_window(LABEL) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
                return;
            }
            let lang = i18n::resolve(&lock_or_recover(&handle.state::<AppState>().cfg).lang);
            let built = WebviewWindowBuilder::new(&handle, LABEL, WebviewUrl::App("settings.html".into()))
                .title(i18n::tr(lang, "Leftover Settings"))
                .inner_size(560.0, 640.0)
                .min_inner_size(420.0, 360.0)
                .theme(crate::window_theme(&handle))
                .center()
                .build();
            match built {
                Ok(w) => { let _ = w.set_focus(); }
                Err(e) => crate::applog(&format!("settings window: {e}")),
            }
        });
    });
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    open(&app);
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> View {
    let accounts = claude_accounts::get_claude_accounts(app.clone());
    let st = app.state::<AppState>();
    let config = lock_or_recover(&st.cfg).clone();
    let lang = i18n::resolve(&config.lang);
    let providers = readings::PROVIDERS.into_iter().map(|(id, name)| {
        let snap = lock_or_recover(st.reading(id));
        Provider {
            id,
            name,
            on: !config.hidden.iter().any(|h| h == id),
            status: snap.status.clone(),
            note: i18n::published(lang, &snap.note),
        }
    }).collect();
    View { lang, version: env!("CARGO_PKG_VERSION"), autostart: autostart::is_enabled(), accounts, providers, config }
}

#[tauri::command]
pub fn set_setting(app: AppHandle, name: String, value: serde_json::Value) -> Result<(), String> {
    change(&app, |cfg| cfg.set(&name, &value))?;
    match name.as_str() {
        "lang" => {
            tray::relabel(&app);
            if let Some(w) = app.get_webview_window(LABEL) {
                let lang = i18n::resolve(&lock_or_recover(&app.state::<AppState>().cfg).lang);
                let _ = w.set_title(i18n::tr(lang, "Leftover Settings"));
            }
        }
        "theme" => {
            for label in [LABEL, panel::LABEL] {
                if let Some(w) = app.get_webview_window(label) {
                    let _ = w.set_theme(crate::window_theme(&app));
                }
            }
        }
        // Not part of what the pages are sent, so nothing else would redraw the icon.
        "tray_ring" => tray::update(&app, &panel::payload(&app)),
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub fn set_provider(app: AppHandle, id: String, on: bool) -> Result<(), String> {
    if !readings::PROVIDERS.iter().any(|(known, _)| *known == id) {
        return Err(format!("unknown provider: {id}"));
    }
    change(&app, |cfg| {
        cfg.set_shown(&id, on);
        Ok(())
    })?;
    if on {
        crate::refresh_provider(&app, &id);
    }
    Ok(())
}

fn change(app: &AppHandle, edit: impl FnOnce(&mut config::Config) -> Result<(), String>) -> Result<(), String> {
    let st = app.state::<AppState>();
    let mut cfg = lock_or_recover(&st.cfg);
    let mut next = cfg.clone();
    edit(&mut next)?;
    if !crate::demo() {
        config::save_checked(&next)?;
    }
    *cfg = next;
    drop(cfg);
    let _ = app.emit("settings", ());
    Ok(())
}

#[tauri::command]
pub fn set_autostart(on: bool) -> Result<String, String> {
    if on { autostart::enable() } else { autostart::disable() }
}

/// Opens a page in the browser. Only the pages named here, never an address from the page itself.
#[tauri::command]
pub fn open_page(page: String) {
    let url = match page.as_str() {
        "releases" => "https://github.com/falconsw/Leftover/releases/latest",
        "source" => "https://github.com/falconsw/Leftover",
        _ => return,
    };
    let mut cmd = if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let _ = cmd.spawn();
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
