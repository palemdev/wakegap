#!/usr/bin/env python3
"""Packs the recordings of the pilots' voices into the one file that the game reads.

  tools/voices/pack.py RECORDINGS FILE VOICE...

RECORDINGS has VOICE-PART.mp3 for each part of `texts.py`. Where cut.py goes wrong, VOICE-PART.cuts beside it says where
pieces are: a line for each, with its name, its begin and its end in s. The other pieces are cut as usual.

The file: lines of text, an empty line, and the samples. The first line is `wakegap voices 1`, and each other one is
`VOICE PIECE BEGIN LENGTH`, in bytes from the empty line on and in samples. VOICE is a number from 0. The samples are at
8 kHz, with 4 bits each, by the rules of IMA ADPCM; the lower half of a byte comes first, and each piece begins anew.

The recordings aren't in the repository, and neither is the file. docs/VOICES.md says why.
"""
import pathlib
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np

from cut import RATE, cut, level, load
from texts import pieces as all_pieces, recordings

OUT_RATE = 8_000
LOW, HIGH = 380, 2_700  # Hz, what an aircraft's radio lets through
LOUDNESS = 0.16
INDEX = [-1, -1, -1, -1, 2, 4, 6, 8]
STEPS = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157,
    173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707,
    1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635,
    13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
]  # fmt: skip


def band(x, low, high):
    pitch = np.fft.rfftfreq(len(x), 1 / RATE)
    gain = 1 / (1 + (low / np.maximum(pitch, 1)) ** 8) / (1 + (pitch / high) ** 10)
    return np.fft.irfft(np.fft.rfft(x) * np.sqrt(gain), len(x))


def through_radio(x):
    """Narrow, even in its loudness, and a little distorted. The game adds the noise."""
    x = band(np.concatenate([np.zeros(480), x, np.zeros(480)]), LOW, HIGH)
    envelope = level(x, 0.03)
    x = x / np.maximum(envelope, 0.25 * envelope.max()) ** 0.6
    x = np.tanh(2.6 * x / np.abs(x).max())
    x = band(x, 200, 3_300)[480:-480]
    x = x * LOUDNESS / np.percentile(level(x, 0.03), 85)
    x = np.interp(np.arange(0, len(x) - 1, RATE / OUT_RATE), np.arange(len(x)), x)
    return np.clip(np.round(x * 32767), -32768, 32767).astype(int)


def compress(samples):
    guess, index, halves = 0, 0, []
    for sample in samples.tolist():
        step, off = STEPS[index], sample - guess
        half = 8 if off < 0 else 0
        off, change = abs(off), step >> 3
        for bit, part in ((4, step), (2, step >> 1), (1, step >> 2)):
            if off >= part:
                half, off, change = half | bit, off - part, change + part
        guess = min(max(guess - change if half & 8 else guess + change, -32768), 32767)
        index = min(max(index + INDEX[half & 7], 0), 88)
        halves.append(half)
    if len(halves) % 2:
        halves.append(0)
    return bytes(low | high << 4 for low, high in zip(halves[::2], halves[1::2]))


def part(job):
    folder, voice, name, sentences = job
    x = load(folder / f"{voice}-{name}.mp3")
    cuts, doubts = cut(x, [text for first, _, second, _ in sentences for text in (first, second)])
    found = dict(zip([piece for _, first, _, second in sentences for piece in (first, second)], cuts))
    by_hand = folder / f"{voice}-{name}.cuts"
    for line in by_hand.read_text().splitlines() if by_hand.exists() else []:
        piece, begin, end = line.split()
        if piece not in found:
            sys.exit(f"{by_hand}: unknown piece {piece}")
        y = x[int(float(begin) * RATE) : int(float(end) * RATE)].copy()
        fade = int(0.025 * RATE)  # longer than cut.py's, since these may end in the middle of a sound
        y[-fade:] *= np.linspace(1, 0, fade)
        found[piece] = y
    done = [(piece, len(y), compress(y)) for piece, x in found.items() if piece for y in [through_radio(x)]]
    return voice, name, done, doubts


def main():
    folder, out, voices = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3:]
    jobs = [(folder, voice, name, sentences) for voice in voices for name, (_, sentences) in recordings().items()]
    wanted = set(all_pieces())
    lines, data, there = ["wakegap voices 1"], bytearray(), {voice: set() for voice in voices}
    with ProcessPoolExecutor(8) as pool:
        for voice, name, pieces, doubts in pool.map(part, jobs):
            for doubt in doubts:
                print(f"{voice}-{name}: {doubt}")
            for piece, length, packed in pieces:
                lines.append(f"{voices.index(voice)} {piece} {len(data)} {length}")
                there[voice].add(piece)
                data += packed
    for voice in voices:
        if there[voice] != wanted:
            sys.exit(f"{voice}: missing {sorted(wanted - there[voice])}, unknown {sorted(there[voice] - wanted)}")
    out.write_bytes(("\n".join(lines) + "\n\n").encode() + data)
    print(f"{out}: {len(voices)} voices with {len(wanted)} pieces each, {out.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
