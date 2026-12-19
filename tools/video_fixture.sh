#!/bin/bash
# The video decoder's fixture (TRS50; tests/video_decoder.rs): a clip of our own, generated, never a third party's,
# and ffmpeg's decode of it, which the port's decoder is held to.
#
#   testsrc2_320x192.mp4   ffmpeg's `testsrc2` pattern, 320x192 at 24 fps for 3 s (72 frames), H.264 High with
#                          two B-frames (so presentation order differs from decode order), 4:2:0, tagged BT.709
#                          limited range. Generated, so redistributable with the fork (MIT).
#   frame31_{y,u,v}.png    ffmpeg's decode of frame 31 (pts 31/24 s, a B-frame), each plane as an 8-bit grey PNG.
#   frames.txt             one line per frame in presentation order (frame n shows from n/24 s): n and FNV-1a 64
#                          of its Y, U and V planes (I420 order, no padding).
#
# Needs ffmpeg with libx264 (8.x used for the committed bytes) and python3. Regenerating changes the bytes only if
# ffmpeg's encoder does; the decode side of the test is H.264's bit-exact decode, so any conforming decoder matches.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/../tests/fixtures/video"
mkdir -p "$out"
cd "$out"
ffmpeg -hide_banner -v error -y -f lavfi -i testsrc2=size=320x192:rate=24 -t 3 \
  -c:v libx264 -preset veryslow -crf 26 -profile:v high -pix_fmt yuv420p -g 24 -bf 2 \
  -color_primaries bt709 -color_trc bt709 -colorspace bt709 -color_range tv \
  -movflags +faststart -map_metadata -1 -fflags +bitexact -flags:v +bitexact testsrc2_320x192.mp4
sel='select=eq(n\,31)'
for p in y u v; do
  ffmpeg -hide_banner -v error -y -i testsrc2_320x192.mp4 -vf "$sel,extractplanes=$p" -frames:v 1 frame31_$p.png
done
ffmpeg -hide_banner -v error -y -i testsrc2_320x192.mp4 -f rawvideo -pix_fmt yuv420p "$out/frames.i420"
python3 - "$out/frames.i420" > frames.txt <<'PY'
import sys
data = open(sys.argv[1], "rb").read()
size = 320 * 192 * 3 // 2
assert len(data) % size == 0
for i in range(len(data) // size):
    h = 0xcbf29ce484222325
    for b in data[i * size:(i + 1) * size]:
        h = ((h ^ b) * 0x100000001b3) & 0xffffffffffffffff
    print(i, format(h, "016x"))
PY
rm -f "$out/frames.i420"
ls -la "$out"
