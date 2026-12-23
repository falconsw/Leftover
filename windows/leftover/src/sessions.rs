//! Which Claude account a session belongs to: a transcript sits under its own account's config
//! folder (`~/.claude/projects/…`, `~/.claude-<slug>/projects/…`), so its path says so.

use std::collections::HashMap;
use std::path::{Component, Path};
use std::sync::Mutex;

const MAX_OWNERS: usize = 400;

static OWNERS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Requires the actual home/config/projects layout, not a `.claude` folder inside some project.
fn account_of(path: &Path, home: &Path) -> Option<String> {
    let mut parts = path.strip_prefix(home).ok()?.components();
    let (Component::Normal(config), Component::Normal(projects)) = (parts.next()?, parts.next()?) else { return None };
    if projects != "projects" {
        return None;
    }
    match config.to_str()? {
        ".claude" => Some("default".into()),
        other => other.strip_prefix(".claude-").filter(|slug| !slug.is_empty() && *slug != "default").map(str::to_string),
    }
}

pub fn record(path: &Path, session: &str) {
    let Some(account) = dirs::home_dir().and_then(|home| account_of(path, &home)) else { return };
    let mut owners = OWNERS.lock().unwrap_or_else(|e| e.into_inner());
    let map = owners.get_or_insert_with(HashMap::new);
    // Only recent sessions matter, so a full table simply starts over.
    if map.len() >= MAX_OWNERS && !map.contains_key(session) {
        map.clear();
    }
    map.insert(session.to_string(), account);
}

/// A session whose transcript names no account counts for the default one.
pub fn account(session: &str) -> String {
    let owners = OWNERS.lock().unwrap_or_else(|e| e.into_inner());
    owners.as_ref().and_then(|m| m.get(session).cloned()).unwrap_or_else(|| "default".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_folder_names_the_account() {
        let home = Path::new("/home/me");
        assert_eq!(account_of(Path::new("/home/me/.claude/projects/x/a.jsonl"), home).as_deref(), Some("default"));
        assert_eq!(account_of(Path::new("/home/me/.claude-work/projects/x/a.jsonl"), home).as_deref(), Some("work"));
        assert_eq!(account_of(Path::new("/home/me/code/.claude/projects/a.jsonl"), home), None);
        assert_eq!(account_of(Path::new("/home/me/.claude/todos/a.json"), home), None);
    }
}
