"""The sound tools characters.py renders with: trimming, level, the MP3, and a Nepali recogniser to judge a take by."""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
RATE = 22050
TARGET_DB = -20.0  # speech level (RMS of the voiced part), dBFS: every line equally loud
PEAK_DB = -1.5  # never above this, so the MP3 can't clip


def frames_db(audio: np.ndarray, hop: int) -> np.ndarray:
    n = len(audio) // hop
    f = audio[: n * hop].reshape(n, hop)
    return 10 * np.log10(np.mean(f * f, axis=1) + 1e-12)


def tidy(audio: np.ndarray, rate: int = RATE) -> np.ndarray:
    """Trims the silence around the speech (keeping a breath of it), fades the ends and sets the level."""
    hop = rate // 100  # 10 ms frames
    level = frames_db(audio, hop)
    floor = max(-55.0, level.max() - 40)
    loud = np.flatnonzero(level > floor)
    start = max(0, loud[0] * hop - rate * 40 // 1000)
    end = min(len(audio), (loud[-1] + 1) * hop + rate * 90 // 1000)
    out = audio[start:end].astype(np.float64)
    out -= out.mean()
    fade_in, fade_out = rate * 8 // 1000, rate * 40 // 1000
    out[:fade_in] *= np.linspace(0, 1, fade_in)
    out[-fade_out:] *= np.linspace(1, 0, fade_out)
    voiced = frames_db(out, hop)
    voiced = voiced[voiced > voiced.max() - 30]  # the speech, not the gaps
    rms = 10 ** (np.mean(voiced) / 20)  # mean of the frames' dB: steadier than one RMS on short lines
    gain = min(10 ** (TARGET_DB / 20) / rms, 10 ** (PEAK_DB / 20) / np.abs(out).max())
    return (out * gain).astype(np.float32)


def encode(audio: np.ndarray, path: Path, rate: int = RATE, kbps: int = 32) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    cmd = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(rate), "-ac", "1", "-i", "-", "-af", "highpass=f=80",
           "-c:a", "libmp3lame", "-b:a", f"{kbps}k", "-map_metadata", "-1", "-id3v2_version", "0", "-write_xing", "0", str(path)]
    subprocess.run(cmd, input=audio.tobytes(), check=True)


def decode(path: Path) -> np.ndarray:
    cmd = ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"]
    return np.frombuffer(subprocess.run(cmd, capture_output=True, check=True).stdout, dtype=np.float32)


class Ear:
    """A Nepali speech recogniser (Ampixa Ratna, sherpa-onnx transducer): how well a take can be understood."""

    def __init__(self, model_dir: Path) -> None:
        import sherpa_onnx

        files = {k: str(model_dir / f"{k}.int8.onnx") for k in ("encoder", "decoder", "joiner")}
        self.rec = sherpa_onnx.OnlineRecognizer.from_transducer(tokens=str(model_dir / "tokens.txt"), num_threads=4, sample_rate=16000, feature_dim=80, **files)

    def hear(self, audio: np.ndarray) -> str:
        s = self.rec.create_stream()
        s.accept_waveform(RATE, audio)
        s.accept_waveform(RATE, np.zeros(RATE, dtype=np.float32))
        s.input_finished()
        while self.rec.is_ready(s):
            self.rec.decode_stream(s)
        return self.rec.get_result(s).strip()


def letters(text: str) -> str:
    return re.sub(r"[\s।!?,.\-]", "", text)


def cer(ref: str, hyp: str) -> float:
    a, b = letters(ref), letters(hyp)
    row = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, cb in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (ca != cb))
    return row[-1] / max(1, len(a))
