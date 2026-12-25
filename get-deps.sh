#!/bin/bash
# Tai ma nguon cac thu vien ma build-deps.sh can, dung commit da chon.
# Downloads the sources that build-deps.sh needs, pinned by commit id, into the given folder.
set -euo pipefail
D=${1:?usage: get-deps.sh <folder>}; mkdir -p "$D"
get() { # name, repository, commit
  local d="$D/$1"
  [ "$(git -C "$d" rev-parse HEAD 2>/dev/null)" = "$3" ] && return
  git init -q "$d"
  for i in 1 2 3 4; do git -C "$d" fetch -q --depth 1 --filter=blob:none "https://github.com/$2" "$3" && break; [ $i = 4 ] && exit 1; sleep $((i * 5)); done
  # AMF chi can thu muc header / only the headers of AMF are needed
  [ "$1" = AMF ] && git -C "$d" sparse-checkout set --no-cone /amf/public/include/
  git -C "$d" -c advice.detachedHead=false checkout -q "$3"
  echo "$1 $3"
}
get FFmpeg FFmpeg/FFmpeg db69d06eeeab4f46da15030a80d539efb4503ca8                         # n7.1.1
get x264 mirror/x264 31e19f92f00c7003fa115047ce50978bc98c3a0d                             # stable
get dav1d videolan/dav1d 42b2b24fb8819f1ed3643aa9cf2a62f03868e3aa                         # 1.5.1
get zlib madler/zlib 51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf                             # 1.3.1
get nv-codec-headers FFmpeg/nv-codec-headers 1889e62e2d35ff7aa9baca2bceb14f053785e6f1     # n12.1.14.0
get AMF GPUOpen-LibrariesAndSDKs/AMF ba07d1b3c7c7ee0d846125cffc1d6d78a020c45a             # v1.4.35
cp "$(dirname "$0")/build-deps.sh" "$D/"
