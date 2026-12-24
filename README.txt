AnimeUp - local anime video upscaler (Rust front end for Real-ESRGAN ncnn-Vulkan + FFmpeg)
No Python needed.

BUILDING animeup.exe YOURSELF (no Rust installed yet)
   Double-click install-and-build.cmd. It installs Visual Studio Build Tools (C++) and Rust once, then builds animeup.exe.

FIRST TIME: double-click setup.cmd (gets the upscaler + FFmpeg). Details are in README.md.

START (window)
 1. Double-click get_ffmpeg.cmd once (downloads ffmpeg.exe next to animeup.exe). Skip it if ffmpeg is on your PATH.
 2. Double-click animeup.exe. A normal window opens (no browser). Drop videos or folders onto it, or use Add videos / Add folder.
 3. Choose scale and model (360p x3 = 1080p), press Start. Videos are upscaled one after another; a failed one does not stop the rest.
 4. Results are saved as <name>_AI_<scale>x.mp4 next to each video (or in the folder you choose). Existing files are never overwritten.
    Folders are searched fully; files already named *_AI_2x etc. are skipped so results are not upscaled again.
 The old browser page is still available:  animeup --web

BATCH FROM THE COMMAND LINE
   animeup --batch D:\anime\ep01.mkv D:\anime\season2 -r -s 3 -o D:\out
   (files and/or folders; -r searches folders fully; -o output folder)

START (old text, browser page)
 1. Double-click get_ffmpeg.cmd once (downloads ffmpeg.exe next to animeup.exe). Skip it if ffmpeg is on your PATH.
 2. Double-click animeup.exe. A page opens in your browser (127.0.0.1 only, random token, nothing is uploaded).
    Keep the console window open while working. Quit button or closing the window stops it.
 3. Pick a video, choose scale and model, press Start.

COMMAND LINE
   animeup video.mkv [output.mp4] -s 2 -m v3 -j 2:2:2 -g auto -t 0 -e x264
   (animeup --help)

WHAT CHANGED VS THE PYTHON VERSION
 - Variable-frame-rate videos keep their timing (no audio drift).
 - Unicode file names go through FFmpeg, not OpenCV.
 - Upscaled frames are decoded on up to 3 threads; batch size adapts to resolution.
 - Optional hardware encoder (NVENC / Quick Sync / AMF) if your FFmpeg build has it.
 - Cancel is a normal message, not an error dialog.

TROUBLESHOOTING
 - ffmpeg not found: AnimeUp now searches your drives automatically (up to ~90 s, saved to animeup.cfg). Otherwise the page shows a box where you can paste the path to ffmpeg.exe (saved in animeup.cfg next to animeup.exe).
   AnimeUp already looks in PATH (also the registry PATH), winget, Chocolatey, Scoop, C:\ffmpeg\bin and the old Python .venv.
   To find it yourself, run  where ffmpeg  in a Command Prompt.
 - Failure logs are copied to the log_error folder next to animeup.exe.
 - First run can take minutes while Vulkan compiles shaders.
 - Subtitles and chapters are not copied; all audio tracks are.
 - Needs a Vulkan-capable GPU driver (NVIDIA / AMD / Intel).

The ncnn folder is the unmodified upstream build (realesrgan-ncnn-vulkan 20220424, Real-ESRGAN by xinntao, BSD-3-Clause).
