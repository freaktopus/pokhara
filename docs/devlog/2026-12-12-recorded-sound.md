# 2026-12-12: Listening to the street

The motorbike now idles on seven seconds of uneven exhaust pulses. Four rev ranges carry it up through the gears; releasing the throttle brings in a separate recording of the engine winding down. The car has its own coast layer and open-window road wash. The plane combines cockpit power settings and the blade beat of an outdoor flyby with wind.

Traffic follows through-roads and waves follow the mapped shore. Footsteps track walking and running stride. Boat mode uses two close lake splashes, timed and panned as strokes. A live radio broadcast lowers engine gain by 3.1 dB; a street line lowers ambient gain by 5 dB. Chat, notifications, airport selections and ring flight use recorded madal strokes. A real coin clinks when rupees arrive.

On the map, a short street sarangi performance breaks the quiet occasionally. It isn't a full soundtrack. The best additions would be a cleared longer performance, a Lakeside street and boat session recorded locally, and a higher-rev loaded single. The street and courtyard stand-ins are from Lalitpur and Kirtipur respectively, not Pokhara. The existing spoken lines are still text-to-speech.

## Checking the mix

Run `node tests/perf/audio.mjs` with Chrome and FFmpeg. It decodes the shipped files, renders at 48 kHz in an OfflineAudioContext and measures stereo integrated loudness with FFmpeg's EBU R128 filter. Peaks are sample peaks, not true peaks. No broadcast is recorded: radio measures the remaining game mix. Speech includes a shop line at five metres. Boat is a scripted vehicle state. Landing runs advance the spot timer and overlap several controls. These are repeatable signal checks, not a listening panel.

1. The full-volume shore and horn test initially clipped at 1.024 linear. Reduced the shore gain and changed the master compressor.
2. The temple wrap jumped by −16.3 dBFS after decoding. Moving the loop bounds together inside the padding brought it to −51.4. With new engine layers, the largest change between consecutive 250 ms windows during the three sweeps was 3.8 dB.
3. A brighter-than-intended hill bed put 70% of measured power in 5–16 kHz. Recutting and shelving brought that to 51%. A different, compressed shore passage reduced the largest quarter-second change while rowing from 11.6 to 7.4 dB.
4. After adding recorded feedback, softened the landing transients and reduced pitch variation. The spread between the three landing scenes fell from 2.8 to 1.9 LUFS.

| 16-second render | LUFS | Peak dBFS |
| --- | ---: | ---: |
| mix:bike | -19.7 | -6.3 |
| mix:car | -20.6 | -8.2 |
| mix:plane | -20.8 | -7.7 |
| mix:walk | -25.6 | -10.2 |
| mix:boat | -26.1 | -4.9 |
| mix:stress | -15.3 | -2.5 |
| mix:radio | -22.5 | -8.8 |
| mix:hills | -25.8 | -14.1 |
| mix:speech | -20.7 | -5.7 |
| mix:feedback | -20.6 | -7.6 |
| mix:horn | -20.5 | -7.2 |
| landing:map | -28.4 | -15.0 |
| landing:pokhara | -29.5 | -11.0 |
| landing:kathmandu | -30.3 | -14.1 |

## Shipped recordings

See [credits](../../CREDITS.md#field-recordings) for individual source pages, licences and edits. The bank is 1,267,892 bytes. Rebuild with `node pipeline/audio/build-audio.ts` (FFmpeg with libopus); the original recordings stay in a separate ignored scratch cache. Durations include wrap pads. RMS is first-channel dBFS over the entire file; peak and wrap are worst-channel dBFS. Wrap is the sample difference across the playback boundary, not the end of the container. A dash means one-shot.

| Clip | KiB | Seconds | RMS | Peak | Wrap |
| --- | ---: | ---: | ---: | ---: | ---: |
| bell | 23.6 | 4.18 | -19.8 | -5.3 | — |
| bike-coast | 6.9 | 1.17 | -19.7 | -5.6 | -68.3 |
| bike-high | 20.6 | 3.68 | -20.2 | -6.7 | -69.0 |
| bike-horn | 5.5 | 0.80 | -16.8 | -8.9 | -49.3 |
| bike-idle | 40.7 | 7.20 | -20.0 | -3.6 | -88.9 |
| bike-low | 7.8 | 1.34 | -19.8 | -4.7 | -90.3 |
| bike-mid | 12.5 | 2.20 | -20.2 | -5.7 | -82.9 |
| bike-start | 12.4 | 2.60 | -21.6 | -3.4 | — |
| bulbul-1 | 6.1 | 1.20 | -21.5 | -6.3 | — |
| bulbul-2 | 9.3 | 1.88 | -22.8 | -6.2 | — |
| car-coast | 18.6 | 3.30 | -20.1 | -12.5 | -78.5 |
| car-high | 11.4 | 2.00 | -20.1 | -10.5 | -62.7 |
| car-horn | 3.6 | 0.54 | -16.7 | -5.5 | -67.7 |
| car-idle | 20.7 | 3.70 | -20.5 | -6.9 | -71.3 |
| car-low | 10.4 | 1.80 | -20.4 | -8.4 | -68.7 |
| car-mid | 9.8 | 1.70 | -20.4 | -11.6 | -69.0 |
| coin | 2.5 | 0.51 | -28.1 | -5.2 | — |
| crow-1 | 9.7 | 1.90 | -20.6 | -5.5 | — |
| crow-2 | 10.1 | 1.90 | -20.4 | -6.7 | — |
| cuckoo | 7.1 | 1.40 | -22.3 | -6.1 | — |
| ghantee | 36.0 | 5.30 | -19.0 | -2.9 | — |
| hills | 160.9 | 30.20 | -26.0 | -10.5 | -52.2 |
| lake | 142.4 | 20.20 | -29.4 | -2.8 | -69.6 |
| madal-dhin | 6.2 | 1.20 | -15.7 | -2.7 | — |
| madal-taang | 3.4 | 0.80 | -17.3 | -2.9 | — |
| myna | 10.2 | 2.08 | -23.7 | -6.8 | — |
| paddle-1 | 6.8 | 1.35 | -25.3 | -5.5 | — |
| paddle-2 | 6.4 | 1.28 | -25.0 | -5.0 | — |
| plane-climb | 35.2 | 6.20 | -20.5 | -4.8 | -65.5 |
| plane-cruise | 34.9 | 6.20 | -20.4 | -7.3 | -75.7 |
| plane-outside | 39.9 | 5.59 | -20.1 | -8.9 | -74.9 |
| sarangi | 89.4 | 15.10 | -16.0 | -3.5 | — |
| step-1 | 1.0 | 0.15 | -25.2 | -6.0 | — |
| step-2 | 1.2 | 0.17 | -29.9 | -5.0 | — |
| step-3 | 1.7 | 0.32 | -24.8 | -5.5 | — |
| step-4 | 1.7 | 0.33 | -29.1 | -5.1 | — |
| temple | 158.9 | 30.20 | -27.8 | -3.1 | -51.4 |
| town | 180.9 | 30.20 | -26.0 | -6.5 | -61.8 |
| tyres | 26.3 | 4.60 | -22.9 | -9.5 | -61.7 |
| wind | 45.6 | 8.20 | -20.4 | -9.0 | -85.8 |
