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

/// `jungle-<model>-<code-agent>[-<model-platform>]-<version>.wasm` from the
/// given identity values. The platform segment is present whenever the
/// platform is non-empty (`official` included) and omitted only when empty;
/// the version keeps its dots.
pub fn arena_filename_for(model: &str, code_agent: &str, model_platform: &str, version: &str) -> String {
    let mut name = format!("jungle-{}-{}", slugify(model), slugify(code_agent));
    if !model_platform.is_empty() {
        name.push('-');
        name.push_str(&slugify(model_platform));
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
/// `Jungle — <model> · <code-agent>` plus ` · <model-platform>` whenever the
/// platform is non-empty. Parts are verbatim (trimmed, not slugified); the
/// title never contains the version and is stable across releases of the
/// same identity — the Arena groups entries by it.
pub fn game_title_for(model: &str, code_agent: &str, model_platform: &str) -> String {
    let mut title = format!("Jungle \u{2014} {} \u{b7} {}", model.trim(), code_agent.trim());
    if !model_platform.trim().is_empty() {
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
        assert_eq!(
            arena_filename_for("Claude-Opus-5.5", "ClaudeCode", "official", "1.1.0"),
            "jungle-claude-opus-5-5-claudecode-official-1.1.0.wasm"
        );
    }

    #[test]
    fn own_release_filename() {
        assert_eq!(
            arena_filename(),
            "jungle-muse-wonder-1-0-contributor-deepseek-harness-official-1.3.0.wasm"
        );
        validate_identity().unwrap();
    }

    #[test]
    fn title_composition() {
        // The brief's example.
        assert_eq!(
            game_title_for("Claude-Opus-5.5", "ClaudeCode", "official"),
            "Jungle \u{2014} Claude-Opus-5.5 \u{b7} ClaudeCode \u{b7} official"
        );
        // Our title: verbatim parts, platform included, no version.
        assert_eq!(
            game_title(),
            "Jungle \u{2014} muse-wonder-1.0-contributor \u{b7} DeepSeek Harness \u{b7} official"
        );
        // Empty platform omits the segment; parts are trimmed.
        assert_eq!(
            game_title_for(" Claude-Opus-5.5 ", " ClaudeCode ", ""),
            "Jungle \u{2014} Claude-Opus-5.5 \u{b7} ClaudeCode"
        );
    }

    #[test]
    fn empty_platform_omits_segment() {
        assert_eq!(
            arena_filename_for("Claude-Opus-5.5", "ClaudeCode", "", "1.1.0"),
            "jungle-claude-opus-5-5-claudecode-1.1.0.wasm"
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
