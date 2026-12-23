//! Every account the app reads, reduced to one row each. The panel, the tray icon, the settings
//! window and the notifications all work from these rows, so they cannot disagree.

use crate::state::{ST_ATTENTION, ST_RUNNING};
use crate::usage::{LimitWindow, UsageSnapshot};
use crate::{config::Config, i18n, lock_or_recover, AppState};
use serde::Serialize;

/// Every provider besides Claude, whose accounts are listed one by one. In the panel's order.
pub const PROVIDERS: [(&str, &str); 11] = [
    ("codex", "Codex"),
    ("cursor", "Cursor"),
    ("copilot", "Copilot"),
    ("grok", "Grok"),
    ("gemini", "Antigravity"),
    ("glm", "GLM"),
    ("opencode", "OpenCode"),
    ("commandcode", "Command Code"),
    ("deepseek", "DeepSeek"),
    ("mistral", "Mistral"),
    ("workbuddy", "WorkBuddy"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    /// The provider's id, or `claude@<account>`.
    pub id: String,
    pub provider: String,
    pub name: String,
    /// The plan or address under the title.
    pub account: String,
    pub status: String,
    pub note: String,
    pub fetched_at: u64,
    pub retry_at: u64,
    /// The ring's level, 0–1. None when nothing here has a published limit.
    pub used: Option<f64>,
    /// What stands in for a percentage: an amount of money or a count.
    pub meter: String,
    pub windows: Vec<Window>,
    /// "busy", "waiting" or ""
    pub work: String,
    pub sessions: Vec<Session>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Window {
    pub id: String,
    pub label: String,
    pub group: String,
    pub used: Option<f64>,
    pub meter: String,
    pub derived: bool,
    pub resets_at: Option<u64>,
    /// "session" or "week": shown side by side as a card, as the Mac pairs them. Empty for a row
    pub card: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Session {
    pub name: String,
    pub state: String,
    pub since: u64,
}

impl Row {
    /// Worth a place in the panel: it has numbers, or it had them and says why it does not now.
    pub fn listed(&self) -> bool {
        !self.windows.is_empty() || matches!(self.status.as_str(), "error" | "stale" | "backoff")
    }

    pub fn fresh(&self) -> bool {
        self.status == "ok"
    }
}

/// The five-hour limit of each group and the weekly one beside it, by index. As the Mac's `LimitPair`:
/// only one of each, or a card could not say which it means.
fn pairs(windows: &[LimitWindow]) -> Vec<(usize, usize)> {
    let five_hours = |w: &LimitWindow| matches!(w.label.as_str(), "Current session" | "5h limit" | "5-hour Limit");
    let week = |w: &LimitWindow| matches!(w.label.as_str(), "Weekly" | "Weekly limit" | "Weekly Limit" | "Weekly (all models)");
    let only = |group: &Option<String>, matching: &dyn Fn(&LimitWindow) -> bool| {
        let mut found = windows.iter().enumerate().filter(|(_, w)| w.group == *group && w.metered() && matching(w)).map(|(i, _)| i);
        found.next().filter(|_| found.next().is_none())
    };
    let mut groups: Vec<_> = windows.iter().map(|w| &w.group).collect();
    groups.dedup();
    groups.into_iter().filter_map(|g| Some((only(g, &five_hours)?, only(g, &week)?))).collect()
}

fn meter(w: &LimitWindow) -> String {
    w.amount.clone().or_else(|| w.count.map(|n| n.to_string())).unwrap_or_default()
}

/// The window a provider's ring means, by id as the Mac's `headlineID`: a window dropping out of a
/// reply shows a dash rather than quietly promoting another one into its place.
fn headline<'a>(provider: &str, windows: &'a [LimitWindow], cfg: &Config) -> Option<&'a LimitWindow> {
    let by_id = |id: &str| windows.iter().find(|w| w.id == id);
    match provider {
        // An Enterprise seat has no session, only its spend limit
        "claude" => by_id("session").or_else(|| by_id("spend")),
        "codex" => by_id("primary"),
        "cursor" => by_id("included").or_else(|| by_id("api")),
        "copilot" => by_id("premium_interactions").or_else(|| windows.first()),
        "grok" => by_id("credits").or_else(|| windows.first()),
        "glm" => by_id("session"),
        "opencode" => by_id("rolling"),
        "commandcode" => by_id("monthly"),
        "deepseek" => by_id("credits").or_else(|| by_id("balance")).or_else(|| by_id("today")),
        "workbuddy" => by_id("context"),
        "gemini" => antigravity_lane(windows, &cfg.antigravity_limit, &cfg.antigravity_model),
        _ => windows.first(),
    }
}

fn tightest<'a>(windows: impl Iterator<Item = &'a LimitWindow>) -> Option<&'a LimitWindow> {
    windows.filter(|w| w.metered()).max_by(|a, b| a.used.total_cmp(&b.used).then_with(|| b.id.cmp(&a.id)))
}

/// Within the chosen model family, the tightest lane of the chosen cadence; on "automatic", the
/// tightest lane that still has room, or the tightest of all once every one is spent.
fn antigravity_lane<'a>(windows: &'a [LimitWindow], limit: &str, model: &str) -> Option<&'a LimitWindow> {
    let family = |w: &LimitWindow| {
        let id = w.id.to_lowercase();
        if id.starts_with("gemini") { "gemini" } else if id.starts_with("3p") || id.starts_with("claude") { "3p" } else { "" }
    };
    let cadence = |w: &LimitWindow| if format!("{} {}", w.id, w.label).to_lowercase().contains("weekly") { "weekly" } else { "5h" };
    let own: Vec<_> = windows.iter().filter(|w| family(w) == model).collect();
    let lanes: Vec<_> = if own.is_empty() { windows.iter().collect() } else { own };
    tightest(lanes.iter().copied().filter(|w| limit != "automatic" && cadence(w) == limit))
        .or_else(|| tightest(lanes.iter().copied().filter(|w| w.used < 1.0)))
        .or_else(|| tightest(lanes.iter().copied()))
        .or_else(|| lanes.first().copied())
}

fn row(id: &str, provider: &str, name: &str, snap: &UsageSnapshot, cfg: &Config, lang: &str) -> Row {
    let head = headline(provider, &snap.windows, cfg);
    let pairs = pairs(&snap.windows);
    Row {
        id: id.into(),
        provider: provider.into(),
        name: name.into(),
        status: snap.status.clone(),
        note: i18n::published(lang, &snap.note),
        fetched_at: snap.fetched_at,
        retry_at: snap.backoff_until,
        used: head.filter(|w| w.metered() && w.used.is_finite()).map(|w| w.used.max(0.0)),
        meter: head.map(meter).unwrap_or_default(),
        windows: snap.windows.iter().enumerate().map(|(i, w)| Window {
            id: w.id.clone(),
            label: i18n::published(lang, &w.label),
            group: w.group.as_deref().map(|g| i18n::published(lang, g)).unwrap_or_default(),
            used: (w.metered() && w.used.is_finite()).then_some(w.used.max(0.0)),
            meter: meter(w),
            derived: w.derived,
            resets_at: w.resets_at,
            card: pairs.iter().find_map(|&(five, week)| if i == five { Some("session") } else if i == week { Some("week") } else { None }).unwrap_or(""),
        }).collect(),
        ..Default::default()
    }
}

/// Every account, Claude's first, whether or not it has anything to show. Hidden providers are left out.
pub fn rows(st: &AppState, lang: &str) -> Vec<Row> {
    let cfg = lock_or_recover(&st.cfg).clone();
    let mut out = claude_rows(st, &cfg, lang);
    for (id, name) in PROVIDERS {
        if cfg.hidden.iter().any(|h| h == id) {
            continue;
        }
        let mut r = row(id, id, name, &lock_or_recover(st.reading(id)), &cfg, lang);
        for a in lock_or_recover(&st.activity).iter().filter(|a| a.provider == id) {
            r.sessions.push(Session { name: a.name.clone(), state: a.state.clone(), since: a.since });
        }
        out.push(r);
    }
    for r in &mut out {
        r.work = ["waiting", "busy"].into_iter().find(|s| r.sessions.iter().any(|x| x.state == *s)).unwrap_or("").into();
    }
    out
}

fn claude_rows(st: &AppState, cfg: &Config, lang: &str) -> Vec<Row> {
    let usage = lock_or_recover(&st.usage).clone();
    let sessions = lock_or_recover(&st.store).active();
    crate::claude_accounts::profiles(cfg).into_iter().filter(|p| p.enabled).map(|p| {
        let id = format!("claude@{}", p.id);
        let mut r = match usage.accounts.iter().find(|a| a.id == p.id) {
            Some(a) => {
                let snap = UsageSnapshot {
                    status: a.status.clone(),
                    windows: a.windows.clone(),
                    fetched_at: a.fetched_at,
                    note: a.note.clone(),
                    backoff_until: a.backoff_until,
                    ..Default::default()
                };
                let mut r = row(&id, "claude", &p.name, &snap, cfg, lang);
                r.account = a.plan.clone().unwrap_or_default();
                r
            }
            None => row(&id, "claude", &p.name, &UsageSnapshot::default(), cfg, lang),
        };
        r.sessions = sessions.iter()
            .filter(|s| crate::sessions::account(&s.id) == p.id)
            .filter_map(|s| {
                let state = match s.state.as_str() {
                    ST_RUNNING => "busy",
                    ST_ATTENTION => "waiting",
                    _ => return None,
                };
                Some(Session { name: s.title.clone(), state: state.into(), since: s.started })
            })
            .collect();
        r
    }).collect()
}

/// Sample accounts for `LEFTOVER_DEMO=1`, at levels that show every colour. The same accounts and
/// numbers as the Mac's demo, so the two screenshots match.
pub fn demo(now: u64, lang: &str) -> Vec<Row> {
    const MIN: u64 = 60_000;
    const DAY: u64 = 24 * 60 * MIN;
    let window = |id: &str, label: &str, used: f64, reset: u64| LimitWindow {
        id: id.into(), label: label.into(), used, resets_at: Some(now + reset), ..Default::default()
    };
    let cfg = Config::default();
    let make = |id: &str, provider: &str, name: &str, windows: Vec<LimitWindow>| {
        let snap = UsageSnapshot { status: "ok".into(), fetched_at: now, windows, ..Default::default() };
        row(id, provider, name, &snap, &cfg, lang)
    };
    let mut rows = vec![
        make("claude@default", "claude", "Claude", vec![
            window("session", "Current session", 0.93, 51 * MIN),
            window("weekly_all", "Weekly (all models)", 0.38, 3 * DAY + 5 * 60 * MIN),
        ]),
        make("codex", "codex", "Codex", vec![
            window("primary", "5h limit", 0.21, 180 * MIN),
            window("secondary", "Weekly limit", 0.44, 3 * DAY + 5 * 60 * MIN),
        ]),
        make("cursor", "cursor", "Cursor", vec![window("included", "Included usage", 0.52, 12 * DAY)]),
        make("copilot", "copilot", "Copilot", vec![window("premium_interactions", "Premium requests", 0.12, 9 * DAY)]),
        make("grok", "grok", "Grok", vec![window("credits", "Weekly limit", 0.64, 4 * DAY)]),
        make("glm", "glm", "GLM", vec![
            window("session", "5-hour Limit", 0.08, 240 * MIN),
            window("weekly", "Weekly limit", 0.31, 5 * DAY),
        ]),
    ];
    rows[0].account = "Max".into();
    rows[0].work = "busy".into();
    rows[0].sessions = vec![Session { name: "leftover".into(), state: "busy".into(), since: now - 90_000 }];
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: &str, used: f64) -> LimitWindow {
        LimitWindow { id: id.into(), label: id.into(), used, ..Default::default() }
    }

    #[test]
    fn a_missing_headline_window_is_a_dash_not_another_window() {
        let snap = UsageSnapshot { status: "ok".into(), windows: vec![w("weekly_all", 0.4)], ..Default::default() };
        let r = row("claude@default", "claude", "Claude", &snap, &Config::default(), "en");
        assert_eq!(r.used, None);
        assert!(r.listed());
    }

    #[test]
    fn money_and_counts_show_as_text() {
        let mut credit = w("balance", 0.0);
        credit.amount = Some("$4.20".into());
        let snap = UsageSnapshot { status: "ok".into(), windows: vec![credit], ..Default::default() };
        let r = row("deepseek", "deepseek", "DeepSeek", &snap, &Config::default(), "en");
        assert_eq!((r.used, r.meter.as_str()), (None, "$4.20"));
    }

    #[test]
    fn a_tool_that_was_never_signed_in_takes_no_room() {
        for status in ["", "absent", "none", "needsAuth"] {
            let snap = UsageSnapshot { status: status.into(), ..Default::default() };
            assert!(!row("codex", "codex", "Codex", &snap, &Config::default(), "en").listed(), "{status}");
        }
    }

    #[test]
    fn antigravity_reads_its_family_and_skips_a_spent_lane() {
        let lanes = [w("gemini-5h", 1.0), w("gemini-weekly", 0.3), w("3p-5h", 0.9)];
        assert_eq!(antigravity_lane(&lanes, "automatic", "gemini").unwrap().id, "gemini-weekly");
        assert_eq!(antigravity_lane(&lanes, "5h", "gemini").unwrap().id, "gemini-5h");
        assert_eq!(antigravity_lane(&lanes, "automatic", "3p").unwrap().id, "3p-5h");
    }

    #[test]
    fn only_an_unambiguous_five_hour_and_weekly_pair_becomes_cards() {
        let w = |label: &str, group: Option<&str>| LimitWindow {
            label: label.into(), group: group.map(Into::into), used: 0.5, ..Default::default()
        };
        assert_eq!(pairs(&[w("Current session", None), w("Weekly (all models)", None), w("Weekly (Opus)", None)]), [(0, 1)]);
        assert_eq!(pairs(&[w("5-hour Limit", Some("a")), w("Weekly Limit", Some("a")), w("5-hour Limit", Some("b")), w("Weekly Limit", Some("b"))]), [(0, 1), (2, 3)]);
        assert!(pairs(&[w("Current session", None)]).is_empty());
        assert!(pairs(&[w("5h limit", None), w("5h limit", None), w("Weekly limit", None)]).is_empty());
    }
}
