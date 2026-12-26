//! In-app updater (same design as the WhatsAppRS one). It asks GitHub for a small `.info` file that sits next to each published build
//! (`source=<commit>` and `sha256=<hash>`), compares the commit with the one this program was built
//! from, and, only after the user agrees, downloads the new build, checks its SHA-256 and swaps it in.
//! It uses the system `curl` (present on Windows 10/11, macOS and most Linux) so no TLS stack is added.
//! Integrity note: the hash protects against a damaged download; trust in the build itself rests on
//! the GitHub repository, because the builds are not code-signed.

use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::{Command, Stdio};

pub const RAW_BASE: &str = "https://raw.githubusercontent.com/Ada9digit/animeup/main/dist/";

#[cfg(windows)]
pub const ASSET: &str = "animeup.exe";
#[cfg(target_os = "linux")]
pub const ASSET: &str = "animeup-linux-x86_64";
#[cfg(target_os = "macos")]
pub const ASSET: &str = "animeup-macos-arm64";

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    /// A different build is published.
    Newer { source: String, sha256: String },
    /// This is the published build.
    Current,
    /// This program was not built by CI (no commit recorded), so it cannot be compared.
    DevBuild,
}

/// This build's commit, when CI built it.
pub fn my_source() -> Option<&'static str> {
    option_env!("GITHUB_SHA").filter(|s| s.len() >= 7)
}

/// Parse `key=value` lines of an `.info` file.
pub fn parse_info(text: &str) -> Option<(String, String)> {
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(k).and_then(|r| r.strip_prefix('=')))
            .map(|v| v.trim().to_string())
    };
    let (src, hash) = (get("source")?, get("sha256")?);
    let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
    ((hex(&src, 40) || hex(&src, 64)) && hex(&hash, 64)).then(|| (src.to_lowercase(), hash.to_lowercase()))
}

pub fn decide(mine: Option<&str>, published_source: &str, sha256: &str) -> Check {
    match mine {
        None => Check::DevBuild,
        Some(m) if m.eq_ignore_ascii_case(published_source) => Check::Current,
        Some(_) => Check::Newer { source: published_source.to_string(), sha256: sha256.to_string() },
    }
}

fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c
}

pub fn check() -> Result<Check, String> {
    let url = format!("{RAW_BASE}{ASSET}.info");
    let out = curl()
        .args(["-fsSL", "--max-time", "25", &url])
        .output()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    if !out.status.success() {
        return Err("Could not reach GitHub. Check your internet connection and try again.".into());
    }
    let (src, hash) = parse_info(&String::from_utf8_lossy(&out.stdout))
        .ok_or("The published update information is not in the expected format.")?;
    Ok(decide(my_source(), &src, &hash))
}

fn sha256_file(p: &Path) -> Result<String, String> {
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

/// Download the published build, verify it and replace the running program file. The caller then
/// calls `relaunch()` and exits.
pub fn install(expected_sha256: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let tmp = std::env::temp_dir().join(format!("animeup-update-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let dl = tmp.join(ASSET);
    let st = curl()
        .args(["-fsSL", "--max-time", "600", "-o"])
        .arg(&dl)
        .arg(format!("{RAW_BASE}{ASSET}"))
        .status()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    if !st.success() {
        return Err("The download failed.".into());
    }
    if sha256_file(&dl)? != expected_sha256.to_lowercase() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("The downloaded file does not match its published checksum, so it was not installed.".into());
    }
    let r = replace(&exe, &dl, &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "app".into())
}

#[cfg(windows)]
fn replace(exe: &Path, new: &Path, _tmp: &Path) -> Result<(), String> {
    // A running .exe can be renamed but not overwritten: move it aside, put the new one in its place.
    let old = exe.with_file_name(format!("{}.old", file_name(exe)));
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("Could not replace the program file ({e}). Is it in a protected folder?"))?;
    if let Err(e) = std::fs::copy(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(format!("Could not write the new program file: {e}"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn replace(exe: &Path, new: &Path, _tmp: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let staged = exe.with_file_name(format!(".{}.new", file_name(exe)));
    std::fs::copy(new, &staged).map_err(|e| format!("Could not write next to the program ({e}). Is the folder writable?"))?;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(&staged, exe).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn replace(exe: &Path, new: &Path, _tmp: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let staged = exe.with_file_name(format!(".{}.new", file_name(exe)));
    std::fs::copy(new, &staged).map_err(|e| format!("Could not write next to the program ({e}). Is the folder writable?"))?;
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    std::fs::rename(&staged, exe).map_err(|e| e.to_string())
}

/// Start the (new) program with the same arguments. The caller exits afterwards.
pub fn relaunch() {
    let Ok(exe) = std::env::current_exe() else { return };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let _ = Command::new(exe).args(args).spawn();
}

/// Remove the previous program file left behind by an update (Windows).
pub fn cleanup_old() {
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_file_name(format!("{}.old", file_name(&exe))));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = "0123456789abcdef0123456789abcdef01234567";
    const H: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    #[test]
    fn info_parsing() {
        let t = format!("source={S}\nsha256={H}\n");
        assert_eq!(parse_info(&t), Some((S.into(), H.into())));
        assert_eq!(parse_info("source=abc\nsha256=def"), None);
        assert_eq!(parse_info(""), None);
        assert_eq!(parse_info(&format!("source={S}")), None);
        let long = format!("{S}{}", "89abcdef0123456789abcdef"); // 64 hex: SHA-256 repository
        assert_eq!(parse_info(&format!("source={long}\nsha256={H}")), Some((long, H.into())));
    }

    #[test]
    fn decisions() {
        assert_eq!(decide(None, S, H), Check::DevBuild);
        assert_eq!(decide(Some(S), S, H), Check::Current);
        assert_eq!(decide(Some(&S.to_uppercase()), S, H), Check::Current);
        assert!(matches!(decide(Some("f".repeat(40).as_str()), S, H), Check::Newer { .. }));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn replace_swaps_file_and_keeps_it_runnable() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("war_replace_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (exe, new) = (d.join("app"), d.join("new"));
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();
        replace(&exe, &new, &d).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o111, 0o111);
        assert!(!d.join(".app.new").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn hashing() {
        let p = std::env::temp_dir().join("war_hash_test.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(p);
    }
}
