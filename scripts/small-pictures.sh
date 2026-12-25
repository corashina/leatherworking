#!/usr/bin/env bash
# Makes the small WebP files that the game shows from PNG files, next to them, and removes the PNG
# files. It needs the program `cwebp`.
# Usage: scripts/small-pictures.sh crates/app/pictures/new_item.png ...
set -euo pipefail
for file in "$@"; do
  cwebp -quiet -q 92 -alpha_q 100 -m 6 -sharp_yuv "$file" -o "${file%.png}.webp"
  rm "$file"
done
