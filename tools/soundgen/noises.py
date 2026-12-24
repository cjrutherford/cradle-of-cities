"""What happens and what is around: one function for each sound."""

import numpy as np

from band import *

ALL = {}


def sound(name, loud=0.12, loop=False):
    """How loud its loudest half second is, and whether its end meets its beginning."""

    def keep(make):
        ALL[make.__name__.replace("_", "-")] = (name, loud, loop, make)
        return make

    return keep


def silence(length):
    return np.zeros(int(length * RATE))


def note(step, base=293.66):
    return base * 2 ** (step / 12)


# --- what the player does ---


@sound("Button", 0.05)
def press(r):
    return knock(r, 620, 0.12, 0.5)


@sound("Hammer and stone")
def build(r):
    out = silence(1.0)
    for at, pitch, gain in [(0, 240, 0.8), (0.19, 260, 1.0), (0.38, 235, 0.9)]:
        put(out, knock(r, pitch, 0.25), at, gain)
    put(out, band(noise(r, 0.35), 60, 500) * swell(0.35, 0.005, 0.3), 0.56, 0.5)
    put(out, knock(r, 95, 0.3), 0.56, 1.0)
    return out


@sound("Falling stones")
def clear(r):
    out = silence(1.5)
    for _ in range(26):
        at = r.beta(1.4, 3.0) * 1.2
        put(out, knock(r, r.uniform(90, 520), 0.2), at, r.uniform(0.2, 0.8) * (1.3 - at))
    dust = band(noise(r, 1.5), 90, 1500) * swell(1.5, 0.03, 1.4) ** 2
    return out + dust * 0.35


def strings(steps, gap, length=1.8, base=293.66):
    out = silence(gap * len(steps) + length)
    for i, step in enumerate(steps):
        put(out, pluck(note(step, base), length), i * gap)
    return out


@sound("A home gets better", 0.08)
def better(r):
    return strings([12, 16, 19], 0.09, 1.2)


@sound("A home gets worse", 0.08)
def worse(r):
    return strings([8, 5, 0], 0.14, 1.2)


# --- what is told ---


@sound("News")
def news(r):
    return strings([0, 7, 12, 14, 19], 0.075, 2.0)


@sound("Alarm", 0.15)
def alarm(r):
    out = silence(2.4)
    for i in range(6):
        put(out, clang(610, 0.9, 1.4), i * 0.24, 1.0 if i % 2 == 0 else 0.8)
    return out


def phrase(r, notes, base, bright=1.0):
    """Two horns, of (seconds, steps, length)."""
    out = silence(max(at + length for at, _, length in notes) + 0.1)
    for at, step, length in notes:
        put(out, horn(note(step, base), length, bright), at)
        put(out, horn(note(step, base) * 1.004, length, bright), at + 0.012, 0.6)
    return out


@sound("Enemies come", 0.16)
def invasion(r):
    out = phrase(r, [(0, 0, 0.75), (0.8, 0, 0.25), (1.1, 1, 0.3), (1.45, 0, 1.3)], 146.8)
    for i, gain in enumerate([1, 0.5, 0.7, 1, 0.5, 0.7, 1, 1]):
        put(out, drum(r, 70, 0.6), i * 0.34, gain * 1.8)
    return out


@sound("Victory", 0.15)
def victory(r):
    out = phrase(r, [(0, 0, 0.17), (0.2, 0, 0.17), (0.4, 0, 0.17), (0.6, 7, 0.5), (1.15, 4, 0.22), (1.4, 7, 0.22), (1.65, 12, 1.3)], 220)
    for at in (0, 0.6, 1.15, 1.65, 1.85, 2.05):
        put(out, drum(r, 95), at, 1.2)
    return out


@sound("Defeat")
def defeat(r):
    out = phrase(r, [(0, 7, 0.6), (0.65, 3, 0.6), (1.3, 1, 0.6), (1.95, 0, 1.7)], 130.8, 0.5)
    for at in (0, 1.3, 1.95):
        put(out, drum(r, 62, 0.8, 0.1), at, 1.4)
    return out


@sound("A chapter begins", 0.13)
def chapter(r):
    out = silence(4.2)
    for i, step in enumerate([0, 7, 12, 16, 19, 24]):
        put(out, pluck(note(step, 146.8), 2.8), i * 0.11)
    put(out, reed(r, note(12), 0.5), 0.75, 0.35)
    put(out, reed(r, note(14), 0.3), 1.25, 0.35)
    put(out, reed(r, note(16), 1.7), 1.55, 0.35)
    put(out, drum(r, 80), 0, 0.8)
    put(out, drum(r, 80), 1.55, 0.8)
    return out


@sound("The town has done it", 0.15)
def won(r):
    out = silence(6.2)
    tune = [(0, 0, 0.3), (0.35, 4, 0.3), (0.7, 7, 0.6), (1.4, 7, 0.3), (1.75, 9, 0.3), (2.1, 12, 0.9), (3.1, 11, 0.3), (3.45, 7, 0.3), (3.8, 12, 1.9)]
    put(out, phrase(r, tune, 220), 0)
    put(out, phrase(r, [(at, step - 5 if step else -5, length) for at, step, length in tune[2:]], 220, 0.6), 0, 0.5)
    for i in range(9):
        put(out, drum(r, 95), i * 0.52, 1.3 if i % 2 == 0 else 0.7)
    for i, step in enumerate([0, 4, 7, 12, 16, 19, 24]):
        put(out, pluck(note(step, 220), 2.4), 3.8 + i * 0.06, 0.8)
    return out


@sound("The town is lost", 0.1)
def lost(r):
    out = silence(5.5)
    for at, step, length in [(0, 12, 0.9), (0.95, 10, 0.5), (1.5, 8, 0.9), (2.45, 7, 0.5), (3.0, 1, 0.7), (3.75, 0, 1.7)]:
        put(out, reed(r, note(step, 220), length, 0.4), at, 0.7)
        put(out, pluck(note(step - 12, 220), 2.5), at)
    return out


@sound("A lion roars", 0.17)
def roar(r):
    out = silence(2.6)
    for at, length, deep in [(0, 1.7, 1.0), (1.75, 0.6, 0.85)]:
        t = seconds(length)
        shape = np.sin(np.pi * np.clip(t / length, 0, 1) ** 0.6) ** 1.3
        pitch = (62 + 55 * shape) * deep * (1 + 0.05 * wander(r, length, 0.03, -1, 1)[: len(t)])
        throat = np.tanh(3 * np.sin(2 * np.pi * np.cumsum(pitch) / RATE) + 1.2 * np.sin(np.pi * np.cumsum(pitch) / RATE))
        rough = 0.65 + 0.35 * np.sign(np.sin(2 * np.pi * 27 * t + wander(r, length, 0.05, 0, 4)[: len(t)]))
        air = band(noise(r, length), 150, 1500)[: len(t)]
        voice = band(throat * rough, 90, 850) + 0.35 * band(throat, 850, 2100) + air * 0.35
        put(out, voice * shape, at)
    return out


@sound("Thunder", 0.17)
def thunder(r):
    length = 4.5
    t = seconds(length)
    out = band(noise(r, length), 25, 170) * wander(r, length, 0.16, 0.2, 1.0) * np.exp(-t * 0.85) * 2.2
    crack = band(noise(r, length), 300, 5000) * np.exp(-t * 9) * 0.5
    return (out + crack) * np.clip((length - t) / 1.0, 0, 1)


@sound("Rain", 0.08)
def rain(r):
    out = band(noise(r, 5), 900, 9000) * 0.12
    for _ in range(420):
        put(out, np.sin(2 * np.pi * r.uniform(900, 3200) * seconds(0.03)) * np.exp(-seconds(0.03) * 160), r.uniform(0, 4.9), r.uniform(0.02, 0.2))
    return out * swell(5, 1.0, 1.8)


@sound("A ship's horn and the sea", 0.12)
def ship(r):
    out = silence(5)
    put(out, phrase(r, [(0, 0, 1.0), (1.1, 7, 1.7)], 146.8, 0.4), 0.2, 0.6)
    wash = band(noise(r, 5), 150, 2200) * np.sin(np.pi * seconds(5) / 5) ** 2
    for at in (2.6, 3.1, 3.9):
        put(out, gull(r), at, 0.25)
    return out + wash * 0.35


def gull(r):
    t = seconds(0.42)
    pitch = r.uniform(1150, 1400) * (1 + 0.35 * np.sin(np.pi * (t / 0.42) ** 0.6))
    phase = 2 * np.pi * np.cumsum(pitch) / RATE
    return (np.sin(phase) + 0.5 * np.sin(2 * phase) + 0.3 * np.sin(3 * phase)) * swell(0.42, 0.04, 0.2)


@sound("A feast", 0.12)
def feast(r):
    out = silence(4.4)
    beat = 0.165
    for i, step in enumerate([0, 2, 4, 7, 4, 2, 4, 9, 7, 4, 2, 4, 0, 0]):
        put(out, reed(r, note(step, 440), beat * 1.05), i * beat * 1.4, 0.4)
        put(out, pluck(note(step - 12, 440), 1.0), i * beat * 1.4, 0.8)
    for i in range(20):
        put(out, drum(r, 100, 0.35), i * beat * 1.4 * 0.75, 0.9 if i % 3 == 0 else 0.4)
        put(out, click(r), i * beat * 1.4 * 0.75 + 0.08, 0.25)
    return out


def murmur(r, length, people=14, low=95, high=230):
    """Many talking at once: what they say cannot be made out."""
    out = silence(length)
    for _ in range(people):
        own, at = r.uniform(low, high), r.uniform(0, 0.4)
        shift = r.uniform(0.85, 1.2)
        while at < length:
            n = r.uniform(0.09, 0.22)
            t = seconds(n)
            pitch = own * r.uniform(0.85, 1.2) * (1 - 0.12 * t / n)
            phase = 2 * np.pi * np.cumsum(pitch) / RATE
            first, second = r.uniform(300, 750) * shift, r.uniform(900, 2100) * shift
            syllable = np.zeros_like(t)
            for k in range(1, 18):
                f = own * k
                body = np.exp(-(((f - first) / 130) ** 2)) + 0.45 * np.exp(-(((f - second) / 200) ** 2)) + 0.03
                syllable += body * np.sin(k * phase)
            put(out, syllable * swell(n, 0.02, 0.05), at, r.uniform(0.3, 1.0))
            at += n + (r.uniform(0.2, 1.0) if r.random() < 0.2 else r.uniform(0, 0.03))
    return out


@sound("An angry crowd", 0.14)
def crowd(r):
    out = murmur(r, 3.4, 26, 130, 330) * swell(3.4, 0.3, 1.0)
    for _ in range(6):
        put(out, knock(r, r.uniform(120, 300)), r.uniform(0.3, 2.6), 2.5)
    return out


# --- buildings at work ---


@sound("Sickles in the wheat", 0.07)
def sickle(r):
    out = silence(1.5)
    for at in (0.05, 0.75):
        t = seconds(0.42)
        put(out, band(noise(r, 0.42), 2200, 8000)[: len(t)] * np.sin(np.pi * t / 0.42) ** 3, at)
        put(out, band(noise(r, 0.25), 700, 3500) * swell(0.25, 0.01, 0.2), at + 0.27, 0.5)
    return out


@sound("Grain pours", 0.06)
def grain(r):
    return band(noise(r, 1.7), 1300, 6500) * swell(1.7, 0.25, 0.8) * wander(r, 1.7, 0.05, 0.6, 1.0)


@sound("Sheep", 0.08)
def sheep(r):
    out = silence(1.9)
    for at, own, length in [(0, 330, 0.75), (0.95, 255, 0.65)]:
        t = seconds(length)
        shake = 1 + 0.045 * np.sin(2 * np.pi * 8.5 * t)
        phase = 2 * np.pi * np.cumsum(own * shake * (1 - 0.12 * t / length)) / RATE
        voice = sum((np.exp(-(((own * k - 750) / 260) ** 2)) + 0.6 * np.exp(-(((own * k - 1700) / 380) ** 2)) + 0.05) * np.sin(k * phase) for k in range(1, 16))
        put(out, voice * (0.75 + 0.25 * np.sin(2 * np.pi * 8.5 * t)) * swell(length, 0.06, 0.2), at)
    return out


@sound("Leaves and baskets", 0.055)
def picking(r):
    out = band(noise(r, 1.5), 1800, 7500) * wander(r, 1.5, 0.07, 0.0, 1.0) ** 2 * swell(1.5, 0.2, 0.5)
    for at in (0.3, 0.62, 1.05):
        put(out, knock(r, 420, 0.1, 0.2), at, 0.5)
    return out


@sound("The press creaks", 0.07)
def creak(r):
    length = 1.8
    t = seconds(length)
    pace = 26 + 34 * np.sin(np.pi * t / length)
    turn = np.cumsum(pace) / RATE
    ticks = np.exp(-(turn % 1.0) * 14)
    body = np.sin(2 * np.pi * 410 * t) + 0.6 * np.sin(2 * np.pi * 730 * t) + 0.5 * np.sin(2 * np.pi * 1130 * t)
    return ticks * (body * 0.6 + noise(r, length)[: len(t)] * 0.25) * swell(length, 0.2, 0.4)


def drops(r, length, each, low, high):
    """Water, which is all bubbles."""
    out = silence(length)
    for _ in range(int(length * each)):
        n = r.uniform(0.02, 0.07)
        t = seconds(n)
        pitch = r.uniform(low, high) * (1 + r.uniform(0.1, 0.8) * t / n)
        put(out, np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.exp(-t * 60) * np.clip(t / 0.002, 0, 1), r.uniform(0, length - n), r.uniform(0.1, 1.0) ** 2)
    return out


@sound("Wine is poured", 0.06)
def pour(r):
    return (drops(r, 1.7, 130, 350, 1100) + band(noise(r, 1.7), 600, 3000) * 0.06) * swell(1.7, 0.15, 0.5)


@sound("A fountain", 0.05)
def fountain(r):
    return (drops(r, 2.4, 240, 600, 2600) + band(noise(r, 2.4), 1200, 6500) * 0.09) * swell(2.4, 0.5, 0.9)


@sound("Picks in the mine", 0.08)
def pick(r):
    out = silence(1.7)
    for at, pitch in [(0, 1750), (0.62, 1910)]:
        put(out, clang(pitch, 0.45, 3.5), at, 0.45)
        put(out, knock(r, 330, 0.2), at, 0.7)
        for _ in range(4):
            put(out, knock(r, r.uniform(500, 900), 0.08), at + r.uniform(0.1, 0.35), 0.15)
    return out


@sound("Hammer on bronze", 0.085)
def anvil(r):
    out = silence(1.8)
    for at, gain in [(0, 1.0), (0.16, 0.35), (0.5, 1.0), (0.66, 0.35), (1.0, 0.9)]:
        put(out, clang(980, 0.7, 1.8), at, gain * 0.8)
        put(out, knock(r, 260, 0.12), at, gain * 0.5)
    return out


def steps(r, length, every, pattern=(1.0, 0.6, 0.85)):
    out = silence(length)
    at, i = 0.0, 0
    while at < length - 0.25:
        for k, gain in enumerate(pattern):
            put(out, knock(r, r.uniform(130, 185), 0.12, 0.7), at + k * every / 4.2 + r.uniform(0, 0.012), gain)
        at += every
        i += 1
    return out


@sound("Hooves", 0.08)
def hooves(r):
    return steps(r, 1.8, 0.42) * swell(1.8, 0.2, 0.5)


@sound("Jars are set down", 0.06)
def jars(r):
    out = silence(1.3)
    for at, pitch in [(0, 215), (0.4, 260), (0.85, 190)]:
        put(out, knock(r, pitch, 0.25, 0.4), at)
        put(out, clang(pitch * 3.1, 0.2, 7), at, 0.12)
    return out


@sound("A market", 0.065)
def market(r):
    out = murmur(r, 2.6, 12) * swell(2.6, 0.5, 0.9)
    put(out, coins(r), 0.9, 0.7)
    return out


@sound("Coins", 0.065)
def coins(r):
    out = silence(1.1)
    for i in range(7):
        put(out, clang(r.uniform(2700, 4300), 0.35, 2.5, (1, 1.47, 2.09)), 0.05 + i * 0.09 + r.uniform(0, 0.05), r.uniform(0.4, 1.0))
    return out


@sound("The theatre", 0.07)
def stage(r):
    out = silence(3.4)
    for i, step in enumerate([0, 3, 5, 7, 5, 3]):
        put(out, reed(r, note(step, 330), 0.32, 0.6), i * 0.27, 0.35)
    clap = silence(1.8)
    for _ in range(170):
        put(clap, band(noise(r, 0.03), 700, 4500) * np.exp(-seconds(0.03) * 130), r.uniform(0, 1.7), r.uniform(0.3, 1))
    put(out, clap * swell(1.8, 0.25, 0.9), 1.6, 0.6)
    return out


@sound("Temple bells", 0.06)
def bells(r):
    out = silence(3)
    for at, pitch in [(0, 1046), (0.5, 1318), (1.0, 1046), (1.25, 1568)]:
        put(out, clang(pitch, 1.7, 0.7, (1, 2.0, 2.76, 5.4)), at, 0.8)
    return out


@sound("Birds in a garden", 0.045)
def birds(r):
    out = silence(2.2)
    for at in (0.1, 0.9, 1.45):
        put(out, chirp(r), at)
    return out


def chirp(r):
    out = silence(0.7)
    own = r.uniform(2600, 4600)
    kind = r.integers(3)
    for i in range(r.integers(2, 6)):
        n = r.uniform(0.04, 0.1)
        t = seconds(n)
        bend = [1 + 0.25 * t / n, 1.2 - 0.3 * t / n, 1 + 0.12 * np.sin(2 * np.pi * 2 * t / n)][kind]
        put(out, np.sin(2 * np.pi * np.cumsum(own * bend) / RATE) * np.sin(np.pi * t / n) ** 1.5, i * 0.11, r.uniform(0.5, 1))
    return out


# --- soldiers ---


@sound("Bronze on bronze", 0.1)
def clash(r):
    out = silence(0.8)
    for at, pitch in [(0, 1240), (0.13, 1620), (0.36, 1130)]:
        put(out, clang(pitch, 0.4, 3.2), at, 0.6)
        put(out, band(noise(r, 0.09), 1500, 9000) * np.exp(-seconds(0.09) * 50), at, 0.6)
    put(out, knock(r, 150, 0.2), 0.14, 1.0)
    return out


@sound("Arrows", 0.09)
def arrows(r):
    out = silence(0.8)
    for at in (0, 0.07, 0.17):
        put(out, pluck(170 + 40 * r.random(), 0.2, 1.6), at, 0.7)
        t = seconds(0.35)
        put(out, band(noise(r, 0.35), 1600, 5200)[: len(t)] * np.sin(np.pi * t / 0.35) ** 2, at + 0.05, 0.6)
    put(out, knock(r, 330, 0.12), 0.5, 0.6)
    return out


@sound("Riders charge", 0.1)
def charge(r):
    out = steps(r, 1.0, 0.27)
    put(out, clash(r), 0.2, 0.5)
    return out


# --- what lasts ---


@sound("Fire", 0.09, loop=True)
def fire(r):
    length = 7
    out = band(noise(r, length), 60, 420) * wander(r, length, 0.12, 0.3, 1.0) * 1.2
    out += band(noise(r, length), 700, 4000) * wander(r, length, 0.08, 0.0, 0.25)
    for _ in range(190):
        n = r.uniform(0.004, 0.025)
        put(out, noise(r, n) * np.exp(-seconds(n) * 200), r.uniform(0, length - 0.05), r.uniform(0.2, 1.6) ** 2)
    return out


@sound("Waves", 0.07, loop=True)
def waves(r):
    length = 13
    out = band(noise(r, length), 90, 700) * 0.35
    for at, gain in [(0.5, 1.0), (4.6, 0.8), (8.7, 0.95)]:
        n = 4.2
        t = seconds(n)
        shape = np.clip(t / 1.5, 0, 1) ** 2 * np.exp(-np.maximum(t - 1.5, 0) * 1.3) * np.clip((n - t) / 0.4, 0, 1)
        put(out, band(noise(r, n), 250, 3800)[: len(t)] * shape, at, gain)
    return out


@sound("Birds in the trees", 0.05, loop=True)
def woods(r):
    length = 17
    out = band(noise(r, length), 500, 3600) * wander(r, length, 1.2, 0.05, 0.3) * 0.5
    for _ in range(15):
        put(out, chirp(r), r.uniform(0, length - 1), r.uniform(0.15, 0.7))
    return out


@sound("Wind over grass", 0.035, loop=True)
def breeze(r):
    length = 15
    out = band(noise(r, length), 180, 1100) * wander(r, length, 1.6, 0.15, 1.0)
    # Cicadas, far away.
    t = seconds(length)
    song = np.sin(2 * np.pi * 4700 * t) * (0.5 + 0.5 * np.sin(2 * np.pi * 31 * t)) ** 3
    out += song * np.clip(wander(r, length, 1.9, -0.6, 1.0), 0, 1) * 0.12
    put(out, chirp(r), 5.2, 0.25)
    put(out, chirp(r), 11.7, 0.2)
    return out


@sound("Wind over rock", 0.045, loop=True)
def rocks(r):
    length = 14
    out = band(noise(r, length), 90, 520) * wander(r, length, 1.1, 0.15, 1.0)
    return out + band(noise(r, length), 760, 960, 0.12) * wander(r, length, 1.4, 0.0, 0.8)
