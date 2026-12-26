@echo off
setlocal
cd /d "%~dp0"
title AnimeUp installer
echo AnimeUp installer: downloads the latest animeup.exe, checks its SHA-256, then runs setup.cmd (upscaler and FFmpeg).
echo.
set "BASE=https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/dist/"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $ProgressPreference='SilentlyContinue'; $b=$env:BASE; $info=(Invoke-WebRequest ($b+'animeup.exe.info') -UseBasicParsing).Content; $want=([regex]::Match($info,'sha256=([0-9a-fA-F]{64})')).Groups[1].Value.ToLower(); if(-not $want){throw 'The published update information is not in the expected format.'}; Invoke-WebRequest ($b+'animeup.exe') -OutFile animeup.exe.new -UseBasicParsing; $got=(Get-FileHash animeup.exe.new -Algorithm SHA256).Hash.ToLower(); if($got -ne $want){Remove-Item animeup.exe.new; throw 'Checksum mismatch, nothing was installed.'}; Move-Item -Force animeup.exe.new animeup.exe"
if errorlevel 1 (
  echo.
  echo Download failed. Get animeup.exe from https://github.com/Ada9digit/AnimeUp/tree/main/dist
  pause
  exit /b 1
)
echo animeup.exe installed in %~dp0
echo.
if not exist setup.cmd (
  powershell -NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest 'https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/setup.cmd' -OutFile setup.cmd -UseBasicParsing; Invoke-WebRequest 'https://raw.githubusercontent.com/Ada9digit/AnimeUp/main/get_ffmpeg.cmd' -OutFile get_ffmpeg.cmd -UseBasicParsing"
)
call "%~dp0setup.cmd"
