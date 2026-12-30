"""Cuts a recording into its pieces, only in real pauses."""
import re
import subprocess

import numpy as np

RATE = 24_000
PAUSES = (35, 30, 26, 22, 40)  # dB below speech. Which of them shows the pauses best depends on the room's noise.
FAINT = 35  # dB below speech. An "f" or a German "ch" is louder than this,
OVER_NOISE = 6  # and by so many dB louder than the pause beside it.
LONGEST_FAINT = 0.14  # s
SHORTEST = 0.035
BEFORE, AFTER = 0.015, 0.02  # s of the pause that stay


def load(path):
    command = ["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(command, capture_output=True, check=True).stdout, np.float32).astype(float)


def level(x, seconds=0.01):
    width = int(seconds * RATE)
    return np.sqrt(np.convolve(x * x, np.ones(width) / width, "same") + 1e-12)


def loudness(x):
    return np.percentile(level(x), 85)


def syllables(text):
    words = re.sub(r"[^a-zäöü ]", "", text.lower()).split()
    return sum(max(1, len(re.findall(r"[aeiouyäöü]+", re.sub(r"e$", "", word)))) for word in words)


def cut(x, texts):
    """One piece for each text, and what is doubtful. The pauses are chosen so that each piece is about as long as its
    text wants, and wide ones come first."""
    envelope = level(x)
    # Whatever is said again and again always takes the same time, so it is a ruler, once its length is known.
    ruler = max(texts, key=texts.count)
    lengths = [None] if len(texts) > 60 else [None, *np.arange(0.55, 1.8, 0.05)]
    found = [answer for below in PAUSES for length in lengths if (answer := choose(envelope, texts, below, ruler, length))]
    if not found:
        raise ValueError("there are too few pauses")
    _, _, spans, doubts = min(found, key=lambda answer: answer[1])
    faintest = 20 * np.log10(np.percentile(envelope, 85)) - FAINT
    pieces = []
    for k, (begin, end, before, after) in enumerate(spans):
        begin -= faint(envelope, before, begin, faintest, -1)
        end += faint(envelope, end, after, faintest, 1)
        begin = max(begin - BEFORE, (before + begin) / 2)
        end = min(end + AFTER, (end + after) / 2)
        piece = x[int(begin * RATE) : int(end * RATE)].copy()
        fade = int(0.008 * RATE)
        piece[:fade] *= np.linspace(0, 1, fade)
        piece[-fade:] *= np.linspace(1, 0, fade)
        pieces.append(piece)
    return pieces, doubts


def faint(envelope, a, b, faintest, way):
    """How long the faint sound is with which a word begins, before `b`, or ends, after `a`."""
    pause = 20 * np.log10(envelope[int(a * RATE) : int(b * RATE)][::way])
    if len(pause) == 0:
        return 0.0
    limit = max(faintest, np.percentile(pause, 20) + OVER_NOISE)
    most = min(int(LONGEST_FAINT * RATE), len(pause) // 2)
    under = np.flatnonzero(pause[:most] < limit)
    return (under[0] if len(under) else most) / RATE


def choose(envelope, texts, below, ruler, ruler_length):
    """How doubtful it is, what it costs, each piece's begin and end with the ends of the pauses around it, and the
    doubts. `None` if there are too few pauses."""
    quiet = envelope < np.percentile(envelope, 85) * 10 ** (-below / 20)
    edges = np.flatnonzero(np.diff(np.concatenate([[0], quiet.astype(int), [0]]))) / RATE
    runs = [(a, b) for a, b in zip(edges[::2], edges[1::2]) if b - a >= SHORTEST]
    length = len(envelope) / RATE
    first = runs.pop(0)[1] if runs and runs[0][0] < 0.02 else 0.0
    last = runs.pop()[0] if runs and runs[-1][1] > length - 0.02 else length
    if len(runs) < len(texts) - 1:
        return None
    marks = [(0.0, first)] + runs + [(last, length)]
    counts = np.array([syllables(text) + 0.8 for text in texts])
    spoken = last - first - sum(sorted((b - a for a, b in runs), reverse=True)[: len(texts) - 1])
    expected = counts * spoken / counts.sum()

    spread = np.full(len(texts), 0.22)
    if ruler_length:
        for k, text in enumerate(texts):
            if text == ruler:
                expected[k], spread[k] = ruler_length, 0.05

    size = len(marks)
    begins, ends = np.array([b for _, b in marks]), np.array([a for a, _ in marks])
    widths = begins - ends
    # From a mark (the row) to a later one: how long the piece is, and the widest pause in it, which only a comma explains.
    took = ends[None, :] - begins[:, None]
    inner = np.zeros((size, size))
    for i in range(size - 2):
        inner[i, i + 2 :] = np.maximum.accumulate(widths[i + 1 : -1])
    reward = np.minimum(widths, 0.45) * 60
    reward[-1] = 0
    later = np.triu(np.ones((size, size), bool), 1)
    best = np.full((len(texts) + 1, size), np.inf)
    came = np.zeros((len(texts) + 1, size), int)
    best[0, 0] = 0
    for k, want in enumerate(expected, 1):
        off = np.abs(np.log(np.maximum(took, 0.02) / want))
        # Twice as long as expected is no slow speaker, but two pieces.
        cost = (off / spread[k - 1]) ** 2 + 300 * np.maximum(off - 0.55, 0) - reward
        if "," not in texts[k - 1]:
            cost = cost + 80 * np.maximum(inner - 0.1, 0)
        else:
            cost = cost - 60 * np.minimum(inner, 0.45)
        whole = np.where(later, best[k - 1][:, None] + cost, np.inf)
        came[k] = np.argmin(whole, axis=0)
        best[k] = whole[came[k], np.arange(size)]
    if not np.isfinite(best[-1, -1]):
        return None
    chosen = [size - 1]
    for k in range(len(texts), 0, -1):
        chosen.append(came[k, chosen[-1]])
    chosen = [marks[i] for i in reversed(chosen)]

    spans, doubts = [], []
    for k, text in enumerate(texts):
        (before, a), (b, after) = chosen[k], chosen[k + 1]
        spans.append((a, b, before, after))
        ratio = (b - a) / expected[k]
        if not 0.62 < ratio < 1.6:
            doubts.append(f"{a:.2f} s `{text}` is {b - a:.2f} s long, {ratio:.2f} of what was expected")
        within = [q - p for p, q in runs if p > a and q < b and q - p > 0.3]
        if within and "," not in text:
            doubts.append(f"{a:.2f} s `{text}` has a pause of {max(within):.2f} s inside")
        if k + 1 < len(texts) and after - b < 0.06:
            doubts.append(f"{b:.2f} s the pause after `{text}` is only {after - b:.3f} s")
    return len(doubts), best[-1, -1], spans, doubts


def bass(x):
    """The share of the low tones, in dB. A voice that suddenly sounds as if from a telephone has little."""
    power = np.abs(np.fft.rfft(x)) ** 2
    pitch = np.fft.rfftfreq(len(x), 1 / RATE)
    return 10 * np.log10(power[(pitch > 60) & (pitch < 300)].sum() / power.sum() + 1e-12)
