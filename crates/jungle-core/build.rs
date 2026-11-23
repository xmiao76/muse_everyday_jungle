//! Generates identity constants from the repo-root `identity.json` — the
//! single identity source shared by info(), the web shell, the release
//! filename and the README. Fails the build on any missing/malformed field.
use std::env;
use std::fs;
use std::path::Path;

const FIELDS: [(&str, &str); 8] = [
    ("title", "TITLE"),
    ("gameVersion", "GAME_VERSION"),
    ("model", "MODEL"),
    ("codeAgent", "CODE_AGENT"),
    ("modelPlatform", "MODEL_PLATFORM"),
    ("githubUrl", "GITHUB_URL"),
    ("engineVersion", "ENGINE_VERSION"),
    ("runtime", "RUNTIME"),
];

fn extract(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => return None,
            },
            _ => out.push(c),
        }
    }
    None
}

fn rust_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let path = Path::new(&manifest).join("../../identity.json");
    println!("cargo:rerun-if-changed={}", path.display());
    let json = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read identity file {}: {e}", path.display()));
    let mut out = String::from("// @generated from identity.json by jungle-core/build.rs\n");
    for (key, const_name) in FIELDS {
        let value = extract(&json, key)
            .unwrap_or_else(|| panic!("identity.json is missing or has a malformed string field \"{key}\""));
        out.push_str(&format!("pub const {const_name}: &str = \"{}\";\n", rust_escape(&value)));
    }
    let dest = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("identity.rs");
    fs::write(&dest, out).expect("write generated identity.rs");
}
