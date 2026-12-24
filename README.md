# AnimeUp

AnimeUp: anime video upscaler for Windows (360p → 1080p). Rust GUI and batch front end for Real-ESRGAN-ncnn-vulkan and ffmpeg.

- Build: push to GitHub, then download the `animeup-windows` artifact from the Actions tab (or run `install-and-build.cmd` on Windows).
- Usage and options: see `README.txt`.

## Credits

AnimeUp only calls these tools; it does not include their source.

- [xinntao/Real-ESRGAN-ncnn-vulkan](https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan) (upscaler executable) and [xinntao/Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) (models, `realesr-animevideov3`)
- [ffmpeg](https://ffmpeg.org/) (video decode/encode)

If you redistribute their executables or models, include their license files.
