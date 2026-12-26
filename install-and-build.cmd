@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title AnimeUp - install tools and build
echo ============================================================
echo  AnimeUp: installs the build tools (once), then builds animeup.exe
echo  Needs: Windows 10/11, internet. Downloads several GB the first time
echo  (Visual Studio Build Tools C++ part + LLVM + Blood). Takes 10-30 minutes.
echo  A Windows permission (UAC) window may ask for approval: click Yes.
echo ============================================================
echo.
pause

rem ---------- 1. Visual Studio Build Tools (C++ linker, Windows SDK) ----------
set "VSW=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSPATH="
if exist "%VSW%" (
  for /f "usebackq delims=" %%i in (`"%VSW%" -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSPATH=%%i"
)
if defined VSPATH (
  echo [1/4] C++ build tools already installed: %VSPATH%
) else (
  echo [1/4] Installing Visual Studio Build Tools - C++ workload...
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

rem ---------- 2. LLVM (clang and lld-link, needed by Blood) ----------
set "PATH=%ProgramFiles%\LLVM\bin;%PATH%"
where clang >nul 2>nul
if errorlevel 1 (
  echo [2/4] Installing LLVM...
  winget install --id LLVM.LLVM -e --accept-package-agreements --accept-source-agreements
  if errorlevel 1 (
    echo LLVM install failed. Install it from https://github.com/llvm/llvm-project/releases and run this file again.
    pause & exit /b 1
  )
  set "PATH=%ProgramFiles%\LLVM\bin;%PATH%"
) else (
  echo [2/4] LLVM already installed.
)

rem ---------- 3. Blood 0.0.23 ----------
set "PATH=%LOCALAPPDATA%\Programs\Blood\bin;%PATH%"
where blood >nul 2>nul
if errorlevel 1 (
  echo [3/4] Installing Blood 0.0.23...
  powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest 'https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.ps1' -OutFile '%TEMP%\blood-install.ps1'; & '%TEMP%\blood-install.ps1' -Version 0.0.23"
  if errorlevel 1 (
    echo Blood installer failed. See https://github.com/anomalyco/blood and run this file again.
    pause & exit /b 1
  )
  set "PATH=%LOCALAPPDATA%\Programs\Blood\bin;%PATH%"
) else (
  echo [3/4] Blood already installed.
)

rem ---------- 4. Build ----------
echo [4/4] Building animeup.exe...
if not exist package.blood (
  echo package.blood not found here. Unzip the whole archive first ^(do not run this from inside the zip^).
  pause & exit /b 1
)
call blood pkg fetch
if errorlevel 1 ( echo Fetching Blood packages failed. & pause & exit /b 1 )
call blood build
if errorlevel 1 (
  echo.
  echo The build failed. Open a NEW Command Prompt ^(so the new PATH is used^) and run this file again.
  pause & exit /b 1
)
echo.
echo Built animeup.exe in %CD%
echo Next: run setup.cmd to get the upscaler and FFmpeg, then start animeup.exe.
pause
