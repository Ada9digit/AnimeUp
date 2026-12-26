# AnimeUp

Upscales anime video with Real-ESRGAN (ncnn-vulkan) and FFmpeg. Written in [Blood](https://github.com/anomalyco/blood) (the earlier Rust version is in this repository's history, last at commit 181bf18).

- `animeup` with no arguments opens the window: paste a video or folder path (folders are searched, our own `_AI_` outputs are skipped), pick scale, encoder and model, press Start. Files are processed one after another in a separate process, so the window stays responsive. **Check version and update now** replaces the program with the published build after checking its SHA-256.
- `animeup queue INPUT SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` and `animeup update WORK` are what the window starts.
- `animeup run SRC DST SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` runs one job from the command line; progress is written to `WORK/progress.txt`.
- `animeup name FILE [OUTDIR] [SCALE]` and `animeup probe FILE [FFMPEG]` print the output name and the video info.

## Install

Open **Command Prompt** and run:

```cmd
curl.exe -L -o animeup.exe "https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/dist/animeup.exe"
curl.exe -L -O "https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/setup.cmd" -O "https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/get_ffmpeg.cmd"
setup.cmd
animeup.exe
```

`setup.cmd` downloads the Real-ESRGAN ncnn upscaler and FFmpeg next to the program (once). To update, use the **Check version and update now** button, or run the first line again.

**Linux (x64) and macOS (Apple Silicon):**

```sh
curl -L -o animeup "https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/dist/animeup-linux-x86_64"   # macOS: dist/animeup-macos-arm64
curl -L -O "https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/setup.sh"
chmod +x animeup && sh setup.sh && ./animeup
```

To build it yourself instead: install [Blood](https://github.com/anomalyco/blood) 0.0.23 (on Windows also LLVM and the Visual Studio C++ Build Tools), then `blood pkg fetch` and `blood build`.

Needs `ffmpeg` (next to the program or on PATH) and `ncnn/realesrgan-ncnn-vulkan` with its `models` folder (`setup.cmd` on Windows, `./setup.sh` elsewhere; `get_ffmpeg.cmd` fetches ffmpeg).

Build: `blood build` (Blood 0.0.23). Tests: `blood test`. Windows support in Blood and in its `ui` package is experimental.
