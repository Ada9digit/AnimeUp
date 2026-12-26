# AnimeUp

Upscales anime video with Real-ESRGAN (ncnn-vulkan) and FFmpeg. Written in [Blood](https://github.com/anomalyco/blood) (the earlier Rust version is in this repository's history, last at commit 181bf18).

- `animeup` with no arguments opens the window: paste a video path, pick x2/x3/x4, press Start. The job runs in a separate process, so the window stays responsive.
- `animeup run SRC DST SCALE FFMPEG NCNN_DIR WORK [MODEL ENC JOBS GPU TILE]` runs one job from the command line; progress is written to `WORK/progress.txt`.
- `animeup name FILE [OUTDIR] [SCALE]` and `animeup probe FILE [FFMPEG]` print the output name and the video info.

Needs `ffmpeg` (next to the program or on PATH) and `ncnn/realesrgan-ncnn-vulkan` with its `models` folder (`setup.cmd` on Windows, `./setup.sh` elsewhere; `get_ffmpeg.cmd` fetches ffmpeg).

Build: `blood build` (Blood 0.0.23). Tests: `blood test`. Windows support in Blood and in its `ui` package is experimental.

Not ported yet: the in-app updater, the Rust version's folder queue and hardware-encoder picker in the window.
