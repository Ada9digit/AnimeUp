//! Native window (egui): queue of videos, drag and drop, settings, progress. No browser, no server.
use animeup::*;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, PartialEq)]
enum St {
    Waiting,
    Running,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone)]
struct Item {
    src: PathBuf,
    dst: Option<PathBuf>,
    st: St,
}

#[derive(Default)]
struct Tools {
    checked: bool,
    ffmpeg: Option<PathBuf>,
    ncnn: bool,
    encoders: Vec<&'static str>,
}

/// State of the in-app update check.
#[derive(Clone, Debug)]
enum Upd {
    Idle,
    Checking,
    Msg(String),
    Offer { source: String, sha256: String },
    Installing,
    Installed,
    Failed(String),
}

struct App {
    upd: Arc<Mutex<Upd>>,
    queue: Arc<Mutex<Vec<Item>>>,
    prog: Arc<Progress>,
    running: Arc<AtomicBool>,
    stop_all: Arc<AtomicBool>,
    tools: Arc<Mutex<Tools>>,
    scale: u32,
    model: Model,
    enc: Enc,
    gpu: String,
    jobs: String,
    tile: u32,
    out_dir: Option<PathBuf>,
    ffmpeg_text: String,
    note: String,
}

fn check_tools(tools: &Arc<Mutex<Tools>>, ctx: &egui::Context) {
    let tools = tools.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let ff = find_ffmpeg();
        let enc = ff.as_ref().map(|f| encoders(f)).unwrap_or_default();
        let ncnn = find_ncnn().is_some();
        *tools.lock().unwrap() = Tools { checked: true, ffmpeg: ff, ncnn, encoders: enc };
        ctx.request_repaint();
    });
}

impl App {
    fn new(ctx: &egui::Context) -> App {
        let tools = Arc::new(Mutex::new(Tools::default()));
        check_tools(&tools, ctx);
        App {
            upd: Arc::new(Mutex::new(Upd::Idle)),
            queue: Arc::new(Mutex::new(vec![])),
            prog: Progress::new(),
            running: Arc::new(AtomicBool::new(false)),
            stop_all: Arc::new(AtomicBool::new(false)),
            tools,
            scale: 3,
            model: Model::AnimeVideoV3,
            enc: Enc::X264,
            gpu: "auto".into(),
            jobs: "2:2:2".into(),
            tile: 0,
            out_dir: None,
            ffmpeg_text: String::new(),
            note: String::new(),
        }
    }

    fn add(&mut self, paths: &[PathBuf]) {
        let vids = collect_videos(paths, true);
        let mut q = self.queue.lock().unwrap();
        let mut added = 0;
        for v in vids {
            if !q.iter().any(|i| i.src == v) {
                q.push(Item { src: v, dst: None, st: St::Waiting });
                added += 1;
            }
        }
        self.note = if added == 0 { "No new videos found in that selection.".into() } else { format!("{added} video(s) added.") };
    }

    /// Check GitHub for a newer build. With `install`, a newer build is installed right away (nothing is
    /// installed while jobs run: the Install button is shown instead).
    fn check_update(&self, ctx: &egui::Context, install: bool) {
        *self.upd.lock().unwrap() = Upd::Checking;
        let (st, ctx) = (self.upd.clone(), ctx.clone());
        let busy = self.running.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            *st.lock().unwrap() = match updater::check() {
                Ok(updater::Check::Newer { sha256, .. }) if install && !busy => {
                    *st.lock().unwrap() = Upd::Installing;
                    ctx.request_repaint();
                    match updater::install(&sha256) {
                        Ok(()) => Upd::Installed,
                        Err(e) => Upd::Failed(e),
                    }
                }
                Ok(updater::Check::Newer { source, sha256 }) => Upd::Offer { source, sha256 },
                Ok(updater::Check::Current) => Upd::Msg(format!("You have the latest version ({}).", version_text())),
                Ok(updater::Check::DevBuild) => Upd::Msg("Not a published build; cannot compare.".into()),
                Err(e) => Upd::Failed(e),
            };
            ctx.request_repaint();
        });
    }

    fn install_update(&self, ctx: &egui::Context, sha256: String) {
        *self.upd.lock().unwrap() = Upd::Installing;
        let (st, ctx) = (self.upd.clone(), ctx.clone());
        std::thread::spawn(move || {
            *st.lock().unwrap() = match updater::install(&sha256) {
                Ok(()) => Upd::Installed,
                Err(e) => Upd::Failed(e),
            };
            ctx.request_repaint();
        });
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        self.stop_all.store(false, Ordering::SeqCst);
        let (queue, prog, running, stop, ctx) = (self.queue.clone(), self.prog.clone(), self.running.clone(), self.stop_all.clone(), ctx.clone());
        let (scale, model, enc, gpu, jobs, tile, out_dir) = (self.scale, self.model, self.enc, self.gpu.clone(), self.jobs.clone(), self.tile, self.out_dir.clone());
        std::thread::spawn(move || {
            let n = queue.lock().unwrap().len();
            for i in 0..n {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                let src = {
                    let mut q = queue.lock().unwrap();
                    if q[i].st != St::Waiting {
                        continue;
                    }
                    q[i].st = St::Running;
                    q[i].src.clone()
                };
                let dst = unique_dst(&src, out_dir.as_deref(), scale, |p| p.exists());
                queue.lock().unwrap()[i].dst = Some(dst.clone());
                ctx.request_repaint();
                let o = Opts { src, dst, scale, model, jobs: jobs.clone(), gpu: gpu.clone(), tile, enc, chunk: None };
                animeup::run(&o, &prog);
                let res = if prog.state.load(Ordering::SeqCst) == ST_DONE {
                    St::Done
                } else if stop.load(Ordering::SeqCst) {
                    St::Cancelled
                } else {
                    St::Failed(prog.error.lock().unwrap().clone())
                };
                queue.lock().unwrap()[i].st = res;
                ctx.request_repaint();
            }
            for it in queue.lock().unwrap().iter_mut() {
                if it.st == St::Running {
                    it.st = St::Cancelled;
                }
            }
            running.store(false, Ordering::SeqCst);
            ctx.request_repaint();
        });
    }

    fn cancel(&mut self) {
        self.stop_all.store(true, Ordering::SeqCst);
        self.prog.cancel.store(true, Ordering::SeqCst);
    }
}

fn pick_files() -> Vec<PathBuf> {
    rfd::FileDialog::new().add_filter("Video", VIDEO_EXTS).pick_files().unwrap_or_default()
}
fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

/// Open a web address in the default browser (the page is only opened, nothing is downloaded).

fn open_folder(p: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(p).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(p).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

fn fmt_time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drag and drop
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.add(&dropped);
        }
        let running = self.running.load(Ordering::SeqCst);
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
        let (checked, ffmpeg_ok, ncnn_ok, encs) = {
            let t = self.tools.lock().unwrap();
            (t.checked, t.ffmpeg.is_some(), t.ncnn, t.encoders.clone())
        };

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(4.0);
            if running {
                let (done, total) = (self.prog.done.load(Ordering::SeqCst), self.prog.total.load(Ordering::SeqCst));
                let frac = if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let started = *self.prog.started.lock().unwrap();
                let eta = match (started, done) {
                    (Some(t), d) if d > 20 && total > d => {
                        let el = t.elapsed().as_secs_f64();
                        format!("  |  about {} left for this video", fmt_time(el * (total - d) as f64 / d as f64))
                    }
                    _ => String::new(),
                };
                ui.add(egui::ProgressBar::new(frac).show_percentage().text(format!("{done} / {total} frames{eta}")));
                ui.label(self.prog.stage.lock().unwrap().clone());
            } else if !self.note.is_empty() {
                ui.label(&self.note);
            }
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().frame(egui::Frame::central_panel(&ctx.style()).inner_margin(10.0)).show(ctx, |ui| {
            if checked && !ffmpeg_ok {
                ui.group(|ui| {
                    ui.colored_label(egui::Color32::from_rgb(220, 90, 60), "ffmpeg was not found.");
                    ui.horizontal(|ui| {
                        let sc = scan_state();
                        if sc.running {
                            ui.spinner();
                            ui.label(format!("Searching your drives... {} folders", sc.scanned));
                            ctx.request_repaint_after(std::time::Duration::from_millis(500));
                        } else if ui.button("Search my drives").clicked() {
                            start_scan();
                        }
                        if sc.done && sc.found.is_some() {
                            check_tools(&self.tools, ctx);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("or path to ffmpeg.exe:");
                        ui.text_edit_singleline(&mut self.ffmpeg_text);
                        if ui.button("Use").clicked() && ffmpeg_works(Path::new(self.ffmpeg_text.trim())) {
                            let _ = cfg_set("ffmpeg", self.ffmpeg_text.trim());
                            check_tools(&self.tools, ctx);
                        }
                    });
                });
            }
            if checked && !ncnn_ok {
                ui.colored_label(egui::Color32::from_rgb(220, 90, 60), "realesrgan-ncnn-vulkan.exe is missing (ncnn folder or next to animeup.exe). Double-click setup.cmd.");
            }

            ui.heading("Queue");
            ui.horizontal(|ui| {
                if ui.add_enabled(!running, egui::Button::new("Add videos...")).clicked() {
                    let f = pick_files();
                    if !f.is_empty() {
                        self.add(&f);
                    }
                }
                if ui.add_enabled(!running, egui::Button::new("Add folder...")).clicked() {
                    if let Some(d) = pick_folder() {
                        self.add(&[d]);
                    }
                }
                if ui.add_enabled(!running, egui::Button::new("Clear finished")).clicked() {
                    self.queue.lock().unwrap().retain(|i| !matches!(i.st, St::Done | St::Cancelled));
                }
                if ui.add_enabled(!running, egui::Button::new("Clear all")).clicked() {
                    self.queue.lock().unwrap().clear();
                }
                #[cfg(not(windows))]
                ui.label("(drop files here)");
            });

            egui::ScrollArea::vertical().max_height(ui.available_height() - 170.0).auto_shrink([false, false]).show(ui, |ui| {
                let mut remove: Option<usize> = None;
                let q = self.queue.lock().unwrap().clone();
                if q.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| ui.label("Drop videos or folders here"));
                }
                for (n, it) in q.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let name = it.src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        ui.label(&name).on_hover_text(it.src.display().to_string());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !running || it.st == St::Waiting {
                                if ui.small_button("x").clicked() {
                                    remove = Some(n);
                                }
                            }
                            match &it.st {
                                St::Waiting => ui.weak("waiting"),
                                St::Running => ui.colored_label(egui::Color32::from_rgb(80, 160, 240), "working..."),
                                St::Done => ui.colored_label(egui::Color32::from_rgb(70, 180, 90), "done"),
                                St::Cancelled => ui.weak("cancelled"),
                                St::Failed(e) => ui.colored_label(egui::Color32::from_rgb(220, 90, 60), "failed").on_hover_text(e.clone()),
                            };
                        });
                    });
                    if let St::Failed(e) = &it.st {
                        ui.colored_label(egui::Color32::from_rgb(220, 90, 60), e);
                    }
                }
                if let Some(n) = remove {
                    let mut q = self.queue.lock().unwrap();
                    if n < q.len() {
                        q.remove(n);
                    }
                }
            });

            ui.separator();
            ui.add_enabled_ui(!running, |ui| {
                egui::Grid::new("opts").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Scale");
                    ui.horizontal(|ui| {
                        for s in [2u32, 3, 4] {
                            ui.radio_value(&mut self.scale, s, format!("{s}x"));
                        }
                        ui.weak("(360p x3 = 1080p)");
                    });
                    ui.end_row();
                    ui.label("Model");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.model, Model::AnimeVideoV3, "AnimeVideo v3 (fast)");
                        ui.radio_value(&mut self.model, Model::X4PlusAnime, "x4plus-anime (slow, detailed)");
                    });
                    ui.end_row();
                    ui.label("Encoder");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.enc, Enc::X264, "x264 (CPU)");
                        for (name, key, e) in [("nvenc", "h264_nvenc", Enc::Nvenc), ("qsv", "h264_qsv", Enc::Qsv), ("amf", "h264_amf", Enc::Amf), ("videotoolbox", "h264_videotoolbox", Enc::VideoToolbox)] {
                            if encs.contains(&key) {
                                ui.radio_value(&mut self.enc, e, name);
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Save to");
                    ui.horizontal(|ui| {
                        ui.label(match &self.out_dir {
                            Some(d) => d.display().to_string(),
                            None => "same folder as each video".into(),
                        });
                        if ui.button("Choose...").clicked() {
                            if let Some(d) = pick_folder() {
                                self.out_dir = Some(d);
                            }
                        }
                        if self.out_dir.is_some() && ui.button("Reset").clicked() {
                            self.out_dir = None;
                        }
                    });
                    ui.end_row();
                    ui.label("Advanced");
                    ui.collapsing("GPU, threads, tile", |ui| {
                        ui.horizontal(|ui| {
                            ui.label("GPU id");
                            ui.add(egui::TextEdit::singleline(&mut self.gpu).desired_width(50.0));
                            ui.label("threads");
                            ui.add(egui::TextEdit::singleline(&mut self.jobs).desired_width(60.0));
                            ui.label("tile");
                            ui.add(egui::DragValue::new(&mut self.tile).range(0..=1024));
                        });
                    });
                    ui.end_row();
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let has_waiting = self.queue.lock().unwrap().iter().any(|i| i.st == St::Waiting);
                if running {
                    if ui.button("Cancel").clicked() {
                        self.cancel();
                    }
                } else if ui.add_enabled(has_waiting && ffmpeg_ok && ncnn_ok, egui::Button::new("Start")).clicked() {
                    self.start(ctx);
                }
                let last_dir = self.queue.lock().unwrap().iter().rev().find_map(|i| i.dst.clone()).and_then(|d| d.parent().map(|p| p.to_path_buf()));
                if let Some(d) = last_dir {
                    if ui.button("Open output folder").clicked() {
                        open_folder(&d);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let state = self.upd.lock().unwrap().clone();
                    let busy = self.running.load(Ordering::SeqCst);
                    match state {
                        Upd::Idle => {
                            if ui.small_button("Check version and update now").on_hover_text(REPO_URL).clicked() {
                                self.check_update(ctx, true);
                            }
                        }
                        Upd::Checking => {
                            ui.weak("Checking...");
                        }
                        Upd::Msg(t) => {
                            if ui.small_button("Check version and update now").clicked() {
                                self.check_update(ctx, true);
                            }
                            ui.weak(t);
                        }
                        Upd::Offer { source, sha256 } => {
                            let b = ui.add_enabled(!busy, egui::Button::new("Install update").small());
                            if busy {
                                b.on_hover_text("Finish or cancel the running jobs first");
                            } else if b.clicked() {
                                self.install_update(ctx, sha256);
                            }
                            ui.label(format!("Update available ({})", &source[..source.len().min(7)]));
                        }
                        Upd::Installing => {
                            ui.weak("Installing...");
                        }
                        Upd::Installed => {
                            if ui.small_button("Restart now").clicked() {
                                updater::relaunch();
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            ui.label("Updated.");
                        }
                        Upd::Failed(e) => {
                            if ui.small_button("Try again").clicked() {
                                self.check_update(ctx, true);
                            }
                            ui.colored_label(egui::Color32::from_rgb(230, 90, 70), e);
                        }
                    }
                    ui.weak(format!("AnimeUp {}", version_text()));
                });
            });
        });
    }
}

pub fn run() {
    updater::cleanup_old();
    #[cfg(windows)]
    unsafe {
        // Started by double click: drop the console window so only the app window shows.
        extern "system" {
            fn FreeConsole() -> i32;
        }
        FreeConsole();
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([780.0, 620.0]).with_min_inner_size([600.0, 480.0]).with_title("AnimeUp"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("AnimeUp", opts, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx))))) {
        eprintln!("Cannot open the window: {e}");
        eprintln!("Try:  animeup --web   (opens the page in your browser)");
    }
}
