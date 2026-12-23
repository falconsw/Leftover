//! Language and wording: English and Turkish, as on the Mac.
//!
//! The pages keep their own fixed strings. What the providers publish (limit names, notes) is
//! translated here, keyed by the English text, so an unknown one shows as it came.

/// "auto" follows Windows' own language; anything but Turkish reads in English.
pub fn resolve(raw: &str) -> &'static str {
    match raw {
        "tr" => "tr",
        "en" => "en",
        _ if locale_name().to_lowercase().starts_with("tr") => "tr",
        _ => "en",
    }
}

#[cfg(windows)]
fn locale_name() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    String::from_utf16_lossy(&buf[..(n.max(1) as usize - 1)])
}

#[cfg(not(windows))]
fn locale_name() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

/// Whether the region settings write times on a 24-hour clock. The page can't tell: WebView2's
/// locale follows the browser language, not the regional format.
pub fn clock_24h() -> bool {
    time_format().is_some_and(|pattern| is_24h_pattern(&pattern))
}

fn time_format() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTTIME, LOCALE_STIMEFORMAT};
        // The taskbar clock shows the short time, or the long time once it shows seconds; the two are set separately
        let kind = if taskbar_shows_seconds() { LOCALE_STIMEFORMAT } else { LOCALE_SSHORTTIME };
        let mut buf = [0u16; 80];
        let n = GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut buf));
        if n > 0 {
            return Some(String::from_utf16_lossy(&buf[..(n as usize - 1)]));
        }
    }
    #[cfg(not(windows))]
    {
        // No registry to read: ask the C library for the locale's own time format.
        return posix_time_format();
    }
    #[allow(unreachable_code)]
    None
}

/// `locale -k t_fmt` prints the locale's time format as a strftime pattern
/// ("%H:%M:%S" against "%I:%M:%S %p"), translated to the same letters the
/// Windows LOCALE_* patterns use so `is_24h_pattern` can read both.
#[cfg(not(windows))]
fn posix_time_format() -> Option<String> {
    let out = std::process::Command::new("locale").args(["-k", "t_fmt"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let pattern = text.split('=').nth(1)?.trim().trim_matches('"').to_string();
    // %H/%k are the 24-hour fields; %I/%l are the 12-hour ones.
    Some(if pattern.contains("%H") || pattern.contains("%k") { "HH:mm".into() } else { "hh:mm tt".into() })
}

#[cfg(windows)]
fn taskbar_shows_seconds() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            w!("ShowSecondsInSystemClock"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    status.is_ok() && value != 0
}

/// "HH:mm" against "hh:mm tt"; text between single quotes is literal.
fn is_24h_pattern(pattern: &str) -> bool {
    pattern.split('\'').step_by(2).any(|part| part.contains('H'))
}

/// The tray menu's and the notifications' own words. `%@` is filled in by the caller.
pub fn tr(lang: &str, key: &'static str) -> &'static str {
    if lang != "tr" {
        return key;
    }
    match key {
        "Open Leftover" => "Leftover'ı aç",
        "Refresh all" => "Tümünü yenile",
        "Settings…" => "Ayarlar…",
        "Quit" => "Çık",
        "Leftover Settings" => "Leftover Ayarları",
        "%@ limit reached" => "%@ limitine ulaşıldı",
        "%@ has reset" => "%@ sıfırlandı",
        "%@ finished" => "%@ tamamlandı",
        "Its %@ limit is spent." => "%@ doldu.",
        "Its %@ limit is available again." => "%@ yeniden kullanılabilir.",
        _ => key,
    }
}

/// A limit's name or a provider's note, in the chosen language.
pub fn published(lang: &str, text: &str) -> String {
    if lang != "tr" {
        return text.to_string();
    }
    let known = match text {
        "Current session" => "Geçerli oturum",
        "Weekly (all models)" => "Haftalık (tüm modeller)",
        "Weekly" => "Haftalık",
        "Weekly (Opus)" => "Haftalık (Opus)",
        "Weekly (model-scoped)" => "Haftalık (modele özel)",
        "Weekly limit" | "Weekly Limit" => "Haftalık limit",
        "Monthly limit" | "Monthly Limit" => "Aylık limit",
        "5-hour Limit" | "5-Hour Limit" | "5h limit" => "5 saatlik limit",
        "Spend limit" => "Harcama limiti",
        "Included usage" => "Plana dahil kullanım",
        "API usage" => "API kullanımı",
        "On demand" => "İsteğe bağlı kullanım",
        "Premium requests" => "Premium istekler",
        "Chat requests" => "Sohbet istekleri",
        "Completions" => "Tamamlamalar",
        "Credits" => "Krediler",
        "Context window" => "Bağlam penceresi",
        "Credits this session" => "Bu oturumun kredisi",
        "Gemini Models" => "Gemini modelleri",
        "Claude and GPT models" => "Claude ve GPT modelleri",
        "Requests today · no limit published" => "Bugünkü istekler · yayımlanmış limit yok",
        "Code review" => "Kod inceleme",
        "No Claude Code credential found" => "Claude Code oturumu bulunamadı",
        "Credential expired — run claude once in a terminal to renew it" => "Oturumun süresi doldu. Yenilemek için terminalde bir kez claude çalıştır",
        "Claude Code sign-in expired and cannot renew — sign in again" => "Claude Code oturumu yenilenemiyor. Yeniden giriş yap",
        "Claude Desktop has not refreshed usage — open it to update" => "Claude Desktop kullanımı yenilemedi. Güncellemek için aç",
        "Run gh auth login — Leftover borrows the GitHub CLI's session." => "Terminalde gh auth login çalıştır; Leftover GitHub CLI oturumunu okur.",
        "Run grok login — it signs in and refreshes the token this reads." => "Terminalde grok login çalıştır.",
        "Run opencode auth login to sign in to OpenCode." => "OpenCode'a girmek için terminalde opencode auth login çalıştır.",
        "Sign in to Cursor (the editor) to see usage." => "Kullanımı görmek için Cursor'da giriş yap.",
        "Sign in with the Command Code app to read your usage" => "Kullanımı görmek için Command Code uygulamasında giriş yap",
        "No OpenCode Go subscription on this account" => "Bu hesapta OpenCode Go aboneliği yok",
        "No usable Z.ai key found (ZCode, OpenCode or a glm.json key file)" => "Kullanılabilir bir Z.ai anahtarı bulunamadı (ZCode, OpenCode ya da glm.json)",
        "Cursor session was rejected — sign in again in the editor" => "Cursor oturumu reddedildi. Editörde yeniden giriş yap",
        "GitHub session was rejected — run gh auth login again" => "GitHub oturumu reddedildi. gh auth login komutunu yeniden çalıştır",
        "Grok session was rejected — run grok login again" => "Grok oturumu reddedildi. grok login komutunu yeniden çalıştır",
        "Z.ai rejected the key — renew it in the tool that holds it" => "Z.ai anahtarı reddetti. Anahtarı kullandığın araçta yenile",
        "GitHub is rate limiting; the last reading stands" | "Grok is rate limiting; the last reading stands" => "İstek sınırına ulaşıldı; son ölçüm gösteriliyor",
        "Antigravity is closed — last reading kept" => "Antigravity kapalı; son ölçüm gösteriliyor",
        "WorkBuddy has not recorded a session yet" => "WorkBuddy henüz bir oturum kaydetmedi",
        "Mistral reported no active budget on this account" => "Mistral bu hesapta etkin bir bütçe bildirmedi",
        // Codex names a window by its length alone: "3h limit", "14d limit".
        _ => return sized_limit(text).unwrap_or_else(|| text.to_string()),
    };
    known.to_string()
}

fn sized_limit(text: &str) -> Option<String> {
    let size = text.strip_suffix(" limit")?;
    let (number, unit) = size.split_at(size.len().checked_sub(1)?);
    number.parse::<u32>().ok()?;
    let unit = match unit {
        "m" => "dakikalık",
        "h" => "saatlik",
        "d" => "günlük",
        _ => return None,
    };
    Some(format!("{number} {unit} limit"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_language_wins_over_the_system() {
        assert_eq!(resolve("tr"), "tr");
        assert_eq!(resolve("en"), "en");
    }

    #[test]
    fn an_unknown_name_shows_as_it_came() {
        assert_eq!(published("tr", "Weekly limit"), "Haftalık limit");
        assert_eq!(published("tr", "Moon phase limit"), "Moon phase limit");
        assert_eq!(published("en", "Weekly limit"), "Weekly limit");
        assert_eq!(published("tr", "14d limit"), "14 günlük limit");
        assert_eq!(published("tr", "Odd limit"), "Odd limit");
    }

    #[test]
    fn the_hour_symbol_outside_quotes_decides_the_clock() {
        assert!(is_24h_pattern("HH:mm"));
        assert!(!is_24h_pattern("h:mm tt"));
        assert!(!is_24h_pattern("h 'H' mm tt"));
    }
}
