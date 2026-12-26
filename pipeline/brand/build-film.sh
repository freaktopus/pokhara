#!/bin/sh
# The first page's film, song and pictures, from the 86-second film of the game, wide and upright (1080p, 30 fps):
#   sh pipeline/brand/build-film.sh <wide.mp4> <upright.mp4>
# The film loops without a cut: its last second melts into its first (from 1.8 s on, just before the letters rise).
# AV1, and H.264 for browsers without it. Needs ffmpeg with libsvtav1 and libx264.
set -e
O=$(cd "$(dirname "$0")/../.." && pwd)/public; T=$(mktemp -d)
# The recordings are full range; hardware decoders in browsers want ordinary BT.709 video.
film() { # <source> <name> <size>
  c="settb=1/30,setpts=PTS-STARTPTS"
  ffmpeg -v error -y -i "$1" -filter_complex "[0:v]split[a][b];[a]trim=1.8:83.8,$c[a1];[b]trim=0.8:1.8,$c[b1];[a1][b1]xfade=duration=1:offset=81,scale=$3:flags=lanczos:in_range=full:out_range=tv:in_color_matrix=bt601:out_color_matrix=bt709,format=yuv420p10le,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709[v]" -map "[v]" -an -c:v libx264 -preset ultrafast -qp 6 "$T/$2.mkv"
  tags="-color_range tv -colorspace bt709 -color_primaries bt709 -color_trc bt709 -movflags +faststart"
  ffmpeg -v error -y -i "$T/$2.mkv" -c:v libsvtav1 -preset 6 -crf 38 -g 150 -pix_fmt yuv420p10le $tags "$O/landing/$2-av1.mp4" 2>/dev/null
  ffmpeg -v error -y -i "$T/$2.mkv" -c:v libx264 -preset medium -crf 26 -maxrate 5M -bufsize 10M -g 150 -pix_fmt yuv420p $tags "$O/landing/$2-h264.mp4"
  ffmpeg -v error -y -i "$T/$2.mkv" -frames:v 1 -quality 86 "$O/landing/$2-dawn.webp"                 # what the film starts from
  ffmpeg -v error -y -ss 5 -i "$T/$2.mkv" -frames:v 1 -quality 90 "$O/landing/$2-title.webp"            # where nothing moves
}
# The song streams while the game downloads: its index in front (an .ogg is asked for its end first, and stalls), no silence before it.
ffmpeg -v error -y -ss 1.05 -i "$1" -vn -c:a aac -b:a 128k -movflags +faststart -map_metadata -1 "$O/audio/pokhara-song.m4a"
film "$1" film 1920:1080
ffmpeg -v error -y -ss 14 -i "$O/landing/film-h264.mp4" -frames:v 1 -quality 86 "$O/landing/film-lake.webp" # behind the game as it loads
film "$2" film-tall 1080:1920 # its letters 760 px wide, so that the slimmest phones show them all
rm -r "$T"; ls -l "$O"/landing/film* "$O"/audio/pokhara-song.m4a; echo DONE
