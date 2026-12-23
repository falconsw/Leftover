//! Notifications: a limit running out, a limit coming back, and an agent finishing its turn.

use crate::readings::Row;
use crate::reset_watch::ResetWatcher;
use crate::usage::{LimitWindow, UsageSnapshot};
use crate::{config::Config, i18n};
use std::collections::{HashMap, HashSet};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

/// A turn shorter than this was watched from start to finish; saying so is noise.
const MIN_TURN_MS: u64 = 15_000;
/// How long a session has to stay quiet before it counts as finished. The probes read files that
/// other apps are writing, and one missed read is not the end of a turn.
const SETTLE_MS: u64 = 4_000;

#[derive(Debug, PartialEq)]
pub enum Event {
    Spent { name: String, limit: String },
    Reset { name: String, limit: String },
    Finished { name: String, session: String },
}

struct Turn {
    name: String,
    since: u64,
    last_seen: u64,
    /// Waiting on the user, so its end is an answer rather than a finish.
    waiting: bool,
}

#[derive(Default)]
pub struct Watch {
    resets: HashMap<String, ResetWatcher>,
    /// Whether each window was spent when it was last read. The first reading only fills this in.
    spent: HashMap<(String, String), bool>,
    turns: HashMap<(String, String), Turn>,
}

impl Watch {
    pub fn observe(&mut self, rows: &[Row], now: u64) -> Vec<Event> {
        let mut events = Vec::new();
        for row in rows {
            if row.fresh() {
                // A grouped window is one model's own sub-limit; the account still works without it.
                for w in row.windows.iter().filter(|w| w.group.is_empty()) {
                    let Some(used) = w.used else { continue };
                    let spent = used >= 1.0;
                    if self.spent.insert((row.id.clone(), w.id.clone()), spent) == Some(false) && spent {
                        events.push(Event::Spent { name: row.name.clone(), limit: w.label.clone() });
                    }
                }
            }
            for e in self.resets.entry(row.id.clone()).or_default().observe(&snapshot(row), now) {
                events.push(Event::Reset { name: row.name.clone(), limit: e.window_label });
            }
        }
        self.finished(rows, now, &mut events);
        events
    }

    fn finished(&mut self, rows: &[Row], now: u64, events: &mut Vec<Event>) {
        let mut seen = HashSet::new();
        // Antigravity and OpenCode only show when they last wrote, which is not the end of a turn.
        for row in rows.iter().filter(|r| matches!(r.provider.as_str(), "claude" | "codex" | "cursor")) {
            for s in &row.sessions {
                let key = (row.id.clone(), s.name.clone());
                let turn = self.turns.entry(key.clone())
                    .or_insert(Turn { name: row.name.clone(), since: s.since.min(now), last_seen: now, waiting: false });
                turn.last_seen = now;
                turn.waiting = s.state == "waiting";
                seen.insert(key);
            }
        }
        self.turns.retain(|key, turn| {
            if seen.contains(key) || now.saturating_sub(turn.last_seen) < SETTLE_MS {
                return true;
            }
            if !turn.waiting && turn.last_seen.saturating_sub(turn.since) >= MIN_TURN_MS {
                events.push(Event::Finished { name: turn.name.clone(), session: key.1.clone() });
            }
            false
        });
    }
}

/// The reset watcher reads provider snapshots; a row carries the same numbers.
fn snapshot(row: &Row) -> UsageSnapshot {
    UsageSnapshot {
        status: row.status.clone(),
        fetched_at: row.fetched_at,
        windows: row.windows.iter().filter_map(|w| Some(LimitWindow {
            id: w.id.clone(),
            label: w.label.clone(),
            used: w.used?,
            resets_at: w.resets_at,
            group: (!w.group.is_empty()).then(|| w.group.clone()),
            ..Default::default()
        })).collect(),
        ..Default::default()
    }
}

pub fn send(app: &AppHandle, cfg: &Config, lang: &str, event: Event) {
    let (on, title, name, body) = match event {
        Event::Spent { name, limit } =>
            (cfg.notify_limit, "%@ limit reached", name, i18n::tr(lang, "Its %@ limit is spent.").replace("%@", &bare(lang, &limit))),
        Event::Reset { name, limit } =>
            (cfg.notify_reset, "%@ has reset", name, i18n::tr(lang, "Its %@ limit is available again.").replace("%@", &bare(lang, &limit))),
        Event::Finished { name, session } => (cfg.notify_finished, "%@ finished", name, session),
    };
    if !on {
        return;
    }
    let title = i18n::tr(lang, title).replace("%@", &name);
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        crate::applog(&format!("notification: {e}"));
    }
}

/// "Weekly limit" → "Weekly": the English sentences bring their own "limit".
fn bare(lang: &str, label: &str) -> String {
    if lang == "tr" {
        return label.to_string();
    }
    label.strip_suffix(" limit").or_else(|| label.strip_suffix(" Limit")).unwrap_or(label).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readings::{Session, Window};

    const NOW: u64 = 1_800_000_000_000;

    fn row(used: f64, at: u64) -> Row {
        Row {
            id: "codex".into(), provider: "codex".into(), name: "Codex".into(), status: "ok".into(), fetched_at: at,
            windows: vec![Window { id: "primary".into(), label: "5h limit".into(), used: Some(used),
                resets_at: Some(NOW + 3_600_000), ..Default::default() }],
            ..Default::default()
        }
    }

    fn working(since: u64, state: &str) -> Row {
        Row { sessions: vec![Session { name: "site".into(), state: state.into(), since }], ..row(0.2, NOW) }
    }

    #[test]
    fn a_limit_is_announced_once_when_it_runs_out() {
        let mut watch = Watch::default();
        assert!(watch.observe(&[row(0.9, NOW)], NOW).is_empty());
        assert_eq!(watch.observe(&[row(1.0, NOW + 1)], NOW + 1).len(), 1);
        assert!(watch.observe(&[row(1.0, NOW + 2)], NOW + 2).is_empty());
    }

    #[test]
    fn a_limit_already_spent_at_launch_is_not_news() {
        assert!(Watch::default().observe(&[row(1.0, NOW)], NOW).is_empty());
    }

    #[test]
    fn a_turn_finishes_after_it_settles() {
        let mut watch = Watch::default();
        watch.observe(&[working(NOW - 60_000, "busy")], NOW);
        assert!(watch.observe(&[row(0.2, NOW)], NOW + 1_000).is_empty(), "one quiet read is not the end");
        let events = watch.observe(&[row(0.2, NOW)], NOW + 5_000);
        assert_eq!(events, [Event::Finished { name: "Codex".into(), session: "site".into() }]);
    }

    #[test]
    fn a_short_turn_or_an_answered_question_is_not_announced() {
        let mut watch = Watch::default();
        watch.observe(&[working(NOW - 2_000, "busy")], NOW);
        assert!(watch.observe(&[row(0.2, NOW)], NOW + 5_000).is_empty());
        watch.observe(&[working(NOW - 60_000, "waiting")], NOW + 6_000);
        assert!(watch.observe(&[row(0.2, NOW)], NOW + 12_000).is_empty());
    }
}
