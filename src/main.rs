mod gui;
mod ui;
use animeup::*;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

const HELP: &str = "\
animeup - local anime video upscaler (Real-ESRGAN ncnn-Vulkan + FFmpeg)

  animeup                       open the window (queue, drag and drop)
  animeup --version             show the version and where to get updates
  animeup --web                 open the page in your browser instead (local only)
  animeup --batch INPUT... [-o OUTDIR] [-r] [options]
                                upscale many videos in turn (INPUT = files and/or folders,
                                -r = search folders fully). Output: <name>_AI_<scale>x.mp4
  animeup INPUT [OUTPUT] [options]

  -s, --scale <2|3|4>      default 2
  -m, --model <v3|x4plus-anime>   default v3 (realesr-animevideov3)
  -j <load:proc:save>      default 2:2:2
  -g <gpu id|auto>         default auto
  -t <tile>                default 0 (auto)
  -e, --encoder <x264|nvenc|qsv|amf|videotoolbox>   default x264
      --chunk <frames>     frames per GPU batch (default: from resolution)
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--gui" {
        gui::run();
        return;
    }
    if args[0] == "--web" || args[0] == "--ui" {
        ui::run();
        return;
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("animeup {}\nUpdates: {}", version_text(), REPO_URL);
        return;
    }
    if args[0] == "-h" || args[0] == "--help" {
        print!("{HELP}");
        return;
    }
    let (mut scale, mut model, mut jobs, mut gpu, mut tile, mut enc, mut chunk) = (2u32, Model::AnimeVideoV3, "2:2:2".to_string(), "auto".to_string(), 0u32, Enc::X264, None);
    let mut pos: Vec<String> = vec![];
    let (mut batch, mut recursive, mut outdir): (bool, bool, Option<PathBuf>) = (false, false, None);
    let mut i = 0;
    while i < args.len() {
        let next = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "-s" | "--scale" => {
                scale = next(i).parse().unwrap_or(2);
                i += 1
            }
            "-m" | "--model" => {
                model = Model::parse(&next(i));
                i += 1
            }
            "--batch" => batch = true,
            "-r" | "--recursive" => recursive = true,
            "-o" | "--out" => {
                outdir = Some(PathBuf::from(next(i)));
                i += 1
            }
            "-j" => {
                jobs = next(i);
                i += 1
            }
            "-g" => {
                gpu = next(i);
                i += 1
            }
            "-t" => {
                tile = next(i).parse().unwrap_or(0);
                i += 1
            }
            "-e" | "--encoder" => {
                enc = Enc::parse(&next(i));
                i += 1
            }
            "--chunk" => {
                chunk = next(i).parse().ok();
                i += 1
            }
            a => pos.push(a.to_string()),
        }
        i += 1;
    }
    if batch {
        run_batch_cli(&pos, recursive, outdir, scale, model, &jobs, &gpu, tile, enc, chunk);
        return;
    }
    let Some(src) = pos.first().map(PathBuf::from) else {
        print!("{HELP}");
        std::process::exit(2);
    };
    let dst = pos.get(1).map(PathBuf::from).unwrap_or_else(|| {
        let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "out".into());
        src.with_file_name(format!("{stem}_AI_{scale}x.mp4"))
    });
    let o = Opts { src, dst: dst.clone(), scale, model, jobs, gpu, tile, enc, chunk };
    let p = Progress::new();
    let pp = p.clone();
    let h = std::thread::spawn(move || run(&o, &pp));
    let mut last = String::new();
    while !h.is_finished() {
        let s = format!("{} {}/{}", p.stage.lock().unwrap(), p.done.load(Ordering::SeqCst), p.total.load(Ordering::SeqCst));
        if s != last {
            println!("{s}");
            last = s;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let _ = h.join();
    if p.state.load(Ordering::SeqCst) == ST_DONE {
        println!("Done: {}", dst.display());
    } else {
        eprintln!("FAILED: {}", p.error.lock().unwrap());
        std::process::exit(1);
    }
}

#[allow(clippy::too_many_arguments)]
fn run_batch_cli(pos: &[String], recursive: bool, outdir: Option<PathBuf>, scale: u32, model: Model, jobs: &str, gpu: &str, tile: u32, enc: Enc, chunk: Option<usize>) {
    let inputs: Vec<PathBuf> = pos.iter().map(PathBuf::from).collect();
    let vids = collect_videos(&inputs, recursive);
    if vids.is_empty() {
        eprintln!("No videos found. Give files and/or folders after --batch.");
        std::process::exit(2);
    }
    if let Some(d) = &outdir {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("Cannot create output folder: {e}");
            std::process::exit(2);
        }
    }
    println!("{} video(s) queued", vids.len());
    let (mut ok, mut failed) = (0usize, 0usize);
    for (n, src) in vids.iter().enumerate() {
        let dst = unique_dst(src, outdir.as_deref(), scale, |p| p.exists());
        println!("\n[{}/{}] {}\n      -> {}", n + 1, vids.len(), src.display(), dst.display());
        let o = Opts { src: src.clone(), dst: dst.clone(), scale, model, jobs: jobs.to_string(), gpu: gpu.to_string(), tile, enc, chunk };
        let p = Progress::new();
        let pp = p.clone();
        let h = std::thread::spawn(move || run(&o, &pp));
        let mut last = String::new();
        while !h.is_finished() {
            let s = format!("{} {}/{}", p.stage.lock().unwrap(), p.done.load(Ordering::SeqCst), p.total.load(Ordering::SeqCst));
            if s != last {
                println!("      {s}");
                last = s;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let _ = h.join();
        if p.state.load(Ordering::SeqCst) == ST_DONE {
            ok += 1;
            println!("      done");
        } else {
            failed += 1;
            eprintln!("      FAILED: {}", p.error.lock().unwrap());
        }
    }
    println!("\nFinished: {ok} ok, {failed} failed.");
    if failed > 0 {
        std::process::exit(1);
    }
}
