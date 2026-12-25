#!/bin/sh
# The first page's film, from clips recorded in the game (1080p, 30 fps): sh pipeline/brand/build-film.sh <folder of clips>
# Two files: AV1, and H.264 for browsers without it. Needs ffmpeg with libsvtav1 and libx264.
set -e
C=$1; O=$(cd "$(dirname "$0")/../.." && pwd)/public/landing; T=$(mktemp -d)
# The recordings are full range; hardware decoders in browsers want ordinary BT.709 video.
n="setpts=PTS-STARTPTS,fps=30,scale=in_range=full:out_range=tv:in_color_matrix=bt601:out_color_matrix=bt709,format=yuv420p,settb=1/30"
tags="-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709"
ffmpeg -v error -y -t 6.4 -i "$C/boat.mp4" -t 6.5 -i "$C/island.mp4" -t 6.5 -i "$C/glide.mp4" -t 5.4 -i "$C/street.mp4" -ss 4 -t 6.5 -i "$C/last.mp4" -t 1 -i "$C/boat.mp4" -filter_complex "[0]${n}[a];[1]${n}[b];[2]${n}[c];[3]${n}[d];[4]${n}[e];[5]${n}[f];[a][b]xfade=duration=1:offset=5.4[ab];[ab][c]xfade=duration=1:offset=10.9[abc];[abc][d]xfade=duration=1:offset=16.4[abcd];[abcd][e]xfade=duration=1:offset=20.8[all];[all][f]xfade=duration=0.9:offset=26.3,trim=start=1,setpts=PTS-STARTPTS,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709[v]" \
  -map "[v]" -an -c:v libx264 -preset ultrafast -qp 8 "$T/master.mp4"
ffmpeg -v error -y -i "$T/master.mp4" -c:v libsvtav1 -preset 7 -crf ${AV1:-42} -g 150 -pix_fmt yuv420p10le $tags -movflags +faststart "$O/pokhara-av1.mp4" 2>/dev/null &
ffmpeg -v error -y -i "$T/master.mp4" -c:v libx264 -preset medium -crf ${H264:-28} -maxrate 6M -bufsize 12M -g 150 -pix_fmt yuv420p $tags -movflags +faststart "$O/pokhara-h264.mp4" &
wait
ffmpeg -v error -y -i "$T/master.mp4" -frames:v 1 -quality 90 "$O/pokhara.webp"
rm -r "$T"; ls -l "$O"/pokhara-av1.mp4 "$O"/pokhara-h264.mp4 "$O"/pokhara.webp
