//! Local web UI (std only): 127.0.0.1 + random token. Files never leave this computer.
use animeup::*;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

const PAGE: &str = include_str!("ui.html");
static PROG: OnceLock<Arc<Progress>> = OnceLock::new();
static LAST_DST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn prog() -> &'static Arc<Progress> {
    PROG.get_or_init(Progress::new)
}
fn rnd() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
fn query(q: &str) -> HashMap<String, String> {
    q.split('&').filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.to_string(), pct_decode(v)))).collect()
}
fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
fn reply(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) {
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Error",
    };
    let h = format!("HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n", body.len());
    let _ = s.write_all(h.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}
fn json(s: &mut TcpStream, code: u16, body: String) {
    reply(s, code, "application/json; charset=utf-8", body.as_bytes())
}

const VIDEO_EXT: [&str; 10] = ["mp4", "mkv", "mov", "avi", "webm", "m4v", "ts", "flv", "wmv", "mpg"];

fn list_dir(path: &str, any_exe: bool) -> String {
    let mut dirs: Vec<String> = vec![];
    let mut files: Vec<String> = vec![];
    let (cur, parent): (String, String);
    if path.is_empty() {
        if cfg!(windows) {
            for c in b'A'..=b'Z' {
                let d = format!("{}:\\", c as char);
                if Path::new(&d).exists() {
                    dirs.push(d);
                }
            }
            return format!("{{\"path\":\"\",\"parent\":null,\"dirs\":[{}],\"files\":[]}}", dirs.iter().map(|d| js(d)).collect::<Vec<_>>().join(","));
        }
        return list_dir("/", any_exe);
    }
    let p = PathBuf::from(path);
    cur = p.to_string_lossy().to_string();
    parent = p.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    match std::fs::read_dir(&p) {
        Ok(rd) => {
            for e in rd.flatten().take(5000) {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let ft = match e.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                if ft.is_dir() {
                    dirs.push(name);
                } else if Path::new(&name).extension().map(|x| { let x = x.to_string_lossy().to_lowercase(); if any_exe { x == "exe" } else { VIDEO_EXT.contains(&x.as_str()) } }).unwrap_or(false) {
                    files.push(name);
                }
            }
        }
        Err(e) => return format!("{{\"error\":{}}}", js(&e.to_string())),
    }
    dirs.sort_by_key(|s| s.to_lowercase());
    files.sort_by_key(|s| s.to_lowercase());
    let arr = |v: &Vec<String>| v.iter().map(|x| js(x)).collect::<Vec<_>>().join(",");
    // a drive root such as "C:\" has parent "" in std; the page treats null as "go to drive list"
    format!("{{\"path\":{},\"parent\":{},\"dirs\":[{}],\"files\":[{}]}}", js(&cur), if parent.is_empty() && !cfg!(windows) { "null".into() } else { js(&parent) }, arr(&dirs), arr(&files))
}

fn status_json() -> String {
    let p = prog();
    let st = p.state.load(Ordering::SeqCst);
    let name = ["idle", "run", "done", "error"][st.min(3) as usize];
    let el = p.started.lock().unwrap().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
    let (d, t) = (p.done.load(Ordering::SeqCst), p.total.load(Ordering::SeqCst));
    let fps = if el > 0.5 { d as f64 / el } else { 0.0 };
    let eta = if fps > 0.0 && t > d { (t - d) as f64 / fps } else { 0.0 };
    let log: Vec<String> = p.log.lock().unwrap().iter().rev().take(6).rev().map(|s| js(s)).collect();
    format!(
        "{{\"state\":\"{name}\",\"stage\":{},\"done\":{d},\"total\":{t},\"elapsed\":{el:.0},\"fps\":{fps:.2},\"eta\":{eta:.0},\"error\":{},\"dst\":{},\"log\":[{}]}}",
        js(&p.stage.lock().unwrap()),
        js(&p.error.lock().unwrap()),
        js(&LAST_DST.lock().unwrap()),
        log.join(",")
    )
}

fn handle(mut s: TcpStream, port: u16, token: String) {
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(60)));
    let mut rd = BufReader::new(match s.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    let mut line = String::new();
    if rd.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut hdr: HashMap<String, String> = HashMap::new();
    loop {
        let mut l = String::new();
        if rd.read_line(&mut l).unwrap_or(0) == 0 {
            return;
        }
        let l = l.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            hdr.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    if target.starts_with("/favicon") {
        return reply(&mut s, 404, "text/plain", b"");
    }
    let host_ok = hdr.get("host").is_some_and(|h| h == &format!("127.0.0.1:{port}") || h == &format!("localhost:{port}"));
    let (path, qs) = target.split_once('?').unwrap_or((target.as_str(), ""));
    let q = query(qs);
    let tok_ok = q.get("t").is_some_and(|t| *t == token) || hdr.get("x-token").is_some_and(|t| *t == token);
    if !host_ok || !tok_ok {
        return reply(&mut s, 403, "text/plain", b"forbidden");
    }
    let len: usize = hdr.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0).min(1 << 20);
    let mut body = vec![0u8; len];
    if len > 0 && rd.read_exact(&mut body).is_err() {
        return;
    }
    let g = |k: &str| q.get(k).cloned().unwrap_or_default();
    match (method.as_str(), path) {
        ("GET", "/") => reply(&mut s, 200, "text/html; charset=utf-8", PAGE.replace("__TOKEN__", &token).as_bytes()),
        ("GET", "/api/info") => {
            let ff = find_ffmpeg();
            let enc: Vec<String> = ff.as_ref().map(|f| encoders(f)).unwrap_or_default().into_iter().map(|e| js(e)).collect();
            let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
            let tried: Vec<String> = if ff.is_none() { ffmpeg_candidates().iter().map(|p| js(&p.to_string_lossy())).collect() } else { vec![] };
            let ffp = ff.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            json(&mut s, 200, format!("{{\"ffmpeg_path\":{},\"tried\":[{}],\"ffmpeg\":{},\"ncnn\":{},\"encoders\":[{}],\"home\":{},\"windows\":{}}}", js(&ffp), tried.join(","), ff.is_some(), find_ncnn().is_some(), enc.join(","), js(&home), cfg!(windows)));
        }
        ("GET", "/api/ls") => json(&mut s, 200, list_dir(&g("path"), g("kind") == "exe")),
        ("GET", "/api/probe") => match find_ffmpeg() {
            None => json(&mut s, 400, "{\"error\":\"ffmpeg not found\"}".into()),
            Some(ff) => match probe(&ff, Path::new(&g("path"))) {
                Ok(p) => json(&mut s, 200, format!("{{\"w\":{},\"h\":{},\"fps\":{:.3},\"duration\":{:.1},\"chunk2\":{}}}", p.w, p.h, p.fps_f, p.duration, default_chunk(p.w, p.h, 2))),
                Err(e) => json(&mut s, 400, format!("{{\"error\":{}}}", js(&e))),
            },
        },
        ("POST", "/api/setffmpeg") => {
            let mut p = PathBuf::from(g("path").trim().trim_matches('"'));
            if p.is_dir() {
                p = p.join(if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" });
            }
            if !ffmpeg_works(&p) {
                return json(&mut s, 400, format!("{{\"error\":{}}}", js(&format!("That file does not run as ffmpeg: {}", p.display()))));
            }
            match cfg_set("ffmpeg", &p.to_string_lossy()) {
                Ok(()) => json(&mut s, 200, "{\"ok\":true}".into()),
                Err(e) => json(&mut s, 400, format!("{{\"error\":{}}}", js(&format!("cannot save animeup.cfg: {e}")))),
            }
        }
        ("POST", "/api/autosearch") => {
            animeup::start_scan();
            json(&mut s, 200, "{\"ok\":true}".into())
        }
        ("GET", "/api/autosearch") => {
            let c = animeup::scan_state();
            let f = c.found.as_deref().map(js).unwrap_or_else(|| "null".into());
            json(&mut s, 200, format!("{{\"running\":{},\"done\":{},\"scanned\":{},\"current\":{},\"found\":{}}}", c.running, c.done, c.scanned, js(&c.current), f))
        }
        ("GET", "/api/status") => json(&mut s, 200, status_json()),
        ("POST", "/api/start") => {
            let p = prog();
            if p.state.load(Ordering::SeqCst) == ST_RUN {
                return json(&mut s, 409, "{\"error\":\"already running\"}".into());
            }
            let o = Opts {
                src: PathBuf::from(g("src")),
                dst: PathBuf::from(g("dst")),
                scale: g("scale").parse().unwrap_or(2),
                model: Model::parse(&g("model")),
                jobs: if g("jobs").is_empty() { "2:2:2".into() } else { g("jobs") },
                gpu: if g("gpu").is_empty() { "auto".into() } else { g("gpu") },
                tile: g("tile").parse().unwrap_or(0),
                enc: Enc::parse(&g("enc")),
                chunk: g("chunk").parse().ok().filter(|c: &usize| *c > 0),
            };
            if o.dst.as_os_str().is_empty() {
                return json(&mut s, 400, "{\"error\":\"choose an output file\"}".into());
            }
            *LAST_DST.lock().unwrap() = o.dst.to_string_lossy().to_string();
            p.log.lock().unwrap().clear();
            p.state.store(ST_RUN, Ordering::SeqCst); // set before the thread starts so a second click is rejected
            let pp = p.clone();
            std::thread::spawn(move || animeup::run(&o, &pp));
            json(&mut s, 200, "{\"ok\":true}".into());
        }
        ("POST", "/api/cancel") => {
            prog().cancel.store(true, Ordering::SeqCst);
            json(&mut s, 200, "{\"ok\":true}".into());
        }
        ("POST", "/api/reveal") => {
            let d = LAST_DST.lock().unwrap().clone();
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{d}")).spawn();
            }
            #[cfg(target_os = "macos")]
            {
                let _ = std::process::Command::new("open").arg("-R").arg(&d).spawn();
            }
            #[cfg(all(not(windows), not(target_os = "macos")))]
            {
                let _ = std::process::Command::new("xdg-open").arg(Path::new(&d).parent().unwrap_or(Path::new("."))).spawn();
            }
            json(&mut s, 200, "{\"ok\":true}".into());
        }
        ("POST", "/api/quit") => {
            prog().cancel.store(true, Ordering::SeqCst);
            json(&mut s, 200, "{\"ok\":true}".into());
            std::thread::sleep(std::time::Duration::from_millis(800)); // let the pipeline kill its children
            std::process::exit(0);
        }
        _ => reply(&mut s, 404, "text/plain", b"not found"),
    }
}

pub fn run() {
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(e) => {
            eprintln!("cannot start local server: {e}");
            return;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = format!("{:016x}{:016x}", rnd(), rnd());
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    println!("AnimeUp is running. Your browser should open; if not, open this address:\n  {url}\n\nKeep this window open while upscaling. Close it (or press Quit in the page) to stop.");
    if std::env::var_os("ANIMEUP_NO_BROWSER").is_none() {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open").arg(&url).spawn();
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
        }
    }
    for conn in listener.incoming().flatten() {
        let t = token.clone();
        std::thread::spawn(move || handle(conn, port, t));
    }
}
