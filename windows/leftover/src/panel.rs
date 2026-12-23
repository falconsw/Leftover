//! The panel: a borderless window by the tray icon with a cell per account. It hides as soon as
//! something else is clicked, as the Mac's does.

use crate::{config, i18n, lock_or_recover, notifier, readings, tray, AppState};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "panel";
const WIDTH: f64 = 398.0;
/// Between the panel and the edges of the work area.
const MARGIN: f64 = 12.0;

#[derive(Clone, PartialEq, Serialize)]
pub struct Payload {
    pub rows: Vec<readings::Row>,
    pub lang: &'static str,
    pub theme: String,
    pub clock_24h: bool,
    pub show_remaining: bool,
    pub color_ramp: bool,
    pub watch_limit: f64,
    pub critical_limit: f64,
    /// First run: say where the icon hides.
    pub welcome: bool,
}

/// Physical centre of the tray icon, from its last click.
static ANCHOR: Mutex<Option<(f64, f64)>> = Mutex::new(None);
#[derive(PartialEq)]
enum Page { Loading, Awaited, Ready }
static PAGE: Mutex<Page> = Mutex::new(Page::Loading);
static HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);
/// When the panel last shown has its focus settled.
static SETTLED_AT: Mutex<Option<Instant>> = Mutex::new(None);
/// Logical height the page asked for.
static HEIGHT: Mutex<f64> = Mutex::new(420.0);

pub fn payload(app: &AppHandle) -> Payload {
    let st = app.state::<AppState>();
    let cfg = lock_or_recover(&st.cfg).clone();
    let lang = i18n::resolve(&cfg.lang);
    let rows = if crate::demo() { readings::demo(crate::now_ms(), lang) } else { readings::rows(&st, lang) };
    Payload {
        rows: rows.into_iter().filter(|r| r.listed()).collect(),
        lang,
        theme: cfg.theme,
        clock_24h: i18n::clock_24h(),
        show_remaining: cfg.show_remaining,
        color_ramp: cfg.color_ramp,
        watch_limit: cfg.watch_limit,
        critical_limit: cfg.critical_limit,
        welcome: !cfg.welcomed && !crate::demo(),
    }
}

/// Built once at launch and only ever hidden, so opening it is instant.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let theme = crate::window_theme(app);
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("panel.html".into()))
        .title("Leftover")
        .inner_size(WIDTH, 420.0)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(true)
        .theme(theme)
        .visible(false)
        .build()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) if !crate::demo() => lost_focus(&handle),
        // Alt+F4 hides it like a click outside; only Quit ends the app.
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&handle);
        }
        _ => {}
    });
    #[cfg(windows)]
    round_corners(&window);
    Ok(())
}

/// Windows 11 rounds a window with a title bar by itself; one without has to ask. 10 ignores it.
#[cfg(windows)]
fn round_corners(w: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    if let Ok(hwnd) = w.hwnd() {
        let round = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(HWND(hwnd.0 as _), DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, std::mem::size_of_val(&round) as u32);
        }
    }
}

/// Opening the panel passes the focus around for a moment: to the web view inside it, or straight back
/// to another program when Windows does not let this one take it. That is not a click elsewhere, so a
/// panel only just opened stays.
fn lost_focus(app: &AppHandle) {
    if lock_or_recover(&SETTLED_AT).is_some_and(|at| Instant::now() < at) {
        return;
    }
    hide(app);
}

/// At launch: once the page has drawn itself. WebView2's first start on a PC can take many seconds,
/// and an empty white panel would stand there meanwhile.
pub fn show_when_ready(app: &AppHandle) {
    let mut page = lock_or_recover(&PAGE);
    if *page == Page::Ready {
        drop(page);
        show(app);
    } else {
        *page = Page::Awaited;
    }
}

pub fn show(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    place(&w);
    *lock_or_recover(&SETTLED_AT) = Some(Instant::now() + Duration::from_millis(500));
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to(LABEL, "opened", ());
    // Antigravity's CLI is only ever asked while someone is looking.
    crate::refresh_provider(app, "gemini");
}

pub fn hide(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        *lock_or_recover(&HIDDEN_AT) = Some(Instant::now());
        let st = app.state::<AppState>();
        let mut cfg = lock_or_recover(&st.cfg);
        if !cfg.welcomed && !crate::demo() {
            cfg.welcomed = true;
            config::save(&cfg);
        }
    }
}

/// A click on the tray icon takes the focus from an open panel, which hides it before the click
/// itself arrives. Without the pause that click would open it straight away again.
pub fn toggle(app: &AppHandle, icon: (f64, f64)) {
    *lock_or_recover(&ANCHOR) = Some(icon);
    let visible = app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false));
    let just_hidden = lock_or_recover(&HIDDEN_AT).is_some_and(|at| at.elapsed() < Duration::from_millis(400));
    if visible {
        hide(app);
    } else if !just_hidden {
        show(app);
    }
}

/// Beside the tray icon, inside the work area of the screen the icon is on.
fn place(w: &WebviewWindow) {
    let anchor = *lock_or_recover(&ANCHOR);
    let screens = w.available_monitors().unwrap_or_default();
    let on = |m: &tauri::Monitor, (x, y): (f64, f64)| {
        let (p, s) = (m.position(), m.size());
        x >= p.x as f64 && x < p.x as f64 + s.width as f64 && y >= p.y as f64 && y < p.y as f64 + s.height as f64
    };
    let screen = anchor.and_then(|a| screens.iter().find(|m| on(m, a)).cloned())
        .or_else(|| w.primary_monitor().ok().flatten())
        .or_else(|| screens.first().cloned());
    let Some(screen) = screen else { return };
    let scale = screen.scale_factor();
    let area = screen.work_area();
    let work = [area.position.x as f64, area.position.y as f64, area.size.width as f64, area.size.height as f64];
    let height = *lock_or_recover(&HEIGHT);
    let (x, y, width, height) = position(work, scale, anchor, height);
    let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
    let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
}

/// In physical pixels: centred on the icon and kept inside the work area, at whichever end of it
/// the taskbar is. With no icon to go by, the bottom right corner, where Windows keeps the tray.
fn position(work: [f64; 4], scale: f64, icon: Option<(f64, f64)>, height: f64) -> (f64, f64, f64, f64) {
    let [left, top, wide, high] = work;
    let margin = MARGIN * scale;
    let width = (WIDTH * scale).min(wide - 2.0 * margin).round();
    let height = (height * scale).min(high - 2.0 * margin).round();
    let right = left + wide - width - margin;
    let bottom = top + high - height - margin;
    let (x, y) = match icon {
        Some((ix, iy)) => (ix - width / 2.0, if iy < top + high / 2.0 { top + margin } else { bottom }),
        None => (right, bottom),
    };
    (x.clamp(left + margin, right.max(left + margin)).round(), y.round(), width, height)
}

#[tauri::command]
pub fn get_panel(app: AppHandle) -> Payload {
    payload(&app)
}

/// The page reports how tall its content is; the window follows and stays against the taskbar.
#[tauri::command]
pub fn panel_height(app: AppHandle, height: f64) {
    if !height.is_finite() || height < 1.0 {
        return;
    }
    *lock_or_recover(&HEIGHT) = height;
    // Its first height says the page has drawn itself.
    let before = std::mem::replace(&mut *lock_or_recover(&PAGE), Page::Ready);
    if before == Page::Awaited {
        show(&app);
    } else if let Some(w) = app.get_webview_window(LABEL) {
        place(&w);
    }
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    hide(&app);
}

/// Pushes the rows to the pages when something in them changes, keeps the tray icon in step and
/// raises the notifications.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Option<Payload> = None;
        let mut watch = notifier::Watch::default();
        loop {
            let next = payload(&app);
            if !crate::demo() {
                let cfg = lock_or_recover(&app.state::<AppState>().cfg).clone();
                for event in watch.observe(&next.rows, crate::now_ms()) {
                    notifier::send(&app, &cfg, next.lang, event);
                }
            }
            if last.as_ref() != Some(&next) {
                tray::update(&app, &next);
                let _ = app.emit("panel", &next);
                last = Some(next);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1920 × 1080 with a 48 px taskbar along the bottom
    const WORK: [f64; 4] = [0.0, 0.0, 1920.0, 1032.0];

    #[test]
    fn it_sits_over_the_tray_and_inside_the_screen() {
        let (x, y, w, h) = position(WORK, 1.0, Some((1800.0, 1056.0)), 400.0);
        assert_eq!((x + w, y + h), (1908.0, 1020.0));
        let (x, ..) = position(WORK, 1.0, Some((900.0, 1056.0)), 400.0);
        assert_eq!(x, 701.0, "centred on an icon that has room on both sides");
    }

    #[test]
    fn a_taskbar_at_the_top_opens_it_downwards() {
        let (_, y, ..) = position([0.0, 48.0, 1920.0, 1032.0], 1.0, Some((1800.0, 24.0)), 400.0);
        assert_eq!(y, 60.0);
    }

    #[test]
    fn a_tall_panel_is_cut_to_the_screen_and_the_scale_counts() {
        let (_, y, w, h) = position(WORK, 1.5, None, 4000.0);
        assert_eq!((y, h), (18.0, 996.0));
        assert_eq!(w, 597.0);
    }
}
