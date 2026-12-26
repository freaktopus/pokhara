"""Renders the named people's lines (content/characters.json) into public/voices/<id>.mp3 with Eka, Ampixa's Nepali TTS.

Everyone's voice is invented: Eka's own sample voice (OpenSLR 43, CC BY-SA 4.0) with its pitch and its size (the length
of the throat, so to say) moved apart until it is a boatman or a young singer. Nobody real is imitated, and no other
recording goes in. The person first says a few of their own lines in that voice; the best take is what all their lines
are then spoken after, so they sound like one person and nothing of the shifting is heard. Each line is spoken several
times; two Nepali recognisers write down what they hear, and two small models judge how clean it is and whether it is
still the same person. A line none of whose takes is good is reported as DROP and gets no file. Setup and commands:
pipeline/voices/README.md.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

import numpy as np
import onnxruntime as ort
import pyworld
import sherpa_onnx
import soundfile as sf
from render import RATE, ROOT, Ear, decode, encode, frames_db, tidy
from render import cer as distance
from scipy.signal import resample_poly

CACHE = Path.home() / ".cache/saptara-voices"
EKA = CACHE / "eka/model"
EARS = [Path.home() / ".local/share/teldate" / n for n in ("ratna", "kura")]
SAMPLE = "slr43-0546"
# Clear: one recogniser hears it (almost) letter for letter, and the other doesn't hear something else altogether.
CLEAR, HEARD = 0.1, 0.4
CLEAN = 3.0  # DNSMOS signal quality; the human sample itself scores 3.5
SAME_PERSON = 0.45  # cosine to the person's own reference; two takes of one speaker are around 0.6, two people under 0.4
RARE = ("win", "lose", "land", "game")  # said least: rendered last
# Spelled differently, said the same: vowel length, nasal marks, silent vowels, the three s-sounds, b and v.
SAME = (("ी", "ि"), ("ू", "ु"), ("ई", "इ"), ("ऊ", "उ"), ("ँ", ""), ("ं", ""), ("श", "स"), ("ष", "स"), ("व", "ब"), ("ङ्", ""), ("ञ्", ""),
        ("ण", "न"), ("ढ", "ड"), ("्", ""), ("\u200d", ""), ("ौँ", "ौ"))


def sound(text: str) -> str:
    text = re.sub(r"[\s।!?,.…\-]", "", text)
    for a, b in SAME:
        text = text.replace(a, b)
    return text


def person(voice: dict, out: Path, name: str, register) -> None:
    """The reference Eka is prompted with: the sample voice at another pitch, size and pace."""
    text = json.loads((EKA / "voices" / SAMPLE / "meta.json").read_text(encoding="utf-8"))["reference_text"]
    x, sr = sf.read(EKA / "voices" / SAMPLE / f"{SAMPLE}.wav", dtype="float64", always_2d=True)
    x = x.mean(axis=1)
    out.mkdir(parents=True, exist_ok=True)
    if voice["pitch"] == voice["size"] == voice["length"] == 1:  # the sample voice itself, untouched
        sf.write(out / f"{name}.wav", x, sr)
        return register(EKA / "onnx-v9", out / f"{name}.wav", text, out, name)
    f0, t = pyworld.harvest(x, sr, f0_floor=90, f0_ceil=450)
    shape, breath = pyworld.cheaptrick(x, f0, t, sr), pyworld.d4c(x, f0, t, sr)
    bins = np.arange(shape.shape[1])
    resize = lambda a: np.exp(np.stack([np.interp(bins / voice["size"], bins, np.log(row + 1e-16)) for row in a]))
    y = pyworld.synthesize(f0 * voice["pitch"], resize(shape), np.clip(resize(breath), 0, 1), sr, 5 * voice["length"])
    sf.write(out / f"{name}.wav", y / np.abs(y).max() * 0.8, sr)
    register(EKA / "onnx-v9", out / f"{name}.wav", text, out, name)


class Judge:
    """What a take sounds like: its words, how clean it is, whose voice it is and how high."""

    def __init__(self) -> None:
        self.ears = [Ear(d) for d in EARS]
        self.mos = ort.InferenceSession(str(CACHE / "mos/sig_bak_ovr.onnx"), providers=["CPUExecutionProvider"])
        self.speaker = sherpa_onnx.SpeakerEmbeddingExtractor(sherpa_onnx.SpeakerEmbeddingExtractorConfig(model=str(CACHE / "speaker/campp.onnx"), num_threads=2))

    def words(self, audio: np.ndarray, text: str) -> tuple[float, float, list[str]]:
        heard = [e.hear(audio) for e in self.ears]
        low, high = sorted(distance(sound(text), sound(h)) for h in heard)
        return low, high, heard

    def clean(self, audio: np.ndarray) -> float:
        x = resample_poly(audio, 320, 441)
        n = int(9.01 * 16000)
        x = np.tile(x, n // len(x) + 1)[:n].astype(np.float32)
        raw = self.mos.run(None, {self.mos.get_inputs()[0].name: x[None]})[0][0][0]
        return float(np.polyval([-0.08397278, 1.22083953, 0.0052439], raw))  # DNSMOS P.835's own calibration

    def who(self, audio: np.ndarray) -> np.ndarray:
        s = self.speaker.create_stream()
        s.accept_waveform(RATE, audio)
        s.input_finished()
        e = np.array(self.speaker.compute(s))
        return e / np.linalg.norm(e)


def pitch(audio: np.ndarray, rate: int) -> float:
    f0, _ = pyworld.harvest(audio.astype(np.float64), rate, f0_floor=60, f0_ceil=550)
    return float(np.median(f0[f0 > 0])) if (f0 > 0).any() else 0.0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--who", required=True, help="a character's id, a role in content/voices.json, or host (content/host.json)")
    ap.add_argument("--only", default="", help="comma-separated line ids")
    ap.add_argument("--takes", type=int, default=6)
    ap.add_argument("--again", action="store_true", help="make the voice anew, after changing its pitch, size or length")
    ap.add_argument("--threads", type=int, default=3)
    ap.add_argument("--voices", type=Path, default=CACHE / "people")
    ap.add_argument("--out", type=Path, default=ROOT / "public/voices")
    args = ap.parse_args()
    sys.path[:0] = [str(EKA / "examples"), str(EKA / "runtime")]
    from arktts_runtime_0_1b.runtime import ArkTtsRuntime
    from speak import register

    content = json.loads((ROOT / "content/characters.json").read_text(encoding="utf-8"))
    cast, spoken = {c["id"]: c["voice"] for c in content["characters"]}, content["lines"]
    street = json.loads((ROOT / "content/voices.json").read_text(encoding="utf-8"))
    cast |= street["voices"]
    spoken = spoken + [l | {"tag": "street"} for l in street["lines"]]
    host = json.loads((ROOT / "content/host.json").read_text(encoding="utf-8"))
    cast["host"] = host["voice"]
    spoken = spoken + [l | {"who": "host", "tag": l["on"]} for l in host["lines"]]
    voice = cast[args.who]
    lines = sorted((l for l in spoken if l["who"] == args.who), key=lambda l: (l["tag"].startswith(RARE), "when" in l))
    judge = Judge()
    full = args.who == "host"  # the voice heard most, alone and up close: all of Eka's 44.1 kHz, and a finer MP3

    def speak(runtime, text: str, name: str, seed: int) -> np.ndarray:
        # "…" is a beat of silence: Eka pauses at a comma.
        said = re.sub(r"…\s*", ", ", text).strip(" ,")
        audio, _ = runtime.synthesize(text=said, voice=name, max_new_tokens=220, temperature=0.8, top_p=0.95, top_k=50, seed=seed)
        return audio.astype(np.float32) if full else resample_poly(audio, 1, 2).astype(np.float32)

    def load() -> object:
        return ArkTtsRuntime(EKA / "onnx-v9", args.voices, precision="int8", codec_precision="fp16", threads=args.threads)

    if args.again or not (args.voices / f"{args.who}.wav").exists():
        person(voice, args.voices, f"{args.who}-raw", register)
        x, _ = sf.read(args.voices / f"{args.who}-raw.wav", dtype="float32")
        raw = judge.who(resample_poly(x, 1, 2))
        high = pitch(x, 44100)
        text, runtime, best = "", load(), (-9.0, None, "")
        for line in lines:  # a few of their own lines: enough speech to know a voice by
            if len(text) < 65 and "when" not in line:
                text = f"{text} {line['ne']}".strip()
        for seed in range(args.takes):
            take = speak(runtime, text, f"{args.who}-raw", seed)
            a = resample_poly(take, 1, 2).astype(np.float32) if full else take
            low, other, _ = judge.words(a, text)
            clean, like, off = judge.clean(a), float(judge.who(a) @ raw), np.log2(pitch(a, RATE) / high)
            score = clean / 2 + like - 3 * low - other - abs(off)
            print(f"{args.who} voice\tseed {seed}\t{low:.2f}\t{other:.2f}\tclean {clean:.2f}\tlike {like:.2f}\t{pitch(a, RATE):.0f} Hz\t{score:.2f}", flush=True)
            if score > best[0]:
                best = (score, take, text)
            if score > 1.5:
                break
        sf.write(args.voices / f"{args.who}.wav", best[1] / np.abs(best[1]).max() * 0.7, 2 * RATE if full else RATE)
        register(EKA / "onnx-v9", args.voices / f"{args.who}.wav", re.sub(r"…\s*", ", ", text), args.voices, args.who)
    runtime = load()
    x, rate = sf.read(args.voices / f"{args.who}.wav", dtype="float32")
    own, home = judge.who(resample_poly(x, RATE, rate) if rate != RATE else x), pitch(x, rate)
    only = set(filter(None, args.only.split(",")))
    for line in lines:
        if only and line["id"] not in only:
            continue
        path, best = args.out / f"{line['id']}.mp3", (9.0, b"", "")
        for seed in range(args.takes):
            audio = speak(runtime, line["ne"], args.who, seed)
            if len(audio) < 6500:
                continue
            encode(tidy(audio, 2 * RATE), path, 2 * RATE, 96) if full else encode(tidy(audio), path)
            back = decode(path)  # judged as the browser will play it, after the MP3
            low, high, heard = judge.words(back, line["ne"])
            clean, like = judge.clean(back), float(judge.who(back) @ own)
            pace = len(sound(line["ne"])) / (len(back) / RATE)
            off = abs(np.log2(max(pitch(back, RATE), 1) / home))  # octaves away from this person's own voice
            tail = frames_db(back, RATE // 100)[-3:].mean()  # a cut-off word is still loud at the very end
            ok = low <= CLEAR and high <= HEARD and clean >= CLEAN and like >= SAME_PERSON and off < 0.45 and 5 < pace < 19 and tail < -30
            score = low + high / 2 + off / 4 + max(0, 3.5 - clean) / 3 + (1 - like) / 3 + (0 if ok else 2)
            if score < best[0]:
                best = (score, path.read_bytes(), f"{low:.2f}\t{high:.2f}\tclean {clean:.2f}\tlike {like:.2f}\t{off:.2f}\t{pace:.1f}\t{tail:.0f}\t{seed}\t{line['ne']}\t{' | '.join(heard)}")
            if ok and low + high <= 0.2 and clean > 3.2:
                break
        if best[0] < 2:
            path.write_bytes(best[1])
        else:
            path.unlink(missing_ok=True)
        print(f"{line['id']}\t{'keep' if best[0] < 2 else 'DROP'}\t{best[2]}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
