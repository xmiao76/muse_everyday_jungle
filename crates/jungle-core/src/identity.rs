//! Identity constants (generated from the repo-root `identity.json`) plus
//! the release-filename logic. `info()`, the standalone menu, the release
//! filename and the README all derive from these values so they cannot
//! disagree.
include!(concat!(env!("OUT_DIR"), "/identity.rs"));

/// Slugify one filename segment: lowercase; every run of characters outside
/// `a-z0-9` collapses to one hyphen; hyphens trimmed at the edges.
pub fn slugify(segment: &str) -> String {
    let mut out = String::new();
    let mut pending_hyphen = false;
    for c in segment.chars() {
        if c.is_ascii_alphanumeric() {
            if pending_hyphen && !out.is_empty() {
                out.push('-');
            }
            pending_hyphen = false;
            out.push(c.to_ascii_lowercase());
        } else {
            pending_hyphen = true;
        }
    }
    out
}

/// Does this platform add a naming segment? Only a non-empty platform that
/// is not `official` does — `official` (like empty) appends as the empty
/// string. This is a naming rule only; metadata still stores `official`.
fn platform_adds_segment(model_platform: &str) -> bool {
    let p = model_platform.trim();
    !p.is_empty() && p != "official"
}

/// `<model>-<code-agent>[-<model-platform>]-<version>.wasm` from the given
/// identity values (no `jungle` prefix; the slugified form of the title
/// parts, plus the version). The platform segment follows
/// `platform_adds_segment`; the version keeps its dots.
pub fn arena_filename_for(model: &str, code_agent: &str, model_platform: &str, version: &str) -> String {
    let mut name = format!("{}-{}", slugify(model), slugify(code_agent));
    if platform_adds_segment(model_platform) {
        name.push('-');
        name.push_str(&slugify(model_platform.trim()));
    }
    name.push('-');
    name.push_str(version);
    name.push_str(".wasm");
    name
}

/// The release filename for this build's own identity.
pub fn arena_filename() -> String {
    arena_filename_for(MODEL, CODE_AGENT, MODEL_PLATFORM, GAME_VERSION)
}

/// The game title, built from the identity parts (never hand-typed):
/// `<model> · <code-agent>` plus ` · <model-platform>` only when the
/// platform adds a segment (non-empty and not `official`). Parts are
/// verbatim (trimmed, not slugified); the title never contains the version
/// and is stable across releases of the same identity — the Arena groups
/// entries by it, with `official` and empty naming identically.
pub fn game_title_for(model: &str, code_agent: &str, model_platform: &str) -> String {
    let mut title = format!("{} \u{b7} {}", model.trim(), code_agent.trim());
    if platform_adds_segment(model_platform) {
        title.push_str(&format!(" \u{b7} {}", model_platform.trim()));
    }
    title
}

/// This build's game title.
pub fn game_title() -> String {
    game_title_for(MODEL, CODE_AGENT, MODEL_PLATFORM)
}

/// A required filename segment must not slugify to nothing.
pub fn validate_identity() -> Result<(), String> {
    for (label, value) in [("model", MODEL), ("code-agent", CODE_AGENT), ("game-version", GAME_VERSION)] {
        if slugify(value).is_empty() {
            return Err(format!("identity field {label} ({value:?}) slugifies to empty"));
        }
    }
    if !MODEL_PLATFORM.is_empty() && slugify(MODEL_PLATFORM).is_empty() {
        return Err(format!("identity field model-platform ({MODEL_PLATFORM:?}) slugifies to empty"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_example() {
        // Brief examples: `official` adds no segment; a named provider does.
        assert_eq!(
            arena_filename_for("Claude-Opus-5.5", "ClaudeCode", "official", "1.1.0"),
            "claude-opus-5-5-claudecode-1.1.0.wasm"
        );
        assert_eq!(
            arena_filename_for("Claude-Opus-5.5", "ClaudeCode", "SomeProvider", "1.1.0"),
            "claude-opus-5-5-claudecode-someprovider-1.1.0.wasm"
        );
    }

    #[test]
    fn own_release_filename() {
        assert_eq!(
            arena_filename(),
            "muse-wonder-1-0-contributor-deepseek-harness-1.5.0.wasm"
        );
        validate_identity().unwrap();
    }

    #[test]
    fn title_composition() {
        // Brief examples.
        assert_eq!(
            game_title_for("Claude-Opus-5.5", "ClaudeCode", "official"),
            "Claude-Opus-5.5 \u{b7} ClaudeCode"
        );
        assert_eq!(
            game_title_for("Claude-Opus-5.5", "ClaudeCode", "SomeProvider"),
            "Claude-Opus-5.5 \u{b7} ClaudeCode \u{b7} SomeProvider"
        );
        // Our title: verbatim parts, `official` adds nothing, no version.
        assert_eq!(
            game_title(),
            "muse-wonder-1.0-contributor \u{b7} DeepSeek Harness"
        );
        // Empty names identically to official; parts are trimmed.
        assert_eq!(
            game_title_for(" Claude-Opus-5.5 ", " ClaudeCode ", ""),
            "Claude-Opus-5.5 \u{b7} ClaudeCode"
        );
    }

    #[test]
    fn empty_platform_omits_segment() {
        assert_eq!(
            arena_filename_for("Claude-Opus-5.5", "ClaudeCode", "", "1.1.0"),
            "claude-opus-5-5-claudecode-1.1.0.wasm"
        );
    }

    #[test]
    fn slug_rules() {
        assert_eq!(slugify("DeepSeek  Harness"), "deepseek-harness");
        assert_eq!(slugify("--a--b--"), "a-b");
        assert_eq!(slugify("A.B_C"), "a-b-c");
        assert_eq!(slugify("  Muse--Wonder!! 1.0 "), "muse-wonder-1-0");
        assert_eq!(slugify("already-slugged-2"), "already-slugged-2");
        assert_eq!(slugify("!!!"), "");
    }
}
