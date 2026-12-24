# AnimeUp

AnimeUp: anime video upscaler for Windows (360p → 1080p). Rust GUI and batch front end for Real-ESRGAN-ncnn-vulkan and ffmpeg.

## Install (Windows, Command Prompt)

Open **Command Prompt** (Win+R, type `cmd`) and paste this whole line. It makes an `AnimeUp` folder, downloads `animeup.exe` and the helper scripts, then downloads the upscaler and FFmpeg:

```
mkdir %USERPROFILE%\AnimeUp & cd /d %USERPROFILE%\AnimeUp & curl.exe -L -O https://raw.githubusercontent.com/Ada9digit/animeup/main/dist/animeup.exe -O https://raw.githubusercontent.com/Ada9digit/animeup/main/setup.cmd -O https://raw.githubusercontent.com/Ada9digit/animeup/main/get_ffmpeg.cmd & setup.cmd
```

Then double-click `animeup.exe` in `%USERPROFILE%\AnimeUp`. Needs Windows 10/11 and a GPU with Vulkan. Already have the Real-ESRGAN ncnn files? Put `animeup.exe` in that same folder; setup is not needed for the upscaler.

## Build yourself

- Build: push to GitHub, then download the `animeup-windows` artifact from the Actions tab (or run `install-and-build.cmd` on Windows).
- Usage and options: see `README.txt`.

## Credits

AnimeUp only calls these tools; it does not include their source.

- [xinntao/Real-ESRGAN-ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan) (upscaler executable) and [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) (models, `realesr-animevideov3`)
- [ffmpeg](https://ffmpeg.org/) (video decode/encode)

If you redistribute their executables or models, include their license files.
