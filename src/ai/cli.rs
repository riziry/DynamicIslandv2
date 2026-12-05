//! Finding and running the providers' command-line tools (claude, agy, codex).

use super::*;

// ============================================================================
// CLI Discovery & Execution
// ============================================================================

pub(super) fn extra_cli_dirs() -> Vec<PathBuf> {
    let home = user_home();
    let mut v = vec![
        PathBuf::from(r"C:\Program Files\nodejs"),
        home.join(".local").join("bin"),
        home.join(".bun").join("bin"),
        home.join(".antigravity").join("bin"),
    ];
    if let Some(app) = env::var_os("APPDATA") {
        v.push(PathBuf::from(app).join("npm"));
    }
    if let Some(loc) = env::var_os("LOCALAPPDATA") {
        let lp = PathBuf::from(loc);
        v.push(lp.join("Programs").join("Antigravity").join("bin"));
        v.push(lp.join("agy").join("bin"));
    }
    v
}

pub fn which_cli(provider: &str) -> Option<String> {
    let name = cli_name(provider);
    let path_var = env::var("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = path_var
        .split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        .collect();
    dirs.extend(extra_cli_dirs());

    for d in &dirs {
        for ext in [".exe", ".cmd", ".bat"] {
            let f = d.join(format!("{}{}", name, ext));
            if f.is_file() {
                return Some(f.to_string_lossy().into_owned());
            }
        }
    }

    if provider == "claude" {
        let home = user_home();
        for root in [".vscode", ".vscode-insiders", ".cursor", ".windsurf"] {
            let ext_dir = home.join(root).join("extensions");
            if let Ok(rd) = fs::read_dir(&ext_dir) {
                let mut candidates: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with("anthropic.claude-code-"))
                            .unwrap_or(false)
                    })
                    .map(|p| p.join("resources").join("native-binary").join("claude.exe"))
                    .filter(|p| p.is_file())
                    .collect();
                candidates.sort();
                if let Some(best) = candidates.pop() {
                    return Some(best.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

pub(super) fn which_plain(name: &str) -> Option<String> {
    let path_var = env::var("PATH").unwrap_or_default();
    for d in path_var
        .split(';')
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        .chain(extra_cli_dirs())
    {
        for ext in [".exe", ".cmd"] {
            let f = d.join(format!("{}{}", name, ext));
            if f.is_file() {
                return Some(f.to_string_lossy().into_owned());
            }
        }
    }
    None
}

pub(super) fn resolve_cli_command(exe: &str, args: &[String]) -> Result<(String, Vec<String>), String> {
    let low = exe.to_ascii_lowercase();
    if low.ends_with(".cmd") || low.ends_with(".bat") {
        let raw = fs::read_to_string(exe).map_err(|e| e.to_string())?;
        let re = Regex::new(r#"(?i)%~?dp0%?\\([^"%\r\n]+?\.(?:js|cjs|mjs))"#).unwrap();
        let cap = re
            .captures(&raw)
            .ok_or_else(|| format!("Can't run {} safely.", exe))?;
        let dir = Path::new(exe).parent().unwrap_or_else(|| Path::new("."));
        let script = dir.join(&cap[1]).to_string_lossy().into_owned();
        let local_node = dir.join("node.exe");
        let node = if local_node.is_file() {
            local_node.to_string_lossy().into_owned()
        } else {
            which_plain("node").ok_or_else(|| "Node.js not found.".to_string())?
        };
        let mut out_args = Vec::with_capacity(args.len() + 1);
        out_args.push(script);
        out_args.extend(args.iter().cloned());
        Ok((node, out_args))
    } else {
        Ok((exe.to_string(), args.to_vec()))
    }
}

pub(super) fn run_quick(exe: &str, args: &[&str], _timeout_ms: u64) -> String {
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let Ok((bin, full_args)) = resolve_cli_command(exe, &owned) else {
        return String::new();
    };
    let work = ai_work_dir();
    let _ = fs::create_dir_all(&work);
    Command::new(bin)
        .args(full_args)
        .current_dir(work)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

pub(super) fn cli_signed_in(p: &str, exe: &str) -> bool {
    if p == "claude" {
        let out = run_quick(exe, &["auth", "status"], 12000);
        if let Ok(v) = serde_json::from_str::<Value>(strip_bom(&out)) {
            return v.get("loggedIn").and_then(|b| b.as_bool()).unwrap_or(false);
        }
        return false;
    }
    if p == "gpt" {
        let home = env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| user_home().join(".codex"));
        let auth = home.join("auth.json");
        if let Some(v) = read_json::<Value>(&auth) {
            let has_tok = v.get("tokens").map(|t| !t.is_null()).unwrap_or(false);
            let has_key = v
                .get("OPENAI_API_KEY")
                .map(|k| !k.is_null())
                .unwrap_or(false);
            return has_tok || has_key;
        }
        return false;
    }
    if p == "gemini" {
        return agy_marker().exists();
    }
    false
}

pub(super) fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

