"""Instruments and noises, made from nothing but arithmetic."""

import numpy as np

RATE = 32000


def seconds(n):
    return np.arange(int(n * RATE)) / RATE


def noise(rng, length):
    return rng.standard_normal(int(length * RATE))


def band(sound, low, high, soft=0.35):
    """Keeps what lies between two pitches in Hz, with soft edges."""
    spectrum = np.fft.rfft(sound)
    pitch = np.maximum(np.fft.rfftfreq(len(sound), 1 / RATE), 1.0)
    keep = 1 / (1 + (low / pitch) ** (2 / soft)) / (1 + (pitch / high) ** (2 / soft))
    return np.fft.irfft(spectrum * keep, len(sound))


def swell(length, rise, fall):
    """Up, along, and down again."""
    n = int(length * RATE)
    t = np.arange(n) / RATE
    return np.clip(t / max(rise, 1e-4), 0, 1) * np.clip((length - t) / max(fall, 1e-4), 0, 1)


def wander(rng, length, step, low, high):
    """A slow random line between two values, as of wind."""
    points = rng.uniform(low, high, int(length / step) + 3)
    x = seconds(length) / step
    i = x.astype(int)
    part = (1 - np.cos((x - i) * np.pi)) / 2
    return points[i] * (1 - part) + points[i + 1] * part


def put(where, sound, at, gain=1.0):
    """Mixes a sound in from this second on."""
    i = int(at * RATE)
    n = min(len(sound), len(where) - i)
    if n > 0:
        where[i : i + n] += sound[:n] * gain


def pluck(pitch, length=2.2, soft=1.0, spot=0.21):
    """A string of gut, plucked at this part of its length."""
    t = seconds(length)
    out = np.zeros_like(t)
    for k in range(1, 28):
        f = pitch * k * np.sqrt(1 + 0.00012 * k * k)
        if f > RATE * 0.45:
            break
        loud = np.sin(k * np.pi * spot) / k ** (0.9 + 0.35 * soft)
        out += loud * np.exp(-t * (1.1 + pitch / 260 + 0.55 * k * soft)) * np.sin(2 * np.pi * f * t)
    tap = np.exp(-t * 240) * np.sin(2 * np.pi * pitch * 0.5 * t) * 0.3
    return (out + tap) * np.clip(t / 0.002, 0, 1) * np.clip((length - t) / 0.1, 0, 1)


def reed(rng, pitch, length, bright=1.0):
    """The aulos, a pipe with a double reed."""
    t = seconds(length)
    sway = 1 + 0.0045 * np.sin(2 * np.pi * 5.1 * t + rng.uniform(0, 6)) * np.clip(t / 0.5 - 0.3, 0, 1)
    slide = 1 - 0.02 * np.exp(-t * 30)
    phase = 2 * np.pi * np.cumsum(pitch * sway * slide) / RATE
    out = np.zeros_like(t)
    for k in range(1, 16):
        f = pitch * k
        if f > RATE * 0.45:
            break
        body = 0.25 + np.exp(-(((f - 1050) / 520) ** 2)) + 0.4 * np.exp(-(((f - 2400) / 700) ** 2)) * bright
        out += body / k**0.75 * np.sin(k * phase + k)
    breath = band(noise(rng, length), 900, 5000)[: len(t)] * 0.025
    return (out * 0.5 + breath) * swell(length, 0.05, 0.09)


def flute(rng, pitch, length):
    """The syrinx, more breath than reed."""
    t = seconds(length)
    sway = 1 + 0.005 * np.sin(2 * np.pi * 4.6 * t) * np.clip(t / 0.4 - 0.3, 0, 1)
    phase = 2 * np.pi * np.cumsum(pitch * sway) / RATE
    out = np.sin(phase) + 0.22 * np.sin(2 * phase) + 0.1 * np.sin(3 * phase)
    breath = band(noise(rng, length), pitch * 0.9, pitch * 2.4)[: len(t)]
    return (out + breath * 0.22) * swell(length, 0.07, 0.12)


def horn(pitch, length, bright=1.0):
    """The salpinx, long and of bronze."""
    t = seconds(length)
    rise = np.clip(t / 0.09, 0, 1)
    phase = 2 * np.pi * np.cumsum(pitch * (1 - 0.03 * np.exp(-t * 25))) / RATE
    out = np.zeros_like(t)
    for k in range(1, 20):
        if pitch * k > RATE * 0.45:
            break
        out += rise**k * np.sin(k * phase) / k ** (1.35 - 0.35 * bright)
    return out * swell(length, 0.03, 0.14) * (1 + 0.04 * np.sin(2 * np.pi * 5.5 * t))


def drum(rng, pitch=92, length=0.5, slap=0.25):
    """A frame drum."""
    t = seconds(length)
    fall = pitch * (1 + 0.7 * np.exp(-t * 45))
    skin = np.sin(2 * np.pi * np.cumsum(fall) / RATE) * np.exp(-t * 9)
    skin += 0.35 * np.sin(2 * np.pi * np.cumsum(fall * 1.59) / RATE) * np.exp(-t * 16)
    return skin + band(noise(rng, length), 700, 5000)[: len(t)] * np.exp(-t * 60) * slap


def click(rng, pitch=1900, length=0.12):
    """Krotala, two pieces of wood."""
    t = seconds(length)
    out = np.sin(2 * np.pi * pitch * t) + 0.6 * np.sin(2 * np.pi * pitch * 1.52 * t)
    return (out * 0.5 + noise(rng, length)[: len(t)] * 0.4) * np.exp(-t * 75)


def clang(pitch, length=1.2, dull=1.0, parts=(1, 2.32, 3.86, 5.18, 6.9, 8.4)):
    """Struck metal."""
    t = seconds(length)
    out = sum(np.sin(2 * np.pi * pitch * p * t + p) * np.exp(-t * (3 + 2.4 * i) * dull) / (1 + 0.35 * i)
              for i, p in enumerate(parts) if pitch * p < RATE * 0.45)
    return out * np.clip(t / 0.0008, 0, 1) * np.clip((length - t) / 0.05, 0, 1)


def knock(rng, pitch=300, length=0.18, hard=1.0):
    """Struck wood or stone."""
    t = seconds(length)
    out = np.sin(2 * np.pi * pitch * t) * np.exp(-t * 38) + 0.5 * np.sin(2 * np.pi * pitch * 2.7 * t) * np.exp(-t * 70)
    return out + band(noise(rng, length), 500, 6000)[: len(t)] * np.exp(-t * 130) * 0.5 * hard


def room(rng, sound, size=1.6, wet=0.25):
    """The same in two channels, in a hall or a street."""
    length = len(sound) + int(size * RATE)
    n = 1 << (length - 1).bit_length()
    t = seconds(size)
    sides = []
    for _ in range(2):
        echo = band(noise(rng, size), 180, 4200)[: len(t)] * np.exp(-t * 6.9 / size)
        echo[: int(0.012 * RATE)] = 0
        echo /= np.sqrt((echo**2).sum())
        tail = np.fft.irfft(np.fft.rfft(sound, n) * np.fft.rfft(echo, n), n)[:length]
        sides.append(np.pad(sound, (0, length - len(sound))) * (1 - wet) + tail * wet)
    return np.stack(sides, axis=1)
