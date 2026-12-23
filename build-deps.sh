#!/bin/bash
# Dung thu vien FFmpeg rut gon (tinh) cho linux | win
set -e
T=$1; S=$(cd $(dirname $0) && pwd); P=$S/out-$T; B=$S/build-$T; mkdir -p $P $B; J=$(nproc)
if [ $T = win ]; then H=x86_64-w64-mingw32; X=$H-; X264="--host=$H --cross-prefix=$X"; FFC="--arch=x86_64 --target-os=mingw32 --cross-prefix=$X --enable-d3d11va"; 
cat > $B/cross.txt <<EOF
[binaries]
c='$H-gcc'
cpp='$H-g++'
ar='$H-ar'
strip='$H-strip'
windres='$H-windres'
[host_machine]
system='windows'
cpu_family='x86_64'
cpu='x86_64'
endian='little'
EOF
M="--cross-file $B/cross.txt"; fi
make -C $S/nv-codec-headers PREFIX=$P install >/dev/null
mkdir -p $P/include/AMF && cp -r $S/AMF/amf/public/include/* $P/include/AMF/
[ -f $P/lib/libz.a ] || (cp -r $S/zlib $B/; cd $B/zlib; CC=${X}gcc AR=${X}ar RANLIB=${X}ranlib ./configure --static --prefix=$P >/dev/null; make -j$J libz.a >/dev/null; cp libz.a $P/lib/; cp zlib.h zconf.h $P/include/)
[ -f $P/lib/libx264.a ] || (mkdir -p $B/x264; cd $B/x264; $S/x264/configure $X264 --prefix=$P --enable-static --disable-cli --disable-opencl --enable-pic --bit-depth=8 >/dev/null; make -j$J >/dev/null; make install >/dev/null)
[ -f $P/lib/libdav1d.a ] || (cd $S/dav1d; meson setup $B/dav1d $M --prefix=$P --libdir=lib --default-library=static --buildtype=release -Denable_tools=false -Denable_tests=false >/dev/null; ninja -C $B/dav1d install >/dev/null)
mkdir -p $B/ff; cd $B/ff
export PKG_CONFIG_LIBDIR=$P/lib/pkgconfig PKG_CONFIG_PATH=$P/lib/pkgconfig
$S/FFmpeg/configure $FFC --prefix=$P --pkg-config=pkg-config --pkg-config-flags=--static --extra-cflags="-I$P/include" --extra-ldflags="-L$P/lib" \
 --enable-gpl --enable-static --disable-shared --enable-pic --disable-programs --disable-doc --disable-debug --disable-autodetect --disable-network --disable-everything --disable-avdevice --disable-postproc \
 --enable-ffnvcodec --enable-nvenc --enable-nvdec --enable-amf --enable-libx264 --enable-libdav1d --enable-zlib \
 --enable-decoder=h264,hevc,av1,libdav1d,vp9,vp8,mpeg4,mpeg2video,mjpeg,prores,ffv1,qtrle,png,rawvideo,aac,mp3,mp2,opus,vorbis,flac,alac,ac3,eac3,pcm_s16le,pcm_s24le,pcm_s32le,pcm_f32le,pcm_s16be,pcm_s24be \
 --enable-hwaccel=h264_nvdec,hevc_nvdec,av1_nvdec,vp9_nvdec,mpeg4_nvdec,h264_d3d11va,h264_d3d11va2,hevc_d3d11va,hevc_d3d11va2,av1_d3d11va,av1_d3d11va2,vp9_d3d11va,vp9_d3d11va2 \
 --enable-encoder=h264_nvenc,hevc_nvenc,av1_nvenc,h264_amf,hevc_amf,libx264,aac \
 --enable-demuxer=mov,matroska,mpegts,avi,flv,mp3,wav,aac,nut --enable-muxer=mov,mp4,matroska,nut \
 --enable-parser=h264,hevc,av1,vp9,vp8,aac,aac_latm,mpegaudio,mpeg4video,mpegvideo,opus,vorbis,flac,ac3 \
 --enable-bsf=h264_mp4toannexb,hevc_mp4toannexb,extract_extradata,dump_extradata,aac_adtstoasc,av1_frame_merge,vp9_superframe \
 --enable-protocol=file,pipe --enable-filter=atempo,abuffer,abuffersink,aresample,aformat,anull || { tail -20 ffbuild/config.log; exit 1; }
make -j$J >/dev/null 2>$B/ff.err || { grep -m5 -i error $B/ff.err; exit 1; }
make install >/dev/null; ls -la $P/lib/*.a
