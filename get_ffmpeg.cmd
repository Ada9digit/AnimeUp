@echo off
setlocal
cd /d "%~dp0"
if exist ffmpeg.exe (echo ffmpeg.exe is already here. & pause & exit /b 0)
where ffmpeg >nul 2>nul
if not errorlevel 1 (echo ffmpeg is already on your PATH; nothing to do. & pause & exit /b 0)
echo Downloading FFmpeg (about 100 MB, once)...
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $ProgressPreference='SilentlyContinue'; Invoke-WebRequest 'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip' -OutFile _ff.zip; Expand-Archive _ff.zip -DestinationPath _ff -Force; $f=Get-ChildItem _ff -Recurse -Filter ffmpeg.exe | Select-Object -First 1; if(-not $f){throw 'ffmpeg.exe not found in the zip'}; Copy-Item $f.FullName .\ffmpeg.exe; Remove-Item _ff.zip,_ff -Recurse -Force"
if errorlevel 1 (
  echo.
  echo Download failed. Download an FFmpeg "essentials" or "gpl" build for Windows yourself
  echo and copy ffmpeg.exe next to animeup.exe.
  pause & exit /b 1
)
echo FFmpeg installed: %~dp0ffmpeg.exe
pause
