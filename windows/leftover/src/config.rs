//! Settings: `%APPDATA%\leftover\config.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeProfileConfig {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub claude_profiles: Vec<ClaudeProfileConfig>,
    /// Providers switched off in Settings: neither shown nor read.
    pub hidden: Vec<String>,
    /// "auto", "en" or "tr"
    pub lang: String,
    /// "system", "light" or "dark"
    pub theme: String,
    /// Read percentages as what is left rather than what is used.
    pub show_remaining: bool,
    /// Blend a ring's colour between the bands instead of stepping.
    pub color_ramp: bool,
    /// Where a ring turns from ample to watch, and from watch to critical.
    pub watch_limit: f64,
    pub critical_limit: f64,
    /// Draw the most used account's level on the tray icon.
    pub tray_ring: bool,
    pub notify_limit: bool,
    pub notify_reset: bool,
    pub notify_finished: bool,
    /// Which Antigravity lane its ring shows: "automatic", "5h" or "weekly"
    pub antigravity_limit: String,
    /// The model family that lane belongs to: "gemini" or "3p"
    pub antigravity_model: String,
    /// "remaining", "spent" or "compact"
    pub deepseek_display: String,
    /// The first-run hint about the tray's overflow has been shown.
    pub welcomed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            claude_profiles: Vec::new(),
            // Off until asked for: its CLI can open a Google sign-in page by itself while a
            // background check runs (vinzdg/codenotch#644).
            hidden: vec!["gemini".into()],
            lang: "auto".into(),
            theme: "system".into(),
            show_remaining: false,
            color_ramp: false,
            watch_limit: 0.5,
            critical_limit: 0.7,
            tray_ring: true,
            notify_limit: true,
            notify_reset: true,
            notify_finished: true,
            antigravity_limit: "automatic".into(),
            antigravity_model: "gemini".into(),
            deepseek_display: "remaining".into(),
            welcomed: false,
        }
    }
}

impl Config {
    /// Puts hand-edited or out-of-range values back into range.
    fn repair(&mut self) {
        if !["auto", "en", "tr"].contains(&self.lang.as_str()) {
            self.lang = "auto".into();
        }
        if !["system", "light", "dark"].contains(&self.theme.as_str()) {
            self.theme = "system".into();
        }
        let whole = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        self.critical_limit = whole(self.critical_limit, 0.7).clamp(0.02, 1.0);
        self.watch_limit = whole(self.watch_limit, 0.5).clamp(0.01, self.critical_limit - 0.01);
        self.deepseek_display = deepseek_display_or_default(&self.deepseek_display);
    }

    /// One setting from the settings window. An unknown name or a value of the wrong type is refused.
    pub fn set(&mut self, name: &str, value: &serde_json::Value) -> Result<(), String> {
        let flag = || value.as_bool().ok_or_else(|| format!("{name}: expected true or false"));
        let text = || value.as_str().map(str::to_string).ok_or_else(|| format!("{name}: expected text"));
        let number = || value.as_f64().ok_or_else(|| format!("{name}: expected a number"));
        match name {
            "lang" => self.lang = text()?,
            "theme" => self.theme = text()?,
            "show_remaining" => self.show_remaining = flag()?,
            "color_ramp" => self.color_ramp = flag()?,
            // Each keeps its distance from the other, so the bands never cross.
            "watch_limit" => self.watch_limit = number()?.min(self.critical_limit - 0.01),
            "critical_limit" => self.critical_limit = number()?.max(self.watch_limit + 0.01),
            "tray_ring" => self.tray_ring = flag()?,
            "notify_limit" => self.notify_limit = flag()?,
            "notify_reset" => self.notify_reset = flag()?,
            "notify_finished" => self.notify_finished = flag()?,
            _ => return Err(format!("unknown setting: {name}")),
        }
        self.repair();
        Ok(())
    }

    pub fn set_shown(&mut self, provider: &str, on: bool) {
        self.hidden.retain(|id| id != provider);
        if !on {
            self.hidden.push(provider.to_string());
        }
    }
}

fn yes() -> bool {
    true
}

pub fn deepseek_display_or_default(value: &str) -> String {
    match value {
        "spent" | "compact" => value.to_string(),
        _ => "remaining".into(),
    }
}

pub fn config_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("leftover").join("config.json")
}

/// PowerShell 5 and Notepad can write a byte-order mark, which serde_json refuses.
fn parse(text: &str) -> serde_json::Result<Config> {
    let mut cfg: Config = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))?;
    cfg.repair();
    Ok(cfg)
}

pub fn load() -> Config {
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else { return Config::default() };
    parse(&text).unwrap_or_else(|e| {
        // The next save would write the defaults over it, so keep the owner's file.
        let kept = std::fs::copy(&path, path.with_file_name("config.unreadable.json")).is_ok();
        crate::applog(&format!("config: config.json could not be read ({e}); defaults used, copy kept: {kept}"));
        Config::default()
    })
}

pub fn save(cfg: &Config) {
    if let Err(e) = save_checked(cfg) {
        crate::applog(&format!("config: {e}"));
    }
}

pub fn save_checked(cfg: &Config) -> Result<(), String> {
    let path = config_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|_| "Unable to create the settings folder".to_string())?;
    }
    let text = serde_json::to_string_pretty(cfg).map_err(|_| "Unable to serialize settings".to_string())?;
    write_atomic(&path, text.as_bytes()).map_err(|_| "Unable to save settings".to_string())
}

/// The pollers read this file while the settings window writes it, so it is never half written.
fn write_atomic(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_partial_file_keeps_its_choices_and_fills_the_rest() {
        let cfg = parse("\u{feff}{\"lang\":\"tr\",\"show_remaining\":true}").unwrap();
        assert_eq!(cfg.lang, "tr");
        assert!(cfg.show_remaining && cfg.notify_limit);
        assert_eq!(cfg.hidden, ["gemini"]);
    }

    #[test]
    fn out_of_range_values_are_repaired() {
        let cfg = parse(r#"{"lang":"xx","theme":"neon","watch_limit":0.9,"critical_limit":0.6}"#).unwrap();
        assert_eq!((cfg.lang.as_str(), cfg.theme.as_str()), ("auto", "system"));
        assert!(cfg.watch_limit < cfg.critical_limit);
    }

    #[test]
    fn the_bands_never_cross() {
        let mut cfg = Config::default();
        cfg.set("watch_limit", &json!(0.95)).unwrap();
        assert!(cfg.watch_limit < cfg.critical_limit);
        cfg.set("critical_limit", &json!(0.1)).unwrap();
        assert!(cfg.watch_limit < cfg.critical_limit);
    }

    #[test]
    fn a_wrong_name_or_type_is_refused() {
        let mut cfg = Config::default();
        assert!(cfg.set("nope", &json!(true)).is_err());
        assert!(cfg.set("show_remaining", &json!("yes")).is_err());
        assert!(!cfg.show_remaining);
    }

    #[test]
    fn hiding_twice_and_showing_again_leaves_no_trace() {
        let mut cfg = Config::default();
        cfg.set_shown("codex", false);
        cfg.set_shown("codex", false);
        assert_eq!(cfg.hidden, ["gemini", "codex"]);
        cfg.set_shown("codex", true);
        assert_eq!(cfg.hidden, ["gemini"]);
    }
}
