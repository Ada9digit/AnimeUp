@echo off
setlocal
rem Builds animeup.exe on Windows 10/11.
rem Needs (once): 1) Rust from https://rustup.rs  2) "Build Tools for Visual Studio" with the "Desktop development with C++" workload.
cd /d "%~dp0"
echo Folder: %CD%
if not exist Cargo.toml (
  echo.
  echo Cargo.toml not found here. Unzip the whole archive first ^(do not run this from inside the zip^).
  goto :end
)
where cargo >nul 2>nul
if errorlevel 1 (
  echo.
  echo Rust is not installed ^(cargo not found^).
  echo Install it from https://rustup.rs , then close this window and run build-windows.cmd again.
  goto :end
)
where link >nul 2>nul
if errorlevel 1 (
  echo.
  echo Note: link.exe is not on PATH here. That is normal outside a Developer Command Prompt; Rust finds Visual Studio itself.
  echo If the build below says "linker link.exe not found", install "Build Tools for Visual Studio" with the C++ workload.
)
echo.
echo Building ^(first time takes several minutes, needs internet to fetch crates^)...
cargo build --release
if errorlevel 1 (
  echo.
  echo BUILD FAILED. Copy the red error lines above and send them to me.
  goto :end
)
copy /Y target\release\animeup.exe animeup.exe >nul
echo.
echo Done: %CD%\animeup.exe
echo Put animeup.exe next to the ncnn folder of your old AnimeUp, then double-click it.
:end
echo.
pause
