# AnimeUp

Upscales anime video with Real-ESRGAN (ncnn-vulkan) and FFmpeg. Written in [Blood](https://github.com/anomalyco/blood) (the earlier Rust version is in this repository's history, last at commit 181bf18).

- `animeup` with no arguments opens the window: paste a video or folder path (folders are searched, our own `_AI_` outputs are skipped), pick scale, encoder and model, press Start. Files are processed one after another in a separate process, so the window stays responsive. **Check version and update now** replaces the program with the published build after checking its SHA-256.
- `animeup queue INPUT SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` and `animeup update WORK` are what the window starts.
- `animeup run SRC DST SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` runs one job from the command line; progress is written to `WORK/progress.txt`.
- `animeup name FILE [OUTDIR] [SCALE]` and `animeup probe FILE [FFMPEG]` print the output name and the video info.

## Install (Windows)

- **Ready-made:** take `animeup.exe` from `dist/`, run `setup.cmd` (downloads the Real-ESRGAN ncnn upscaler and FFmpeg next to it), then start `animeup.exe`.
- **Build it yourself:** double-click `install-and-build.cmd`. It installs, once, the Visual Studio Build Tools (C++), LLVM and Blood 0.0.23, then runs `blood pkg fetch` and `blood build`. If it just installed something, run it again from a new Command Prompt when asked. Then run `setup.cmd`.

On Linux and macOS take the matching file from `dist/` and run `./setup.sh`.

Needs `ffmpeg` (next to the program or on PATH) and `ncnn/realesrgan-ncnn-vulkan` with its `models` folder (`setup.cmd` on Windows, `./setup.sh` elsewhere; `get_ffmpeg.cmd` fetches ffmpeg).

Build: `blood build` (Blood 0.0.23). Tests: `blood test`. Windows support in Blood and in its `ui` package is experimental.
