# AnimeUp

AnimeUp: anime video upscaler for Windows, Linux and macOS (360p → 1080p). Rust GUI and batch front end for Real-ESRGAN-ncnn-vulkan and ffmpeg.

![AnimeUp window](docs/ui.png)

*The window on Linux. Pick videos, choose 2x, 3x or 4x (360p x3 = 1080p), choose a model and encoder, press Start.*

## Example: 360p to 1080p

![360p vs 1080p, same frame](docs/compare.gif)

*One frame of a 360x640 clip, upscaled 3x to 1080x1920 with AnimeUp (AnimeVideo v3). Left of the line: the 360p original, enlarged without smoothing. Right: the result. Video version (10 s, the line sweeps across the whole clip): [docs/compare.mp4](docs/compare.mp4). For a draggable slider, download `docs/compare-slider.html` and open it in a browser.*

## Install (Windows, Command Prompt)

Open **Command Prompt** (Win+R, type `cmd`) and paste this whole line. It makes an `AnimeUp` folder, downloads `animeup.exe` and the helper scripts, then downloads the upscaler and FFmpeg:

```
mkdir %USERPROFILE%\AnimeUp & cd /d %USERPROFILE%\AnimeUp & curl.exe -L -O https://raw.githubusercontent.com/Ada9digit/animeup/main/dist/animeup.exe -O https://raw.githubusercontent.com/Ada9digit/animeup/main/setup.cmd -O https://raw.githubusercontent.com/Ada9digit/animeup/main/get_ffmpeg.cmd & setup.cmd
```

Then double-click `animeup.exe` in `%USERPROFILE%\AnimeUp`. Needs Windows 10/11 and a GPU with Vulkan. Already have the Real-ESRGAN ncnn files? Put `animeup.exe` in that same folder; setup is not needed for the upscaler.

### Linux / macOS

```
mkdir -p ~/AnimeUp && cd ~/AnimeUp
B=https://raw.githubusercontent.com/Ada9digit/animeup/main
curl -L -O $B/dist/animeup-linux-x86_64 -O $B/setup.sh   # macOS (Apple Silicon): animeup-macos-arm64
chmod +x animeup-* setup.sh && ./setup.sh && ./animeup-*
```

`setup.sh` downloads the upscaler; install ffmpeg yourself (`brew install ffmpeg` or `sudo apt install ffmpeg`). On Linux the upscaler needs Vulkan drivers. macOS may ask you to allow the downloaded app in System Settings > Privacy & Security.

Status: built on all three systems by CI. Only the Windows version has been run by a person so far; Linux and macOS are untested on real machines.

## Check version and update

- **Version:** the window shows `AnimeUp <version> (<build>)` at the bottom right; `animeup --version` prints the same. The build is the first 7 characters of the commit CI built it from.
- **Check version and update now:** the button at the bottom right asks GitHub whether a newer build is published. If there is one it installs it right away (while a job runs it shows **Install update** instead, to click when the jobs are done). It downloads the build, checks its SHA-256 against the published checksum, swaps the program file and offers **Restart now**. It only checks when you click. Install is blocked while a job is running. Needs `curl` (built into Windows 10/11 and macOS; install it on Linux if missing) and a program folder you can write to. Builds are not code-signed, so you trust this repository as the source.
- **Update by hand:** run the install command again (Windows: the Command Prompt line; Linux/macOS: the `curl` lines) or replace `animeup.exe` by hand. The upscaler (`ncnn`), ffmpeg and your settings (`animeup.cfg`) stay.

## Build yourself

- Build: push to GitHub, then download the `animeup-windows` artifact from the Actions tab (or run `install-and-build.cmd` on Windows).
- Usage and options: see `README.txt`.

## Credits

AnimeUp only calls these tools; it does not include their source.

- [xinntao/Real-ESRGAN-ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan) (upscaler executable) and [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) (models, `realesr-animevideov3`)
- [ffmpeg](https://ffmpeg.org/) (video decode/encode)

If you redistribute their executables or models, include their license files.
