#!/bin/sh
# The landing page's flute: four takes by one player in one key, with rests between and a little room round them.
# sh pipeline/audio/build-bansuri.sh   (needs curl and ffmpeg with libopus)
set -e
cd "$(dirname "$0")/../.." && tmp=$(mktemp -d)
for id in 490810 490819 490817 490820; do curl -sfo "$tmp/$id.mp3" "https://cdn.freesound.org/previews/490/${id}_10350281-hq.mp3"; done
take() { echo "[$1]aformat=sample_rates=48000:channel_layouts=mono,silenceremove=start_periods=1:start_threshold=-45dB,loudnorm=I=-22:TP=-3:LRA=9,aresample=48000,afade=t=in:d=0.15,adelay=200,apad=pad_dur=$2[p$1]"; }
ffmpeg -v error -y -i "$tmp/490810.mp3" -i "$tmp/490819.mp3" -i "$tmp/490817.mp3" -i "$tmp/490820.mp3" -filter_complex \
  "$(take 0 4);$(take 1 5);$(take 2 4.5);$(take 3 6);[p0][p1][p2][p3]concat=n=4:v=0:a=1,highshelf=f=4500:g=-4,highpass=f=120,aecho=0.9:0.35:90|170|290|430:0.28|0.2|0.14|0.09,volume=9dB" \
  -ac 1 -c:a libopus -b:a 64k -map_metadata -1 public/audio/bansuri.ogg
rm -r "$tmp"
