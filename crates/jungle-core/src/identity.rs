//! Single identity constants module (brief §Identity).
//! `identity.json` at the repo root is the source of truth; the title and the
//! release filename are DERIVED here, so `info()`, the menu, the filename and
//! the README can never disagree. No new dependencies, no WASI imports.

const RAW: &str = include_str!("../../../identity.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub model: String,
    pub code_agent: String,
    pub model_platform: String,
    pub github_url: String,
    pub game_version: String,
    pub engine_version: String,
    pub runtime: String,
}

/// Minimal parser for the fixed identity.json schema (flat string values).
fn get_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let mut rest = json;
    loop {
        let i = rest.find(&pat)?;
        let after = &rest[i + pat.len()..];
        let after = after.trim_start();
        if !after.starts_with(':') {
            rest = &after[1.min(after.len())..];
            continue;
        }
        let mut v = after[1..].trim_start();
        if !v.starts_with('"') {
            return None;
        }
        v = &v[1..];
        let mut out = String::new();
        let mut esc = false;
        for c in v.chars() {
            if esc {
                match c {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    _ => return None,
                }
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                return Some(out.trim().to_string());
            } else {
                out.push(c);
            }
        }
        return None;
    }
}

pub fn load() -> Identity {
    let req = |k: &str| get_str(RAW, k).unwrap_or_default();
    Identity {
        model: req("model"),
        code_agent: req("codeAgent"),
        model_platform: req("modelPlatform"),
        github_url: req("githubUrl"),
        game_version: req("gameVersion"),
        engine_version: req("engineVersion"),
        runtime: req("runtime"),
    }
}

/// Validation mirroring scripts/identity.mjs (admission #6 rules).
pub fn validate(id: &Identity) -> Vec<String> {
    let mut errs = Vec::new();
    for (k, v) in [
        ("model", &id.model),
        ("codeAgent", &id.code_agent),
        ("modelPlatform", &id.model_platform),
        ("githubUrl", &id.github_url),
        ("gameVersion", &id.game_version),
        ("engineVersion", &id.engine_version),
        ("runtime", &id.runtime),
    ] {
        if v.len() > 160 {
            errs.push(format!("{k} exceeds 160 chars"));
        }
    }
    for (k, v) in [
        ("model", &id.model),
        ("codeAgent", &id.code_agent),
        ("githubUrl", &id.github_url),
        ("gameVersion", &id.game_version),
        ("runtime", &id.runtime),
    ] {
        if v.is_empty() {
            errs.push(format!("{k} must be non-empty"));
        }
    }
    if !id.github_url.starts_with("https://github.com/") {
        errs.push("githubUrl must start with https://github.com/".to_string());
    }
    let dots = id.game_version.split('.').count() == 3
        && id.game_version.chars().all(|c| c.is_ascii_digit() || c == '.');
    if !dots {
        errs.push("gameVersion must look like MAJOR.MINOR.PATCH".to_string());
    }
    errs
}

/// Slugify one segment: lowercase, runs outside a-z0-9 collapse to one
/// hyphen, edge hyphens trimmed.
pub fn slug_segment(raw: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in raw.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Title built in code from the identity constants (brief: never hand-typed).
/// No `Jungle` prefix; the `official` platform appends as the empty string.
pub fn title(id: &Identity) -> String {
    let mut t = format!("{} · {}", id.model, id.code_agent);
    if !id.model_platform.is_empty() && id.model_platform != "official" {
        t.push_str(&format!(" · {}", id.model_platform));
    }
    t
}

/// Release filename; no `jungle` prefix. The platform segment follows the
/// title rule: present only when non-empty and not `official`.
pub fn arena_filename(id: &Identity) -> String {
    let mut parts = vec![slug_segment(&id.model), slug_segment(&id.code_agent)];
    if !id.model_platform.is_empty() && id.model_platform != "official" {
        parts.push(slug_segment(&id.model_platform));
    }
    parts.push(id.game_version.clone());
    parts.join("-") + ".wasm"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex() -> Identity {
        Identity {
            model: "Claude-Opus-5.5".into(),
            code_agent: "ClaudeCode".into(),
            model_platform: "official".into(),
            github_url: "https://github.com/x/y".into(),
            game_version: "1.1.0".into(),
            engine_version: "".into(),
            runtime: "r".into(),
        }
    }

    #[test]
    fn brief_example() {
        let id = ex();
        assert_eq!(slug_segment(&id.model), "claude-opus-5-5");
        assert_eq!(slug_segment(&id.code_agent), "claudecode");
        assert_eq!(
            arena_filename(&id),
            "claude-opus-5-5-claudecode-1.1.0.wasm"
        );
        assert_eq!(title(&id), "Claude-Opus-5.5 · ClaudeCode");
        // Metadata still stores `official`; only the name omits it.
        assert_eq!(id.model_platform, "official");
    }

    #[test]
    fn named_platform_kept() {
        let mut id = ex();
        id.model_platform = "SomeProvider".to_string();
        assert_eq!(
            arena_filename(&id),
            "claude-opus-5-5-claudecode-someprovider-1.1.0.wasm"
        );
        assert_eq!(title(&id), "Claude-Opus-5.5 · ClaudeCode · SomeProvider");
    }

    #[test]
    fn empty_platform_omitted() {
        let mut id = ex();
        id.model_platform.clear();
        assert_eq!(arena_filename(&id), "claude-opus-5-5-claudecode-1.1.0.wasm");
        assert_eq!(title(&id), "Claude-Opus-5.5 · ClaudeCode");
    }

    #[test]
    fn repo_identity_valid_and_derived() {
        let id = load();
        assert!(validate(&id).is_empty(), "{:?}", validate(&id));
        assert_eq!(title(&id), format!("{} · {}", id.model, id.code_agent));
        assert!(arena_filename(&id).ends_with(&format!("-{}.wasm", id.game_version)));
        assert!(!arena_filename(&id).starts_with("jungle-"));
    }
}
