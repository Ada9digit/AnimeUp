@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title AnimeUp - install tools and build
echo ============================================================
echo  AnimeUp: installs the build tools (once), then builds animeup.exe
echo  Needs: Windows 10/11, internet. Downloads several GB the first time
echo  (Visual Studio Build Tools C++ part + Rust). Takes 10-30 minutes.
echo  A Windows permission (UAC) window may ask for approval: click Yes.
echo ============================================================
echo.
pause

rem ---------- 1. Visual Studio Build Tools (C++ linker) ----------
set "VSW=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSPATH="
if exist "%VSW%" (
  for /f "usebackq delims=" %%i in (`"%VSW%" -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSPATH=%%i"
)
if defined VSPATH (
  echo [1/3] C++ build tools already installed: %VSPATH%
) else (
  echo [1/3] Installing Visual Studio Build Tools - C++ workload...
  where winget >nul 2>nul
  if errorlevel 1 (
    echo winget was not found. Install "App Installer" from the Microsoft Store, or download
    echo "Build Tools for Visual Studio" from https://visualstudio.microsoft.com/downloads/
    echo and tick "Desktop development with C++". Then run this file again.
    pause & exit /b 1
  )
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  if errorlevel 1 (
    echo.
    echo The Build Tools installer reported a problem. If it asked for a restart, restart Windows
    echo and run this file again. Otherwise install "Desktop development with C++" by hand from
    echo https://visualstudio.microsoft.com/downloads/  ^(Build Tools for Visual Studio^).
    pause & exit /b 1
  )
)

rem ---------- 2. Rust ----------
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 (
  echo [2/3] Installing Rust...
  curl.exe -L -f -o "%TEMP%\rustup-init.exe" https://win.rustup.rs/x86_64
  if errorlevel 1 (
    echo Download failed. Check your internet connection, or install Rust from https://rustup.rs
    pause & exit /b 1
  )
  "%TEMP%\rustup-init.exe" -y --default-toolchain stable --profile minimal
  if errorlevel 1 (
    echo Rust installer failed.
    pause & exit /b 1
  )
  set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
) else (
  echo [2/3] Rust already installed.
)

rem ---------- 3. Build ----------
echo [3/3] Building animeup.exe ^(first build downloads libraries and takes a few minutes^)...
cargo build --release
if errorlevel 1 (
  echo.
  echo Build failed. Copy the red error text above and send it to me.
  pause & exit /b 1
)
copy /Y "target\release\animeup.exe" "animeup.exe" >nul
echo.
echo ============================================================
echo  Done: %CD%\animeup.exe
echo  Put animeup.exe in your AnimeUp folder, next to the "ncnn" folder
echo  (from the earlier AnimeUp_Windows.zip), replacing the old animeup.exe.
echo  ffmpeg: run get_ffmpeg.cmd once if you have not yet.
echo ============================================================
pause
