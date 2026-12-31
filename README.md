<p align="center"><img src="assets/icon-256.png" width="128" alt="AnimeUp logo"></p>

# AnimeUp

Upscales anime video with Real-ESRGAN (ncnn-vulkan) and FFmpeg. Written in [Blood](https://github.com/anomalyco/blood) (the earlier Rust version is in this repository's history, last at commit 181bf18).

## Result

360p source on the left, the AnimeUp 3x result (1080p) on the right (a slider sweeps across the same frame):

<p align="center"><img src="docs/compare.gif" width="360" alt="360p versus 1080p AnimeUp 3x comparison"></p>

The same comparison as a video: [docs/compare.mp4](docs/compare.mp4).

## Window

Idle: pick a video or folder, scale, encoder and model, then Start.

<p align="center"><img src="docs/ui-idle.png" width="720" alt="AnimeUp window, ready to start"></p>

While it works the options fold away: the stage, a live frame counter (frames done of total), **Cancel all** / **Skip this video**, and one card per video with its preview and progress.

<p align="center"><img src="docs/ui-running.png" width="720" alt="AnimeUp window while upscaling, with frame counter and Cancel all"></p>

- `animeup` with no arguments opens the window: paste a video or folder path (folders are searched, our own `_AI_` outputs are skipped), pick scale, encoder and model, press Start. Files are processed one after another in a separate process, so the window stays responsive. **Check version and update** replaces the program with the published build after checking its SHA-256.
- `animeup queue INPUT SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` and `animeup update WORK` are what the window starts.
- `animeup run SRC DST SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` runs one job from the command line; progress is written to `WORK/progress.txt`.
- `animeup name FILE [OUTDIR] [SCALE]` and `animeup probe FILE [FFMPEG]` print the output name and the video info.

## Install

### Windows

Open **Command Prompt** (Win+R, type `cmd`) and paste this one line. It makes an `AnimeUp` folder in your user folder, downloads `animeup.exe` and starts it:

```cmd
mkdir "%USERPROFILE%\AnimeUp" & cd /d "%USERPROFILE%\AnimeUp" & curl.exe -f -L -O https://raw.githubusercontent.com/Ada9digit/AnimeUpscaling-Blood/main/dist/animeup.exe && animeup.exe
```

On the first Start, AnimeUp downloads the Real-ESRGAN ncnn upscaler and FFmpeg into that same folder (about 150 MB, once). Next time just double-click `animeup.exe` in `%USERPROFILE%\AnimeUp`. Needs Windows 10/11 and a GPU with Vulkan.

### Linux / macOS

```sh
mkdir -p ~/AnimeUp && cd ~/AnimeUp
curl -f -L -o animeup https://raw.githubusercontent.com/Ada9digit/AnimeUpscaling-Blood/main/dist/animeup-linux-x86_64   # macOS (Apple Silicon): animeup-macos-arm64
chmod +x animeup && ./animeup
```

The upscaler is downloaded on the first Start; install FFmpeg yourself (`brew install ffmpeg` or `sudo apt install ffmpeg`). On Linux the upscaler needs Vulkan drivers. macOS may ask you to allow the downloaded app in System Settings > Privacy & Security.

To update, press **Check version and update**, or run the install line again.

Build: `blood build` (Blood 0.0.26). Tests: `blood test`. Windows support in Blood and in its `ui` package is experimental.
