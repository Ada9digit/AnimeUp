#!/bin/sh
# AnimeUp setup for Linux and macOS: downloads the Real-ESRGAN ncnn upscaler next to this script.
# ffmpeg is NOT downloaded: install it with your package manager (see the end of this script).
set -e
cd "$(dirname "$0")"
OS=$(uname -s)
case "$OS" in
  Linux)  ZIP=realesrgan-ncnn-vulkan-20220424-ubuntu.zip ;;
  Darwin) ZIP=realesrgan-ncnn-vulkan-20220424-macos.zip ;;
  *) echo "Unsupported system: $OS"; exit 1 ;;
esac
if [ -x ncnn/realesrgan-ncnn-vulkan ] || [ -x ./realesrgan-ncnn-vulkan ]; then
  echo "[1/2] Upscaler already present."
else
  echo "[1/2] Downloading Real-ESRGAN ncnn Vulkan 20220424 ($ZIP)..."
  curl -L -f -o _ncnn.zip "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/$ZIP"
  rm -rf _ncnn && mkdir _ncnn && unzip -q _ncnn.zip -d _ncnn
  BIN=$(find _ncnn -name realesrgan-ncnn-vulkan -type f | head -n 1)
  [ -n "$BIN" ] || { echo "realesrgan-ncnn-vulkan not found in the zip"; exit 1; }
  mkdir -p ncnn && cp -R "$(dirname "$BIN")"/. ncnn/
  chmod +x ncnn/realesrgan-ncnn-vulkan
  [ "$OS" = Darwin ] && xattr -dr com.apple.quarantine ncnn 2>/dev/null || true
  rm -rf _ncnn _ncnn.zip
  echo "Upscaler installed in $(pwd)/ncnn"
fi
echo
echo "[2/2] FFmpeg (needs libx264; use a full build):"
if command -v ffmpeg >/dev/null 2>&1 && ffmpeg -hide_banner -encoders 2>/dev/null | grep -q libx264; then
  echo "ffmpeg with libx264 found: $(command -v ffmpeg)"
else
  if [ "$OS" = Darwin ]; then echo "  Install it with:  brew install ffmpeg"
  else echo "  Install it with:  sudo apt install ffmpeg   (Debian/Ubuntu)   or   sudo dnf install ffmpeg"
       echo "  The upscaler also needs Vulkan drivers:  sudo apt install libvulkan1 mesa-vulkan-drivers"; fi
fi
echo
echo "Done. Start ./animeup"
