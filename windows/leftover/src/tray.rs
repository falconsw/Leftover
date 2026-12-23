//! The tray icon: a click opens the panel, a right-click the menu.

use crate::{i18n, lock_or_recover, panel, settings_window, trayicon, AppState};
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const ID: &str = "main";

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let lang = i18n::resolve(&lock_or_recover(&app.state::<AppState>().cfg).lang);
    TrayIconBuilder::with_id(ID)
        .icon(trayicon::logo())
        .tooltip("Leftover")
        .menu(&menu(app, lang)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => panel::show(app),
            "refresh" => crate::refresh_all(app),
            "settings" => settings_window::open(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event {
                let position = rect.position.to_physical::<f64>(1.0);
                let size = rect.size.to_physical::<f64>(1.0);
                panel::toggle(tray.app_handle(), (position.x + size.width / 2.0, position.y + size.height / 2.0));
            }
        })
        .build(app)?;
    Ok(())
}

fn menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &'static str| MenuItemBuilder::with_id(id, i18n::tr(lang, text)).build(app);
    MenuBuilder::new(app)
        .item(&item("open", "Open Leftover")?)
        .item(&item("refresh", "Refresh all")?)
        .item(&item("settings", "Settings…")?)
        .separator()
        .item(&item("quit", "Quit")?)
        .build()
}

/// The menu holds only fixed words, so it is rebuilt when the language changes and at no other
/// time: swapping it closes it under the pointer. Menus belong to the main thread.
pub fn relabel(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let lang = i18n::resolve(&lock_or_recover(&handle.state::<AppState>().cfg).lang);
        if let (Some(tray), Ok(menu)) = (handle.tray_by_id(ID), menu(&handle, lang)) {
            let _ = tray.set_menu(Some(menu));
        }
    });
}

/// The icon shows the account closest to its limit; the tooltip names them all.
pub fn update(app: &AppHandle, data: &panel::Payload) {
    let ring = lock_or_recover(&app.state::<AppState>().cfg).tray_ring;
    let most = data.rows.iter().filter_map(|r| r.used).max_by(f64::total_cmp).filter(|_| ring);
    let icon = match most {
        Some(used) => trayicon::ring(used, data.show_remaining, trayicon::color(used, data.watch_limit, data.critical_limit, data.color_ramp)),
        None => trayicon::logo(),
    };
    let text = tooltip(data);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = handle.tray_by_id(ID) {
            let _ = tray.set_icon(Some(icon));
            let _ = tray.set_tooltip(Some(text));
        }
    });
}

/// Windows cuts a tooltip at 127 characters, so it stops at a whole line before that.
fn tooltip(data: &panel::Payload) -> String {
    let mut text = String::from("Leftover");
    for r in &data.rows {
        let Some(used) = r.used else { continue };
        let used = (used * 100.0).round().clamp(0.0, 100.0);
        let value = if data.show_remaining { 100.0 - used } else { used };
        let line = if data.lang == "tr" { format!("\n{}: %{value}", r.name) } else { format!("\n{}: {value}%", r.name) };
        if text.encode_utf16().count() + line.encode_utf16().count() > 127 {
            break;
        }
        text.push_str(&line);
    }
    text
}
