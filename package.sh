#!/bin/bash
# Dung ban Windows va dong goi vao dist/. Can PEW_FFMPEG_WIN nhu trong README.
# Builds the Windows app and packs dist/PewHauKy-<version>-windows.zip, the name the updater looks for.
set -euo pipefail
cd "$(dirname "$0")"
T=x86_64-pc-windows-gnu
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --locked --target $T
O=dist/PewHauKy; rm -rf dist; mkdir -p $O
cp "${CARGO_TARGET_DIR:-target}/$T/release/pewhauky.exe" $O/PewHauKy.exe
# exe phai chay duoc ma khong can DLL kem theo / the exe must not need any DLL next to it
if x86_64-w64-mingw32-objdump -p $O/PewHauKy.exe | grep -iE 'DLL Name: *(lib|avcodec|avformat|avutil|x264|dav1d|zlib)'; then echo "PewHauKy.exe needs extra DLLs" >&2; exit 1; fi
# Notepad cu can BOM va xuong dong kieu Windows / BOM and Windows line ends for old Notepad
txt() { { printf '\xef\xbb\xbf'; sed -e '1s/^\xef\xbb\xbf//' -e 's/\r$//' -e 's/$/\r/' "$1"; } > "$O/$2"; }
txt guide/HUONG-DAN.txt HUONG-DAN.txt
txt guide/GUIDE.txt GUIDE.txt
txt guide/GUIDE-RU.txt GUIDE-RU.txt
txt LICENSE LICENSE.txt
txt THIRD-PARTY-LICENSES.txt THIRD-PARTY-LICENSES.txt
(cd dist && zip -qr -X "PewHauKy-$V-windows.zip" PewHauKy)
unzip -l "dist/PewHauKy-$V-windows.zip"
