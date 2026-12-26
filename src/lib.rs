//! animeup: front end for Real-ESRGAN (ncnn-vulkan) + FFmpeg. Pure Rust (std, png, sha2).
//! Pipeline: ffmpeg decode (CFR rawvideo pipe) -> PNG chunk -> ncnn (GPU) -> parallel PNG decode -> ffmpeg encode -> mux audio.
pub mod updater;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const ST_IDLE: u8 = 0;
pub const ST_RUN: u8 = 1;
pub const ST_DONE: u8 = 2;
pub const ST_ERR: u8 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Model {
    AnimeVideoV3,
    X4PlusAnime,
}
impl Model {
    pub fn parse(s: &str) -> Model {
        if s == "x4plus-anime" {
            Model::X4PlusAnime
        } else {
            Model::AnimeVideoV3
        }
    }
    /// ncnn model file base name. The exe loads `<name>.param` verbatim unless name == "realesr-animevideov3".
    pub fn file_name(&self, scale: u32) -> String {
        match self {
            Model::AnimeVideoV3 => format!("realesr-animevideov3-x{scale}"),
            Model::X4PlusAnime => "realesrgan-x4plus-anime".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Enc {
    X264,
    Nvenc,
    Qsv,
    Amf,
    VideoToolbox,
}
impl Enc {
    pub fn parse(s: &str) -> Enc {
        match s {
            "nvenc" => Enc::Nvenc,
            "qsv" => Enc::Qsv,
            "amf" => Enc::Amf,
            "videotoolbox" | "vt" => Enc::VideoToolbox,
            _ => Enc::X264,
        }
    }
    fn args(&self, threads: usize) -> Vec<String> {
        let v: Vec<&str> = match self {
            Enc::X264 => vec!["-c:v", "libx264", "-preset", "fast", "-tune", "animation", "-crf", "17"],
            Enc::Nvenc => vec!["-c:v", "h264_nvenc", "-rc", "vbr", "-cq", "19", "-b:v", "0"],
            Enc::Qsv => vec!["-c:v", "h264_qsv", "-global_quality", "19"],
            Enc::VideoToolbox => vec!["-c:v", "h264_videotoolbox", "-q:v", "70"],
            Enc::Amf => vec!["-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", "19", "-qp_p", "19"],
        };
        let mut o: Vec<String> = v.into_iter().map(String::from).collect();
        if *self == Enc::X264 {
            o.extend(["-threads".to_string(), threads.to_string()]);
        }
        o
    }
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub src: PathBuf,
    pub dst: PathBuf,
    pub scale: u32,
    pub model: Model,
    pub jobs: String,
    pub gpu: String,
    pub tile: u32,
    pub enc: Enc,
    pub chunk: Option<usize>,
}

pub struct Progress {
    pub state: AtomicU8,
    pub cancel: AtomicBool,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub stage: Mutex<String>,
    pub error: Mutex<String>,
    pub started: Mutex<Option<Instant>>,
    pub log: Mutex<Vec<String>>,
}
impl Progress {
    pub fn new() -> Arc<Progress> {
        Arc::new(Progress {
            state: AtomicU8::new(ST_IDLE),
            cancel: AtomicBool::new(false),
            done: AtomicUsize::new(0),
            total: AtomicUsize::new(0),
            stage: Mutex::new(String::new()),
            error: Mutex::new(String::new()),
            started: Mutex::new(None),
            log: Mutex::new(vec![]),
        })
    }
    pub fn say(&self, s: impl Into<String>) {
        let s = s.into();
        *self.stage.lock().unwrap() = s.clone();
        let mut l = self.log.lock().unwrap();
        if l.last() != Some(&s) {
            l.push(s);
            if l.len() > 200 {
                l.remove(0);
            }
        }
    }
}

// ---------- locating tools ----------
fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}
fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}
fn cfg_path() -> PathBuf {
    exe_dir().join("animeup.cfg")
}
pub fn cfg_get(key: &str) -> Option<String> {
    let t = fs::read_to_string(cfg_path()).ok()?;
    t.lines().find_map(|l| l.strip_prefix(&format!("{key}=")).map(|v| v.trim().to_string())).filter(|v| !v.is_empty())
}
pub fn cfg_set(key: &str, val: &str) -> std::io::Result<()> {
    let old = fs::read_to_string(cfg_path()).unwrap_or_default();
    let mut lines: Vec<String> = old.lines().filter(|l| !l.starts_with(&format!("{key}="))).map(String::from).collect();
    lines.push(format!("{key}={val}"));
    fs::write(cfg_path(), lines.join("\n") + "\n")
}

/// True when `p` can be started and answers `-version` (works for PATH names, shims and app-execution aliases too).
pub fn ffmpeg_works(p: &Path) -> bool {
    command(p).arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        match rest[i + 1..].find('%') {
            Some(j) => {
                let var = &rest[i + 1..i + 1 + j];
                out.push_str(&std::env::var(var).unwrap_or_else(|_| format!("%{var}%")));
                rest = &rest[i + j + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// PATH as stored in the registry (a program started before ffmpeg was installed still has the old PATH).
fn registry_path_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if !cfg!(windows) {
        return v;
    }
    for key in [r"HKCU\Environment", r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment"] {
        if let Ok(o) = Command::new("reg").args(["query", key, "/v", "Path"]).output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(i) = line.find("REG_EXPAND_SZ").map(|i| i + 13).or_else(|| line.find("REG_SZ").map(|i| i + 6)) {
                    for d in expand_env(line[i..].trim()).split(';').filter(|d| !d.is_empty()) {
                        v.push(PathBuf::from(d));
                    }
                }
            }
        }
    }
    v
}

fn find_named(dir: &Path, name: &str, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth > 0 {
            find_named(&p, name, depth - 1, out);
        } else if p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)) {
            out.push(p);
        }
    }
}

/// Every place we look for ffmpeg, in priority order.
pub fn ffmpeg_candidates() -> Vec<PathBuf> {
    let mut c: Vec<PathBuf> = vec![];
    let exe = exe_name("ffmpeg");
    let as_exe = |p: PathBuf| if p.is_dir() { p.join(&exe) } else { p };
    if let Some(p) = std::env::var_os("ANIMEUP_FFMPEG") {
        c.push(as_exe(PathBuf::from(p)));
    }
    if let Some(p) = cfg_get("ffmpeg") {
        c.push(as_exe(PathBuf::from(p)));
    }
    let d = exe_dir();
    for base in [d.clone(), d.join("ffmpeg"), d.join("ffmpeg").join("bin"), d.join("bin")] {
        c.push(base.join(&exe));
    }
    c.push(PathBuf::from("ffmpeg")); // lets the OS resolve PATH, shims and app-execution aliases
    if let Some(path) = std::env::var_os("PATH") {
        c.extend(std::env::split_paths(&path).map(|p| p.join(&exe)));
    }
    c.extend(registry_path_dirs().into_iter().map(|p| p.join(&exe)));
    if cfg!(windows) {
        let env = |k: &str| std::env::var(k).ok().map(PathBuf::from);
        if let Some(l) = env("LOCALAPPDATA") {
            c.push(l.join("Microsoft").join("WinGet").join("Links").join(&exe));
            let mut found = vec![];
            find_named(&l.join("Microsoft").join("WinGet").join("Packages"), &exe, 4, &mut found);
            c.extend(found);
        }
        if let Some(l) = env("ProgramData") {
            c.push(l.join("chocolatey").join("bin").join(&exe));
        }
        if let Some(u) = env("USERPROFILE") {
            c.push(u.join("scoop").join("shims").join(&exe));
            c.push(u.join("scoop").join("apps").join("ffmpeg").join("current").join("bin").join(&exe));
        }
        for r in [r"C:\ffmpeg\bin", r"C:\Program Files\ffmpeg\bin", r"C:\Program Files (x86)\ffmpeg\bin", r"C:\Tools\ffmpeg\bin"] {
            c.push(Path::new(r).join(&exe));
        }
    }
    if !cfg!(windows) {
        // GUI apps on macOS do not inherit the shell PATH, so look in the usual package-manager folders.
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin", "/snap/bin", "/home/linuxbrew/.linuxbrew/bin"] {
            c.push(Path::new(dir).join(&exe));
        }
    }
    // the Python version of this tool kept ffmpeg inside imageio_ffmpeg
    for root in [Some(d.clone()), d.parent().map(|p| p.to_path_buf())].into_iter().flatten() {
        let bins = root.join(".venv").join("Lib").join("site-packages").join("imageio_ffmpeg").join("binaries");
        if let Ok(rd) = fs::read_dir(&bins) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.starts_with("ffmpeg") && (n.ends_with(".exe") || !cfg!(windows)) {
                    c.push(e.path());
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    c.retain(|p| seen.insert(p.clone()));
    c
}


// ---- automatic disk search for ffmpeg (background, time-boxed) ----
#[derive(Default, Clone)]
pub struct Scan {
    pub running: bool,
    pub done: bool,
    pub scanned: u64,
    pub current: String,
    pub found: Option<String>,
}
static SCAN: std::sync::Mutex<Option<Scan>> = std::sync::Mutex::new(None);
pub fn scan_state() -> Scan {
    SCAN.lock().unwrap().clone().unwrap_or_default()
}
fn scan_roots() -> Vec<PathBuf> {
    let mut r: Vec<PathBuf> = vec![];
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        for k in ["USERPROFILE", "ProgramData", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(p) = env(k) {
                r.push(p);
            }
        }
        for l in b'C'..=b'Z' {
            let d = PathBuf::from(format!("{}:\\", l as char));
            if d.is_dir() {
                r.push(d);
            }
        }
    } else {
        for k in ["HOME"] {
            if let Some(p) = env(k) {
                r.push(p);
            }
        }
        for d in ["/opt", "/usr/local", "/usr", "/mnt", "/home"] {
            r.push(PathBuf::from(d));
        }
    }
    let mut seen = std::collections::HashSet::new();
    r.retain(|p| seen.insert(p.clone()));
    r
}
fn skip_dir(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    matches!(n.as_str(), "windows" | "$recycle.bin" | "system volume information" | "node_modules" | ".git" | "temp" | "proc" | "sys" | "dev" | "target" | "__pycache__" | "winsxs")
}
/// Starts a background search over the user's drives. Safe to call repeatedly.
pub fn start_scan() {
    {
        let mut g = SCAN.lock().unwrap();
        if g.as_ref().is_some_and(|s| s.running) {
            return;
        }
        *g = Some(Scan { running: true, ..Default::default() });
    }
    thread::spawn(|| {
        let exe = exe_name("ffmpeg");
        let deadline = Instant::now() + Duration::from_secs(90);
        let upd = |f: &dyn Fn(&mut Scan)| {
            if let Some(s) = SCAN.lock().unwrap().as_mut() {
                f(s)
            }
        };
        let mut hit: Option<PathBuf> = None;
        'outer: for root in scan_roots() {
            let mut q: std::collections::VecDeque<(PathBuf, u8)> = std::collections::VecDeque::new();
            q.push_back((root, 0));
            while let Some((dir, depth)) = q.pop_front() {
                if Instant::now() > deadline {
                    break 'outer;
                }
                let Ok(rd) = fs::read_dir(&dir) else { continue };
                upd(&|s| {
                    s.scanned += 1;
                    if s.scanned % 25 == 0 {
                        s.current = dir.to_string_lossy().into_owned();
                    }
                });
                for e in rd.flatten() {
                    let Ok(ft) = e.file_type() else { continue };
                    let name = e.file_name().to_string_lossy().into_owned();
                    if ft.is_dir() {
                        if depth < 7 && !skip_dir(&name) {
                            q.push_back((e.path(), depth + 1));
                        }
                    } else if name.eq_ignore_ascii_case(&exe) && ffmpeg_works(&e.path()) {
                        hit = Some(e.path());
                        break 'outer;
                    }
                }
            }
        }
        if let Some(p) = &hit {
            let _ = cfg_set("ffmpeg", &p.to_string_lossy());
        }
        upd(&|s| {
            s.running = false;
            s.done = true;
            s.found = hit.as_ref().map(|p| p.to_string_lossy().into_owned());
        });
    });
}

/// True when this ffmpeg build can encode H.264 with libx264 (some builds, e.g. LGPL ones, lack it).
pub fn has_x264(p: &Path) -> bool {
    command(p).args(["-hide_banner", "-encoders"]).output().map(|o| String::from_utf8_lossy(&o.stdout).contains("libx264")).unwrap_or(false)
}
/// First working ffmpeg that has libx264; if none has it, the first working one (hardware encoders may still work).
pub fn find_ffmpeg() -> Option<PathBuf> {
    let works: Vec<PathBuf> = ffmpeg_candidates().into_iter().filter(|p| ffmpeg_works(p)).collect();
    works.iter().find(|p| has_x264(p)).or(works.first()).cloned()
}
pub fn find_ncnn() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ANIMEUP_NCNN") {
        return Some(PathBuf::from(p));
    }
    // Either <exe dir>/ncnn/ (our layout) or right next to animeup.exe (the upstream zip unpacked as is).
    let n = exe_name("realesrgan-ncnn-vulkan");
    let mut cands = vec![exe_dir().join("ncnn").join(&n), exe_dir().join(&n)];
    if !cfg!(windows) {
        // installed system-wide (package, Homebrew) or found through PATH
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/opt/local/bin"] {
            cands.push(Path::new(dir).join(&n));
        }
        if let Some(path) = std::env::var_os("PATH") {
            cands.extend(std::env::split_paths(&path).map(|d| d.join(&n)));
        }
    }
    cands.into_iter().find(|c| c.is_file())
}

fn command(p: &Path) -> Command {
    // After FreeConsole() the GUI has no valid std handles; children that inherit them fail with
    // "The handle is invalid" (os error 6). stdin defaults to null; spawn sites below set stdout/stderr explicitly.
    let mut c = Command::new(p);
    c.stdin(Stdio::null()); // stdout/stderr stay unset so .output() can still capture them
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = c;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        return c;
    }
    #[allow(unreachable_code)]
    c
}

/// Hardware H.264 encoders present in this ffmpeg build (presence in the build does not prove the GPU supports it).
pub fn encoders(ffmpeg: &Path) -> Vec<&'static str> {
    let out = command(ffmpeg).args(["-hide_banner", "-encoders"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    ["h264_nvenc", "h264_qsv", "h264_amf", "h264_videotoolbox"].into_iter().filter(|e| out.contains(e)).collect()
}

// ---------- probe ----------
#[derive(Debug, Clone)]
pub struct Probe {
    pub w: usize,
    pub h: usize,
    pub fps: String, // rational/float text usable by ffmpeg
    pub fps_f: f64,
    pub duration: f64,
}

fn rate_text(x: f64) -> String {
    for (v, t) in [(23.976, "24000/1001"), (29.97, "30000/1001"), (59.94, "60000/1001"), (119.88, "120000/1001")] {
        if (x - v).abs() < 0.01 {
            return t.into();
        }
    }
    if (x - x.round()).abs() < 0.005 {
        format!("{}", x.round() as i64)
    } else {
        format!("{x:.5}")
    }
}

pub fn parse_probe(stderr: &str) -> Option<Probe> {
    let mut duration = 0.0;
    if let Some(i) = stderr.find("Duration: ") {
        let t: String = stderr[i + 10..].chars().take_while(|c| c.is_ascii_digit() || *c == ':' || *c == '.').collect();
        let p: Vec<f64> = t.split(':').filter_map(|x| x.parse().ok()).collect();
        if p.len() == 3 {
            duration = p[0] * 3600.0 + p[1] * 60.0 + p[2];
        }
    }
    let line = stderr.lines().find(|l| l.contains("Video:") && l.contains("Stream #"))?;
    let (mut w, mut h) = (0usize, 0usize);
    for tok in line.split(',') {
        let first = tok.split_whitespace().next().unwrap_or("");
        if let Some((a, b)) = first.split_once('x') {
            if let (Ok(a), Ok(b)) = (a.parse::<usize>(), b.parse::<usize>()) {
                if (16..=16384).contains(&a) && (16..=16384).contains(&b) {
                    w = a;
                    h = b;
                    break;
                }
            }
        }
    }
    if w == 0 {
        return None;
    }
    let num_before = |key: &str| -> Option<f64> {
        line.split(',').find(|t| t.trim_end().ends_with(key)).and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok())
    };
    // tbr ~ nominal (max) frame rate; using it with the fps filter keeps VFR timing instead of drifting.
    let r = num_before(" tbr").or_else(|| num_before(" fps"))?;
    if r <= 0.0 {
        return None;
    }
    Some(Probe { w, h, fps: rate_text(r), fps_f: r, duration })
}

pub fn probe(ffmpeg: &Path, src: &Path) -> Result<Probe, String> {
    let out = command(ffmpeg).args(["-hide_banner", "-i"]).arg(src).output().map_err(|e| format!("cannot run ffmpeg: {e}"))?;
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    parse_probe(&err).ok_or_else(|| format!("cannot read video info:\n{}", err.chars().rev().take(600).collect::<String>().chars().rev().collect::<String>()))
}

// ---------- image helpers ----------
fn write_png(path: &Path, w: usize, h: usize, rgb: &[u8]) -> Result<(), String> {
    let f = File::create(path).map_err(|e| format!("write {}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(BufWriter::new(f), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgb).map_err(|e| e.to_string())
}

fn read_png(path: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut rd = dec.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0u8; rd.output_buffer_size().ok_or("image too large")?];
    let info = rd.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
    let (w, h) = (info.width as usize, info.height as usize);
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0]]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG from GPU stage".into()),
    };
    Ok((w, h, rgb))
}

/// Area-average resize of RGB8 (used only when the model output size differs from the requested scale).
pub fn resize_rgb(src: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
    let mut out = vec![0u8; nw * nh * 3];
    for y in 0..nh {
        let y0 = y * h / nh;
        let y1 = (((y + 1) * h).div_ceil(nh)).clamp(y0 + 1, h);
        for x in 0..nw {
            let x0 = x * w / nw;
            let x1 = (((x + 1) * w).div_ceil(nw)).clamp(x0 + 1, w);
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for c in 0..3 {
                let mut s = 0u32;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        s += src[(yy * w + xx) * 3 + c] as u32;
                    }
                }
                out[(y * nw + x) * 3 + c] = ((s + n / 2) / n) as u8;
            }
        }
    }
    out
}

// ---------- pipeline ----------
struct Chunk {
    dir: PathBuf,
    n: usize,
}

type Kid = Arc<Mutex<Option<Child>>>;

fn kill(k: &Kid) {
    if let Some(c) = k.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}

fn tail(p: &Path, n: usize) -> String {
    let b = fs::read(p).unwrap_or_default();
    String::from_utf8_lossy(&b[b.len().saturating_sub(n)..]).to_string()
}

fn count_files(dir: &Path) -> usize {
    fs::read_dir(dir).map(|r| r.count()).unwrap_or(0)
}

pub fn default_chunk(w: usize, h: usize, scale: u32) -> usize {
    let (ow, oh) = (w * scale as usize, h * scale as usize);
    let per = (w * h + ow * oh) * 3 / 2; // rough PNG bytes in+out per frame
    (1_200_000_000 / per.max(1)).clamp(24, 480)
}

fn valid_jobs(j: &str) -> bool {
    let p: Vec<&str> = j.split(':').collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.len() <= 2 && x.chars().all(|c| c.is_ascii_digit()))
}

pub fn run(o: &Opts, p: &Arc<Progress>) {
    p.cancel.store(false, Ordering::SeqCst);
    p.done.store(0, Ordering::SeqCst);
    p.total.store(0, Ordering::SeqCst);
    p.error.lock().unwrap().clear();
    *p.started.lock().unwrap() = Some(Instant::now());
    p.state.store(ST_RUN, Ordering::SeqCst);
    let res = run_inner(o, p);
    match res {
        Ok(()) => p.state.store(ST_DONE, Ordering::SeqCst),
        Err(e) => {
            *p.error.lock().unwrap() = e;
            p.state.store(ST_ERR, Ordering::SeqCst);
        }
    }
}

fn run_inner(o: &Opts, p: &Arc<Progress>) -> Result<(), String> {
    let ffmpeg = find_ffmpeg().ok_or("ffmpeg not found. Run get_ffmpeg.cmd, or put ffmpeg.exe next to animeup.exe.")?;
    if o.enc == Enc::X264 && !has_x264(&ffmpeg) {
        return Err(format!("This ffmpeg has no libx264 encoder: {}\nWindows: run get_ffmpeg.cmd. macOS: brew install ffmpeg. Linux: install the ffmpeg package (a full build). Or pick a hardware encoder.", ffmpeg.display()));
    }
    let ncnn = find_ncnn().ok_or("realesrgan-ncnn-vulkan not found (in the ncnn folder or next to animeup). Windows: run setup.cmd. Linux/macOS: run ./setup.sh.")?;
    let models = ncnn.parent().unwrap().join("models");
    let name = o.model.file_name(o.scale);
    for ext in [".param", ".bin"] {
        if !models.join(format!("{name}{ext}")).is_file() {
            return Err(format!("Model file {name}{ext} is missing in {}", models.display()));
        }
    }
    if !valid_jobs(&o.jobs) {
        return Err("Threads must look like load:proc:save, e.g. 2:2:2".into());
    }
    if !(2..=4).contains(&o.scale) {
        return Err("Scale must be 2, 3 or 4".into());
    }
    if !o.src.is_file() {
        return Err("Input video not found.".into());
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(&o.src), fs::canonicalize(&o.dst)) {
        if a == b {
            return Err("Output must differ from input.".into());
        }
    }
    p.say("Reading video info...");
    let pr = probe(&ffmpeg, &o.src)?;
    let (ow, oh) = (pr.w * o.scale as usize, pr.h * o.scale as usize);
    let est_total = (pr.duration * pr.fps_f).round() as usize;
    p.total.store(est_total, Ordering::SeqCst);
    let chunk_n = o.chunk.unwrap_or_else(|| default_chunk(pr.w, pr.h, o.scale)).max(1);
    let cores = thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let work = std::env::temp_dir().join(format!("animeup_{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    fs::create_dir_all(&work).map_err(|e| format!("cannot create work folder: {e}"))?;
    let vonly = work.join("video_only.mp4");
    let result = pipeline(o, p, &ffmpeg, &ncnn, &models, &name, &pr, ow, oh, chunk_n, cores, &work, &vonly);
    if result.is_err() {
        let keep = exe_dir().join("log_error");
        let _ = fs::remove_dir_all(&keep);
        if fs::create_dir_all(&keep).is_ok() {
            for n in ["ncnn.log", "ffmpeg_dec.log", "ffmpeg_enc.log"] {
                let _ = fs::copy(work.join(n), keep.join(n));
            }
        }
    }
    let _ = fs::remove_dir_all(&work);
    result
}

#[allow(clippy::too_many_arguments)]
fn pipeline(o: &Opts, p: &Arc<Progress>, ffmpeg: &Path, ncnn: &Path, models: &Path, name: &str, pr: &Probe, ow: usize, oh: usize, chunk_n: usize, cores: usize, work: &Path, vonly: &Path) -> Result<(), String> {
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let fail = {
        let fe = first_err.clone();
        let p = p.clone();
        move |e: String| {
            let mut g = fe.lock().unwrap();
            if g.is_none() {
                *g = Some(e);
            }
            p.cancel.store(true, Ordering::SeqCst);
        }
    };
    let dec_log = File::create(work.join("ffmpeg_dec.log")).map_err(|e| e.to_string())?;
    let enc_log = File::create(work.join("ffmpeg_enc.log")).map_err(|e| e.to_string())?;
    let mut nlog = File::create(work.join("ncnn.log")).map_err(|e| e.to_string())?;

    // decoder: constant frame rate rawvideo on stdout
    let mut dec = command(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(&o.src)
        .args(["-map", "0:v:0", "-an", "-sn", "-vf", &format!("fps={}", pr.fps), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::from(dec_log))
        .spawn()
        .map_err(|e| format!("cannot start ffmpeg: {e}"))?;
    let dec_out = dec.stdout.take().unwrap();
    let dec_kid: Kid = Arc::new(Mutex::new(Some(dec)));

    // encoder: rgb24 on stdin
    let mut enc_args: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"].map(String::from).to_vec();
    enc_args.push(format!("{ow}x{oh}"));
    enc_args.extend(["-framerate".into(), pr.fps.clone(), "-i".into(), "-".into(), "-vf".into(), "crop=trunc(iw/2)*2:trunc(ih/2)*2".into()]);
    enc_args.extend(o.enc.args(cores.saturating_sub(1).max(2)));
    enc_args.extend(["-pix_fmt".into(), "yuv420p".into()]);
    enc_args.push(vonly.to_string_lossy().to_string());
    let mut enc = command(ffmpeg).args(&enc_args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::from(enc_log)).spawn().map_err(|e| format!("cannot start ffmpeg encoder: {e}"))?;
    let enc_in = enc.stdin.take().unwrap();
    let enc_kid: Kid = Arc::new(Mutex::new(Some(enc)));

    let (q_in_tx, q_in_rx): (SyncSender<Option<Chunk>>, Receiver<Option<Chunk>>) = sync_channel(1);
    let (q_out_tx, q_out_rx): (SyncSender<Option<Chunk>>, Receiver<Option<Chunk>>) = sync_channel(1);
    let frame_bytes = pr.w * pr.h * 3;
    let writers = cores.clamp(1, 3);

    thread::scope(|s| {
        // ---- producer: decode pipe -> PNG files (parallel writers) ----
        s.spawn({
            let (p, fail, work) = (p.clone(), fail.clone(), work.to_path_buf());
            let (w, h) = (pr.w, pr.h);
            move || {
                let mut dec_out = dec_out;
                let pending = Arc::new(AtomicUsize::new(0));
                let (tx, rx) = sync_channel::<(PathBuf, Vec<u8>)>(writers * 2);
                let rx = Arc::new(Mutex::new(rx));
                let mut hs = vec![];
                for _ in 0..writers {
                    let (rx, pending, fail) = (rx.clone(), pending.clone(), fail.clone());
                    hs.push(thread::spawn(move || loop {
                        let job = rx.lock().unwrap().recv();
                        match job {
                            Ok((path, data)) => {
                                if let Err(e) = write_png(&path, w, h, &data) {
                                    fail(e);
                                }
                                pending.fetch_sub(1, Ordering::SeqCst);
                            }
                            Err(_) => break,
                        }
                    }));
                }
                let mut k = 0usize;
                let mut eof = false;
                let mut buf = vec![0u8; frame_bytes];
                'outer: while !eof && !p.cancel.load(Ordering::SeqCst) {
                    let dir = work.join(format!("in_{k}"));
                    if fs::create_dir(&dir).is_err() {
                        fail("cannot create chunk folder".into());
                        break;
                    }
                    let mut n = 0;
                    while n < chunk_n {
                        if p.cancel.load(Ordering::SeqCst) {
                            break 'outer;
                        }
                        match read_full(&mut dec_out, &mut buf) {
                            Ok(true) => {}
                            Ok(false) => {
                                eof = true;
                                break;
                            }
                            Err(e) => {
                                fail(format!("decoder read failed: {e}"));
                                break 'outer;
                            }
                        }
                        pending.fetch_add(1, Ordering::SeqCst);
                        if tx.send((dir.join(format!("{n:06}.png")), buf.clone())).is_err() {
                            break 'outer;
                        }
                        n += 1;
                    }
                    while pending.load(Ordering::SeqCst) > 0 {
                        if p.cancel.load(Ordering::SeqCst) {
                            break 'outer;
                        }
                        thread::sleep(Duration::from_millis(3));
                    }
                    if n == 0 {
                        let _ = fs::remove_dir_all(&dir);
                        break;
                    }
                    if q_in_tx.send(Some(Chunk { dir, n })).is_err() {
                        break;
                    }
                    k += 1;
                }
                drop(tx);
                for h in hs {
                    let _ = h.join();
                }
                let _ = q_in_tx.send(None);
            }
        });

        // ---- consumer: parallel PNG decode, ordered write to encoder ----
        let consumer = s.spawn({
            let (p, fail) = (p.clone(), fail.clone());
            move || {
                let mut enc_in = enc_in;
                let decoders = cores.clamp(1, 3);
                loop {
                    let item = match q_out_rx.recv() {
                        Ok(Some(c)) => c,
                        _ => break,
                    };
                    let next = AtomicUsize::new(0);
                    let slots: Mutex<BTreeMap<usize, Vec<u8>>> = Mutex::new(BTreeMap::new());
                    let cv = Condvar::new();
                    let written = AtomicUsize::new(0);
                    let window = decoders * 3;
                    let stop = AtomicBool::new(false);
                    thread::scope(|s2| {
                        for _ in 0..decoders {
                            s2.spawn(|| loop {
                                let j = next.fetch_add(1, Ordering::SeqCst);
                                if j >= item.n || stop.load(Ordering::SeqCst) {
                                    break;
                                }
                                // bounded look-ahead so memory stays small
                                while j >= written.load(Ordering::SeqCst) + window && !stop.load(Ordering::SeqCst) {
                                    thread::sleep(Duration::from_millis(2));
                                }
                                let path = item.dir.join(format!("{j:06}.png"));
                                let r = read_png(&path).and_then(|(w, h, d)| {
                                    if w == ow && h == oh {
                                        Ok(d)
                                    } else if w >= ow && h >= oh {
                                        Ok(resize_rgb(&d, w, h, ow, oh))
                                    } else {
                                        Err(format!("GPU output {w}x{h} is smaller than the requested {ow}x{oh}"))
                                    }
                                });
                                match r {
                                    Ok(d) => {
                                        slots.lock().unwrap().insert(j, d);
                                        cv.notify_all();
                                    }
                                    Err(e) => {
                                        fail(e);
                                        stop.store(true, Ordering::SeqCst);
                                        cv.notify_all();
                                        break;
                                    }
                                }
                            });
                        }
                        let mut j = 0;
                        while j < item.n {
                            let data = {
                                let mut g = slots.lock().unwrap();
                                loop {
                                    if let Some(d) = g.remove(&j) {
                                        break Some(d);
                                    }
                                    if stop.load(Ordering::SeqCst) || p.cancel.load(Ordering::SeqCst) {
                                        break None;
                                    }
                                    g = cv.wait_timeout(g, Duration::from_millis(50)).unwrap().0;
                                }
                            };
                            let Some(d) = data else {
                                stop.store(true, Ordering::SeqCst);
                                break;
                            };
                            if enc_in.write_all(&d).is_err() {
                                fail("The video encoder stopped unexpectedly (see log_error\\ffmpeg_enc.log).".into());
                                stop.store(true, Ordering::SeqCst);
                                break;
                            }
                            j += 1;
                            written.store(j, Ordering::SeqCst);
                        }
                        stop.store(true, Ordering::SeqCst);
                    });
                    let _ = fs::remove_dir_all(&item.dir);
                    if p.cancel.load(Ordering::SeqCst) {
                        break;
                    }
                }
                drop(enc_in); // closes the pipe so ffmpeg finishes
            }
        });

        // ---- GPU stage (this thread) ----
        let mut done = 0usize;
        let t0 = Instant::now();
        p.say("Preparing first frames...");
        'gpu: loop {
            if p.cancel.load(Ordering::SeqCst) {
                break;
            }
            let chunk = match q_in_rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            };
            let dout = PathBuf::from(format!("{}_out", chunk.dir.display()));
            if fs::create_dir(&dout).is_err() {
                fail("cannot create output chunk folder".into());
                break;
            }
            let mut cmd = command(ncnn);
            cmd.args(["-i"]).arg(&chunk.dir).arg("-o").arg(&dout).args(["-n", name, "-s", &o.scale.to_string(), "-m"]).arg(models).args(["-f", "png", "-j", &o.jobs]);
            if o.gpu != "auto" && !o.gpu.is_empty() {
                cmd.args(["-g", &o.gpu]);
            }
            if o.tile != 0 {
                cmd.args(["-t", &o.tile.to_string()]);
            }
            let _ = writeln!(nlog, "CMD: {:?}", cmd);
            let log_for_child = match nlog.try_clone() {
                Ok(f) => f,
                Err(e) => {
                    fail(e.to_string());
                    break;
                }
            };
            let log2 = log_for_child.try_clone().unwrap();
            let mut child = match cmd.current_dir(ncnn.parent().unwrap()).stdout(Stdio::from(log_for_child)).stderr(Stdio::from(log2)).spawn() {
                Ok(c) => c,
                Err(e) => {
                    fail(format!("cannot start realesrgan-ncnn-vulkan: {e}"));
                    break;
                }
            };
            let t_start = Instant::now();
            let mut last = Instant::now() - Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(st)) => {
                        if !st.success() {
                            fail(format!("realesrgan-ncnn-vulkan failed (exit code {}).\n{}", st.code().unwrap_or(-1), tail(&work.join("ncnn.log"), 3000)));
                            break 'gpu;
                        }
                        break;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        fail(e.to_string());
                        break 'gpu;
                    }
                }
                if p.cancel.load(Ordering::SeqCst) {
                    let _ = child.kill();
                    let _ = child.wait();
                    break 'gpu;
                }
                if last.elapsed() >= Duration::from_secs(1) {
                    last = Instant::now();
                    let c = count_files(&dout);
                    if c == 0 {
                        p.say(format!("GPU initialising Vulkan / compiling shaders... {}s (first run can take long)", t_start.elapsed().as_secs()));
                    } else {
                        p.done.store(done + c, Ordering::SeqCst);
                        p.say("AI upscaling on GPU");
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
            let got = count_files(&dout);
            if got != chunk.n {
                fail(format!("GPU produced {got} of {} frames.\n{}", chunk.n, tail(&work.join("ncnn.log"), 3000)));
                break;
            }
            let _ = fs::remove_dir_all(&chunk.dir);
            done += chunk.n;
            p.done.store(done, Ordering::SeqCst);
            if p.total.load(Ordering::SeqCst) < done {
                p.total.store(done, Ordering::SeqCst); // estimate was low
            }
            if q_out_tx.send(Some(Chunk { dir: dout, n: chunk.n })).is_err() {
                break;
            }
        }
        let _ = q_out_tx.send(None);
        drop(q_in_rx); // unblock the producer if it is waiting to send
        if p.cancel.load(Ordering::SeqCst) {
            kill(&dec_kid);
        }
        let _ = consumer.join();
        let _ = t0;
    });

    if let Some(e) = first_err.lock().unwrap().take() {
        kill(&dec_kid);
        kill(&enc_kid);
        return Err(e);
    }
    if p.cancel.load(Ordering::SeqCst) {
        kill(&dec_kid);
        kill(&enc_kid);
        return Err("Cancelled.".into());
    }
    let done = p.done.load(Ordering::SeqCst);
    if done == 0 {
        kill(&dec_kid);
        kill(&enc_kid);
        return Err("No frames could be read from the video.".into());
    }
    p.say("Finishing video encode...");
    if let Some(mut c) = dec_kid.lock().unwrap().take() {
        let _ = c.wait();
    }
    let st = enc_kid.lock().unwrap().take().map(|mut c| c.wait());
    if !matches!(st, Some(Ok(s)) if s.success()) {
        return Err(format!("FFmpeg failed to encode the video.\n{}", tail(&work.join("ffmpeg_enc.log"), 3000)));
    }
    p.say("Adding audio...");
    let mux = |audio_codec: &[&str]| -> Result<(), String> {
        let mut c = command(ffmpeg);
        c.args(["-y", "-hide_banner", "-loglevel", "error", "-i"]).arg(vonly).arg("-i").arg(&o.src).args(["-map", "0:v:0", "-map", "1:a?", "-c:v", "copy"]).args(audio_codec).args(["-shortest", "-movflags", "+faststart"]).arg(&o.dst);
        let out = c.output().map_err(|e| format!("cannot run ffmpeg: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).chars().take(1500).collect())
        }
    };
    if let Some(parent) = o.dst.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    if mux(&["-c:a", "copy"]).is_err() {
        mux(&["-c:a", "aac", "-b:a", "192k"]).map_err(|e| format!("FFmpeg could not write the output file:\n{e}"))?;
    }
    p.total.store(done, Ordering::SeqCst);
    p.say(format!("Done. {done} frames in {}s.", p.started.lock().unwrap().map(|t| t.elapsed().as_secs()).unwrap_or(0)));
    Ok(())
}

fn read_full(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut got = 0;
    while got < buf.len() {
        let n = r.read(&mut buf[got..])?;
        if n == 0 {
            return Ok(false); // EOF (a trailing partial frame is dropped)
        }
        got += n;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn probe_parse() {
        let s = "Input #0, mov,mp4, from 'a.mp4':\n  Duration: 00:01:30.50, start: 0.000000, bitrate: 1000 kb/s\n    Stream #0:0(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1920x1080 [SAR 1:1 DAR 16:9], 900 kb/s, 23.98 fps, 23.98 tbr, 24k tbn (default)\n    Stream #0:1(und): Audio: aac (LC), 48000 Hz\n";
        let p = parse_probe(s).unwrap();
        assert_eq!((p.w, p.h), (1920, 1080));
        assert_eq!(p.fps, "24000/1001");
        assert!((p.duration - 90.5).abs() < 1e-6);
    }
    #[test]
    fn probe_vfr_uses_tbr() {
        let s = "  Duration: 00:00:03.00\n    Stream #0:0: Video: h264, yuv420p, 320x180, 18.51 fps, 24 tbr, 12288 tbn\n";
        let p = parse_probe(s).unwrap();
        assert_eq!(p.fps, "24");
    }
    #[test]
    fn jobs_and_chunk() {
        assert!(valid_jobs("2:2:2") && valid_jobs("1:2:2") && !valid_jobs("2:2") && !valid_jobs("a:b:c"));
        assert_eq!(default_chunk(1280, 720, 2), 1_200_000_000 / ((1280 * 720 + 2560 * 1440) * 3 / 2));
        assert_eq!(default_chunk(64, 64, 2), 480);
    }
    #[test]
    fn resize_identity_and_half() {
        let img: Vec<u8> = (0..4 * 4 * 3).map(|i| i as u8).collect();
        assert_eq!(resize_rgb(&img, 4, 4, 4, 4), img);
        let flat = vec![100u8; 8 * 8 * 3];
        assert!(resize_rgb(&flat, 8, 8, 3, 3).iter().all(|&v| v == 100));
    }
}

// ---------- batch helpers ----------
pub const VIDEO_EXTS: &[&str] = &["mp4", "mkv", "avi", "mov", "webm", "m4v", "wmv", "flv", "ts", "mpg", "mpeg"];

pub fn is_video(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| VIDEO_EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false)
}

/// True for names this program writes (`<name>_AI_2x`), so a folder run never feeds results back in.
pub fn is_output_name(stem: &str) -> bool {
    match stem.rfind("_AI_") {
        Some(i) => {
            let t = &stem[i + 4..];
            let t = t.split(' ').next().unwrap_or("");
            t.len() >= 2 && t.ends_with('x') && t[..t.len() - 1].chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// Files and folders to a sorted, de-duplicated list of videos. Folders are searched one level deep, or fully with `recursive`.
pub fn collect_videos(inputs: &[PathBuf], recursive: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: u8, recursive: bool, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if recursive && depth < 12 {
                    walk(&p, depth + 1, recursive, out);
                }
            } else if is_video(&p) && !is_output_name(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()) {
                out.push(p);
            }
        }
    }
    let mut out = vec![];
    for i in inputs {
        if i.is_dir() {
            walk(i, 0, recursive, &mut out);
        } else if is_video(i) {
            out.push(i.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `<out_dir or source folder>/<stem>_AI_<scale>x.mp4`; never an existing name (`... (2).mp4`).
pub fn unique_dst(src: &Path, out_dir: Option<&Path>, scale: u32, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "out".into());
    let dir = out_dir.map(|d| d.to_path_buf()).unwrap_or_else(|| src.parent().map(|p| p.to_path_buf()).unwrap_or_default());
    let first = dir.join(format!("{stem}_AI_{scale}x.mp4"));
    if !exists(&first) {
        return first;
    }
    for n in 2..10_000 {
        let c = dir.join(format!("{stem}_AI_{scale}x ({n}).mp4"));
        if !exists(&c) {
            return c;
        }
    }
    first
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    #[test]
    fn names() {
        assert!(is_video(Path::new("a/B.MKV")));
        assert!(!is_video(Path::new("a/b.txt")));
        assert!(is_output_name("ep01_AI_2x"));
        assert!(is_output_name("ep01_AI_3x (2)"));
        assert!(!is_output_name("ep01"));
        assert!(!is_output_name("ep_AI_notes"));
    }
    #[test]
    fn unique() {
        let taken = |p: &Path| p.ends_with("a_AI_2x.mp4") || p.ends_with("a_AI_2x (2).mp4");
        assert_eq!(unique_dst(Path::new("d/a.mkv"), None, 2, |_| false), PathBuf::from("d/a_AI_2x.mp4"));
        assert_eq!(unique_dst(Path::new("d/a.mkv"), Some(Path::new("o")), 2, taken), PathBuf::from("o/a_AI_2x (3).mp4"));
    }
    #[test]
    fn collect() {
        let d = std::env::temp_dir().join(format!("au_t_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sub")).unwrap();
        for f in ["b.mp4", "a.mkv", "a_AI_2x.mp4", "n.txt", "sub/c.avi"] {
            fs::write(d.join(f), b"x").unwrap();
        }
        let flat = collect_videos(&[d.clone()], false);
        assert_eq!(flat, vec![d.join("a.mkv"), d.join("b.mp4")]);
        let deep = collect_videos(&[d.clone()], true);
        assert_eq!(deep.len(), 3);
        let _ = fs::remove_dir_all(&d);
    }
}

/// Version text: crate version plus the commit CI built it from, when known.
pub fn version_text() -> String {
    match option_env!("GITHUB_SHA") {
        Some(sha) if sha.len() >= 7 => format!("{} ({})", env!("CARGO_PKG_VERSION"), &sha[..7]),
        _ => env!("CARGO_PKG_VERSION").to_string(),
    }
}
pub const REPO_URL: &str = "https://github.com/Ada9digit/animeup";
