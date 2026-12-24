@echo off
setlocal
cd /d "%~dp0"
title AnimeUp setup
echo AnimeUp setup: gets the upscaler (Real-ESRGAN ncnn) and FFmpeg next to animeup.exe.
echo.
if exist ncnn\realesrgan-ncnn-vulkan.exe goto ncnn_ok
if exist realesrgan-ncnn-vulkan.exe goto ncnn_ok
echo [1/2] Downloading Real-ESRGAN ncnn Vulkan, release 20220424 (about 45 MB)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $ProgressPreference='SilentlyContinue'; Invoke-WebRequest 'https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip' -OutFile _ncnn.zip; Expand-Archive _ncnn.zip -DestinationPath _ncnn -Force; $f=Get-ChildItem _ncnn -Recurse -Filter realesrgan-ncnn-vulkan.exe | Select-Object -First 1; if(-not $f){throw 'realesrgan-ncnn-vulkan.exe not found in the zip'}; New-Item -ItemType Directory -Force ncnn | Out-Null; Copy-Item (Join-Path $f.DirectoryName '*') ncnn -Recurse -Force; Remove-Item _ncnn.zip,_ncnn -Recurse -Force"
if errorlevel 1 (
  echo.
  echo Download failed. Get realesrgan-ncnn-vulkan-20220424-windows.zip from
  echo https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0
  echo and unzip it into a folder named ncnn next to animeup.exe.
  pause
  exit /b 1
)
echo Upscaler installed in %~dp0ncnn
goto ff
:ncnn_ok
echo [1/2] Upscaler already present.
:ff
echo.
echo [2/2] FFmpeg...
call "%~dp0get_ffmpeg.cmd" nopause
echo.
echo Done. Start animeup.exe.
pause
