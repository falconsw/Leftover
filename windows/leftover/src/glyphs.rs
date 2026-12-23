//! Provider marks, compiled in from `glyphs/` (sources and licence in glyphs/NOTICE.md). They use
//! `currentColor`, so the page inlines them and they follow the theme.

use std::collections::HashMap;

const GLYPHS: [(&str, &str); 12] = [
    ("claude", include_str!("../glyphs/claude.svg")),
    ("codex", include_str!("../glyphs/codex.svg")),
    ("cursor", include_str!("../glyphs/cursor.svg")),
    ("copilot", include_str!("../glyphs/copilot.svg")),
    ("grok", include_str!("../glyphs/grok.svg")),
    ("gemini", include_str!("../glyphs/gemini.svg")),
    ("glm", include_str!("../glyphs/glm.svg")),
    ("opencode", include_str!("../glyphs/opencode.svg")),
    ("commandcode", include_str!("../glyphs/commandcode.svg")),
    ("deepseek", include_str!("../glyphs/deepseek.svg")),
    ("mistral", include_str!("../glyphs/mistral.svg")),
    ("workbuddy", include_str!("../glyphs/workbuddy.svg")),
];

#[tauri::command]
pub fn get_glyphs() -> HashMap<&'static str, &'static str> {
    GLYPHS.into_iter().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_provider_has_a_mark() {
        let glyphs = super::get_glyphs();
        for (id, _) in crate::readings::PROVIDERS {
            assert!(glyphs[id].contains("<svg"), "{id}");
        }
        assert!(glyphs["claude"].contains("<svg"));
    }
}
