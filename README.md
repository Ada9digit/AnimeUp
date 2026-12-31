<p align="center"><img src="assets/icon-256.png" width="128" alt="AnimeUp logo"></p>

# AnimeUp

Upscale anime video to 2x, 3x or 4x on your own computer with Real-ESRGAN (ncnn-vulkan) and FFmpeg. Nothing is uploaded. Written in [Blood](https://github.com/anomalyco/blood) (the earlier Rust version is in this repository's history, last at commit 181bf18).

<p align="center"><img src="docs/ui.png" width="480" alt="AnimeUp window: video or folder, scale, encoder, model and Start"></p>

**Contents:** [Result](#result) · [Install](#install) · [How to use](#how-to-use) · [Options](#options) · [Output](#output) · [Command line](#command-line) · [Troubleshooting](#troubleshooting) · [Uninstall](#uninstall) · [For developers](#for-developers)

## Result

360p source on the left, the AnimeUp 3x result (1080p) on the right (a slider sweeps across the same frame):

<p align="center"><img src="docs/compare.gif" width="360" alt="360p versus 1080p AnimeUp 3x comparison"></p>

The same comparison as a video: [docs/compare.mp4](docs/compare.mp4).

## Install

### Windows

Open **Command Prompt** (Win+R, type `cmd`) and paste this one line. It makes an `AnimeUp` folder in your user folder, downloads `animeup.exe` and starts it:

```cmd
mkdir "%USERPROFILE%\AnimeUp" & cd /d "%USERPROFILE%\AnimeUp" & curl.exe -f -L -O https://raw.githubusercontent.com/Ada9digit/AnimeUpscaling-Blood/main/dist/animeup.exe && animeup.exe
```

On the first Start, AnimeUp downloads the Real-ESRGAN ncnn upscaler and FFmpeg into that same folder (about 150 MB, once). Next time just double-click `animeup.exe` in `%USERPROFILE%\AnimeUp`. Needs Windows 10/11 and a GPU with Vulkan.

### Move to Program Files (Windows)

Press **Move to Program Files** at the bottom of the window and accept the administrator prompt. If you don't see the button, press **Check version and update** first; if it still isn't there, AnimeUp is already in Program Files.

The button copies `animeup.exe`, the upscaler and FFmpeg to `C:\Program Files\AnimeUp`, makes Start menu and desktop shortcuts, removes those files from the old folder, and reopens AnimeUp. Your videos and other files stay where they are; the old folder is removed only if nothing is left in it. Later updates and tool downloads ask for administrator permission.

### Linux / macOS

```sh
mkdir -p ~/AnimeUp && cd ~/AnimeUp
curl -f -L -o animeup https://raw.githubusercontent.com/Ada9digit/AnimeUpscaling-Blood/main/dist/animeup-linux-x86_64   # macOS (Apple Silicon): animeup-macos-arm64
chmod +x animeup && ./animeup
```

The upscaler is downloaded on the first Start; install FFmpeg yourself (`brew install ffmpeg` or `sudo apt install ffmpeg`). On Linux the upscaler needs Vulkan drivers. macOS may ask you to allow the downloaded app in System Settings > Privacy & Security.

To update, press **Check version and update**, or run the install line again.

## How to use

1. Press **File...** or **Folder...**, or paste a path. Folders are searched up to six levels deep; files AnimeUp made earlier (`_AI_`) are skipped.
2. Pick scale, encoder and model. The line under each row explains the choice.
3. Press **Start upscaling**. On the first run the tools are downloaded first.
4. While it works you see the stage, a percentage with frames done, and one card per video. **Cancel all** stops everything; **Skip this video** (with more than one file) moves on to the next.
5. When it is finished, **Upscale another** returns to the form.

Videos are processed one at a time, in a separate process, so the window stays responsive. **Check version and update** (bottom left) replaces the program with the published build after checking its SHA-256. **Close** is at the bottom right.

## Options

| Option | Choices | Notes |
|---|---|---|
| Scale | x2, x3, x4 | x2 is the fastest and the usual choice (1080p to 4K). x4 suits small sources such as 480p and makes the biggest files |
| Encoder | x264 | CPU, works everywhere, best quality for the size |
| | NVIDIA, Intel, AMD, Apple | Faster hardware encoders; need that GPU and an FFmpeg build that has the encoder |
| Model | Anime video v3 | Fast, made for anime video, 2x to 4x |
| | x4plus anime | Heavier, more fine detail, built for x4 |

## Output

- The result is written next to the source as `name_AI_2x.mp4` (or 3x, 4x). An existing file is never overwritten; a number is added instead.
- Video is H.264 (yuv420p) at the source frame rate. Audio is copied, or converted to AAC if it cannot go into MP4.
- **Subtitles are not carried over.** Keep the original file for them.
- Inputs: mp4, mkv, avi, mov, webm, m4v, wmv, flv, ts, mpg, mpeg.
- Frames are handled in chunks so temporary files stay small, but keep a few GB free in your temp folder.

## Command line

| Command | What it does |
|---|---|
| `animeup` | Open the window |
| `animeup run SRC DST SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` | One job; progress goes to `WORK/progress.txt` |
| `animeup queue INPUT SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` | A file or a whole folder; this is what the window starts |
| `animeup name FILE [OUTDIR] [SCALE]` | Print the output name |
| `animeup probe FILE [FFMPEG]` | Print size, frame rate, duration and chunk size |
| `animeup update WORK` | Check for a new build and install it |

`MODEL` is `animevideov3` or `x4plus-anime`; `ENC` is `x264`, `nvenc`, `qsv`, `amf` or `videotoolbox`; `JOBS` is `load:proc:save` (default `2:2:2`); `GPU` is `auto` or a number; `TILE` 0 means automatic, and a smaller number (for example 200) helps on GPUs with little memory.

## Troubleshooting

| Problem | What to try |
|---|---|
| "Could not download the upscaler" or FFmpeg | Check the connection and press Start again |
| "realesrgan-ncnn-vulkan failed" | Update the GPU driver (Vulkan is needed). On a small GPU, run from the command line with a `TILE` value |
| "ffmpeg could not write the output file" with NVIDIA, Intel or AMD | Choose **x264** |
| "No video stream found" | The file is damaged or not a video |
| Very slow | Use x2, the Anime video v3 model and a hardware encoder; a laptop on battery is slower |

## Uninstall

Delete the `AnimeUp` folder in your user folder. If you moved it to Program Files, delete `C:\Program Files\AnimeUp` (needs administrator) and the two AnimeUp shortcuts. Your videos are not touched.

## For developers

| File | What is in it |
|---|---|
| `core.blood`, `core_tests.blood` | Pure logic (names, probe, encoder arguments) and its tests |
| `worker.blood` | The job: decode, upscale, encode, join; tool downloads |
| `gui.blood` | The window |
| `install.blood` | Move to Program Files |
| `updater.blood` | In-app update |
| `main.blood` | Command line |

Build with `blood build` (Blood 0.0.26), test with `blood test`. CI builds Windows, Linux and macOS programs into `dist/`. Windows support in Blood and in its `ui` package is experimental.

License: MIT, see [LICENSE](LICENSE).
