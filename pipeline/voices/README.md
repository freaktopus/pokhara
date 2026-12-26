# Voices

## The street

`characters.py` speaks every voice in the game with **Eka**, Ampixa's Nepali TTS (Hugging Face
[`ampixa/audio8-nepali`](https://huggingface.co/ampixa/audio8-nepali), Audio8 Community License), into
`public/voices/<id>.mp3`: 32 kbps mono, speech at −20 dBFS, peaks under −1.5 dBFS (`render.py` holds the sound tools).

[`content/voices.json`](../../content/voices.json) holds what shopkeepers and passers-by say (spec S10), by role.
[`content/characters.json`](../../content/characters.json) holds the city's named people: where they stand, how they talk
and their lines, with a tag for what sets each one off. Each `voice`, a character's or a role's, is Eka's own sample voice with its `pitch` and `size` moved apart and its `length` (slower above 1), so nobody's voice is
copied. The script keeps a line only if two recognisers understand it, it sounds clean, and it is the same person as the
rest; anything else is reported as DROP. Mark such a line `"silent": true`: a character with no voiced line speaks in
words only, and one with a voice never uses a silent line. A `…` is a beat of silence. The page plays them with
`voices.speak(character, tag)` (`src/core/voices.ts`).

```sh
cd ~/.cache/saptara-voices && uv venv --python 3.12 eka/venv
VIRTUAL_ENV=$PWD/eka/venv uv pip install onnxruntime==1.23.2 "numpy<2.5" soundfile scipy tokenizers sherpa-onnx pyworld "setuptools<81"
hf download ampixa/audio8-nepali --include "onnx-v9/*" --include "runtime/*" --include "voices/*" --include "examples/*" --local-dir eka/model
curl -L --create-dirs -o speaker/campp.onnx https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/wespeaker_en_voxceleb_CAM++.onnx
curl -L --create-dirs -o mos/sig_bak_ovr.onnx https://github.com/microsoft/DNS-Challenge/raw/master/DNSMOS/DNSMOS/sig_bak_ovr.onnx
eka/venv/bin/python pipeline/voices/characters.py --who maya   # or a role such as tea; from the repo root; about 15 s a take, 2.5 GB of memory
```

## The host

[`content/host.json`](../../content/host.json) holds what the host says: the welcome after Play, the map of Nepal and the
ride's big moments (`src/core/host.ts`). Render it like the rest, with `--who host`. It is Eka's sample voice
untouched, at its full 44.1 kHz and 96 kbps.

## Adding a line

Add it to `content/voices.json` with a new id and a `who` from `voices`, render it with `--who` and `--only`, and commit both files.
Keep lines short, friendly, fit for all ages, and free of brands. If the recogniser keeps mishearing a word, try
another common spelling.
