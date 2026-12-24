@echo off
setlocal
cd /d "%~dp0"
rem Only a ffmpeg.exe in THIS folder counts, and only if it has the libx264 encoder.
rem (An ffmpeg elsewhere on the PC is often a build without libx264, so it is not trusted.)
if not exist ffmpeg.exe goto get
ffmpeg.exe -hide_banner -encoders 2>nul | findstr /c:"libx264" >nul
if not errorlevel 1 goto have
echo The ffmpeg.exe in this folder has no libx264 encoder; replacing it.
del /f /q ffmpeg.exe
:get
echo Downloading FFmpeg (about 100 MB, once)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $ProgressPreference='SilentlyContinue'; Invoke-WebRequest 'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip' -OutFile _ff.zip; Expand-Archive _ff.zip -DestinationPath _ff -Force; $f=Get-ChildItem _ff -Recurse -Filter ffmpeg.exe | Select-Object -First 1; if(-not $f){throw 'ffmpeg.exe not found in the zip'}; Copy-Item $f.FullName .\ffmpeg.exe; Remove-Item _ff.zip,_ff -Recurse -Force"
if errorlevel 1 (
  echo.
  echo Download failed. Download an FFmpeg "gpl" build for Windows yourself
  echo and copy ffmpeg.exe next to animeup.exe.
  pause
  exit /b 1
)
echo FFmpeg installed: %~dp0ffmpeg.exe
goto end
:have
echo FFmpeg with libx264 is already here; nothing to do.
:end
if /i not "%~1"=="nopause" pause
