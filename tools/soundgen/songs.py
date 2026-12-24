"""The pieces of music, in modes that the Greeks gave their names to.

A tune is a list of steps on a scale and how many beats each lasts. `None` is
a rest. Every piece says how its tunes follow each other and who plays them.
"""

import numpy as np

from band import *

IONIAN = (0, 2, 4, 5, 7, 9, 11)
MIXOLYDIAN = (0, 2, 4, 5, 7, 9, 10)
DORIAN = (0, 2, 3, 5, 7, 9, 10)
PHRYGIAN = (0, 1, 3, 5, 7, 8, 10)


def pitch(scale, base, step):
    octave, at = divmod(step, 7)
    return base * 2 ** (octave + scale[at] / 12)


class Piece:
    def __init__(self, seed, scale, base, beat, beats):
        """`beat` in seconds, and how many of them the piece has."""
        self.r = np.random.default_rng(seed)
        self.scale, self.base, self.beat = scale, base, beat
        self.out = np.zeros(int((beats * beat + 4.5) * RATE))

    def at(self, beat):
        return beat * self.beat + abs(self.r.normal(0, 0.006))

    def tune(self, start, tune, how, gain, up=0):
        beat = start
        for step, length in tune:
            if step is not None:
                f = pitch(self.scale, self.base, step + up)
                loud = gain * self.r.uniform(0.86, 1.08) * (1.1 if beat == start else 1.0)
                put(self.out, how(f, length * self.beat), self.at(beat), loud)
            beat += length
        return beat

    def strum(self, start, chords, pattern, gain):
        """Broken chords: which of its notes to pluck on which beat."""
        for i, chord in enumerate(chords):
            for beat, which in pattern[0]:
                step = chord + (0, 4, 7, 9, 11, 14)[which]
                f = pitch(self.scale, self.base / 2, step)
                loud = gain * self.r.uniform(0.75, 1.05) * (1.25 if beat == 0 else 1.0)
                put(self.out, pluck(f, 2.4, 1.2, 0.3), self.at(start + i * pattern[1] + beat), loud)
        return start + len(chords) * pattern[1]

    def beats(self, start, times, pattern, gain):
        """`D` is low, `t` at the rim, `k` wood, and anything else a rest."""
        for i in range(times):
            for n, hit in enumerate(pattern):
                at = self.at(start + i * len(pattern) * 0.5 + n * 0.5)
                loud = gain * self.r.uniform(0.75, 1.1)
                if hit == "D":
                    put(self.out, drum(self.r, 88), at, loud)
                elif hit == "t":
                    put(self.out, drum(self.r, 175, 0.25, 0.5), at, loud * 0.45)
                elif hit == "k":
                    put(self.out, click(self.r), at, loud * 0.3)

    def lyre(self, f, length):
        return pluck(f, max(1.4, length + 0.8))

    def aulos(self, f, length):
        return reed(self.r, f, length * 0.97 + 0.03)

    def syrinx(self, f, length):
        return flute(self.r, f, length * 0.97 + 0.03)

    def drone(self, start, beats, step, gain):
        f = pitch(self.scale, self.base / 2, step)
        length = beats * self.beat
        low = reed(self.r, f, length, 0.2) * swell(length, 1.2, 1.5)
        put(self.out, low, start * self.beat, gain)


SIX = ([(0, 0), (1, 1), (2, 2), (3, 3), (4, 2), (5, 1)], 6)
SEVEN = ([(0, 0), (1, 2), (2, 3), (3, 1), (4, 3), (5, 1), (6, 2)], 7)
FOUR = ([(0, 0), (1, 1), (2, 2), (3, 1)], 4)


def harbour():
    """Six beats, at ease."""
    a = [(4, 2), (5, 1), (4, 1), (2, 2), (4, 2), (3, 1), (2, 3), (1, 2), (2, 1), (3, 1), (1, 2), (0, 5), (None, 1)]
    b = [(7, 3), (6, 1), (5, 2), (4, 2), (5, 1), (4, 3), (3, 2), (4, 1), (2, 1), (1, 2), (2, 5), (None, 1)]
    c = [(4, 1), (5, 1), (6, 1), (7, 3), (8, 2), (7, 1), (5, 3), (4, 2), (2, 1), (3, 1), (1, 2), (0, 5), (None, 1)]
    low, high = [0, 3, 4, 0], [3, 0, 4, 1]
    p = Piece(3, MIXOLYDIAN, 293.66, 0.33, 24 * 9)
    at = p.strum(0, [0, 0, 3, 0], SIX, 0.45)
    for tune, chords, how, gain in [(a, low, p.lyre, 0.8), (a, low, p.lyre, 0.8), (b, high, p.lyre, 0.8), (c, low, p.lyre, 0.85),
                                    (a, low, p.syrinx, 0.3), (b, high, p.syrinx, 0.3), (c, low, p.syrinx, 0.32)]:
        p.strum(at, chords, SIX, 0.42)
        at = p.tune(at, tune, how, gain)
    p.strum(at, [0, 3, 0], SIX, 0.4)
    p.tune(at + 18, [(0, 6)], p.lyre, 0.7)
    return p.out


def barley():
    """Seven beats, three and two and two, as people still dance there."""
    a = [(0, 2), (1, 1), (2, 2), (4, 2), (3, 2), (2, 1), (1, 2), (2, 2), (4, 3), (5, 2), (4, 2), (2, 3), (1, 2), (0, 2)]
    b = [(7, 3), (6, 1), (5, 1), (4, 2), (5, 2), (4, 1), (3, 2), (2, 2), (3, 1), (4, 1), (5, 1), (4, 2), (2, 2), (1, 3), (0, 4)]
    low, high = [0, 6, 0, 0], [0, 3, 6, 0]
    p = Piece(11, IONIAN, 261.63, 0.235, 28 * 11)
    p.beats(0, 11 * 4 - 4, "Dktkt D ktD kt"[:14], 0.4)
    at = p.strum(0, low, SEVEN, 0.5)
    for tune, chords, how, gain in [(a, low, p.lyre, 0.8), (a, low, p.syrinx, 0.3), (b, high, p.lyre, 0.85), (b, high, p.syrinx, 0.3),
                                    (a, low, p.lyre, 0.8), (b, high, p.syrinx, 0.3), (a, low, p.syrinx, 0.3), (a, low, p.lyre, 0.8)]:
        p.strum(at, chords, SEVEN, 0.42)
        at = p.tune(at, tune, how, gain)
    p.strum(at, [0, 3, 0], SEVEN, 0.4)
    p.tune(at + 21, [(0, 7)], p.lyre, 0.7)
    return p.out


def lamps():
    """An evening: a pipe over a held note, and few strings."""
    a = [(4, 3), (3, 1), (2, 2), (3, 2), (4, 4), (2, 1), (1, 1), (0, 2), (1, 2), (2, 2), (0, 4)]
    b = [(7, 3), (6, 1), (4, 4), (5, 2), (4, 1), (3, 1), (2, 4), (3, 2), (2, 1), (1, 1), (0, 4)]
    p = Piece(23, DORIAN, 220.0, 0.5, 24 * 7 - 8)
    p.drone(0, 24 * 7 - 12, 0, 0.13)
    at = p.strum(0, [0, 0, 6, 0], FOUR, 0.42)
    for tune, chords, how, gain in [(a, [0, 2, 4, 0, 6, 0], p.aulos, 0.26), (b, [2, 4, 3, 0, 6, 0], p.aulos, 0.26), (a, [0, 2, 4, 0, 6, 0], p.lyre, 0.85),
                                    (b, [2, 4, 3, 0, 6, 0], p.lyre, 0.85), (a, [0, 2, 4, 0, 6, 0], p.aulos, 0.26)]:
        p.strum(at, chords, FOUR, 0.4)
        at = p.tune(at, tune, how, gain)
    p.strum(at, [0, 0], FOUR, 0.35)
    return p.out


def bronze():
    """Work and pride, for a town that has grown."""
    a = [(0, 1.5), (0, 0.5), (2, 1), (4, 1), (5, 1.5), (4, 0.5), (2, 2), (3, 1.5), (2, 0.5), (1, 1), (3, 1), (2, 4)]
    b = [(7, 1.5), (7, 0.5), (6, 1), (5, 1), (4, 2), (2, 2), (5, 1), (4, 1), (3, 1), (1, 1), (0, 4)]
    low, high = [0, 3, 6, 0], [0, 4, 6, 0]
    p = Piece(31, DORIAN, 246.94, 0.44, 16 * 10)
    p.beats(8, 36, "D kt Dkt"[:8], 0.55)
    at = p.strum(0, low, FOUR, 0.55)
    for tune, chords, how, gain in [(a, low, p.lyre, 0.9), (a, low, p.aulos, 0.24), (b, high, p.aulos, 0.26), (b, high, p.lyre, 0.9),
                                    (a, low, p.lyre, 0.9), (b, high, p.aulos, 0.26), (a, low, p.aulos, 0.26)]:
        p.strum(at, chords, FOUR, 0.48)
        if how == p.aulos:
            p.tune(at, tune, p.lyre, 0.45)
        at = p.tune(at, tune, how, gain)
    p.strum(at, [0, 6, 0], FOUR, 0.45)
    p.tune(at + 12, [(0, 4)], p.lyre, 0.8)
    return p.out


def shields():
    """Battle: drums first."""
    a = [(0, 1), (1, 0.5), (0, 0.5), (3, 1), (2, 1), (1, 1), (2, 0.5), (1, 0.5), (0, 2)]
    b = [(4, 1), (5, 0.5), (4, 0.5), (7, 2), (6, 0.5), (5, 0.5), (4, 1), (2, 0.5), (1, 0.5), (0, 1)]
    p = Piece(47, PHRYGIAN, 293.66, 0.4, 8 * 19)
    p.beats(0, 8 * 19 // 4 - 1, "D tDDtDk", 0.85)
    for i in range(8 * 18):
        for half, step in ((0, 0), (0.5, 0 if i % 4 < 3 else 1)):
            put(p.out, pluck(pitch(PHRYGIAN, 146.83, step), 0.5, 1.3), p.at(i + half), 0.42)
    at = 16
    for tune, up, how in [(a, 0, p.aulos), (a, 0, p.aulos), (b, 0, p.aulos), (a, 0, p.aulos), (None, 0, None), (b, 0, p.aulos), (b, 0, p.aulos),
                          (a, 7, p.aulos), (a, 0, p.aulos), (None, 0, None), (a, 0, p.aulos), (b, 0, p.aulos), (a, 7, p.aulos), (b, 0, p.aulos), (a, 0, p.aulos)]:
        if tune:
            p.tune(at, tune, how, 0.3, up)
            p.tune(at, tune, p.lyre, 0.5, up)
        else:
            for i, step in enumerate((0, 4, 0, 4)):
                put(p.out, horn(pitch(PHRYGIAN, 146.83, step), 0.75), p.at(at + i * 2), 0.28)
        at += 8
    put(p.out, drum(p.r, 70, 0.9), p.at(8 * 18), 1.2)
    return p.out


def voyage():
    """For stories: a wide, slow tune over broken chords."""
    a = [(0, 3), (4, 3), (3, 2), (2, 1), (1, 3), (2, 2), (3, 1), (4, 3), (2, 6)]
    b = [(7, 4), (6, 1), (5, 1), (4, 3), (2, 3), (3, 2), (2, 1), (1, 3), (0, 5), (None, 1)]
    low, high = [0, 6, 4, 0], [2, 4, 6, 0]
    p = Piece(59, DORIAN, 293.66, 0.36, 24 * 8)
    p.drone(24, 24 * 6, 0, 0.09)
    at = p.strum(0, low, SIX, 0.5)
    for tune, chords, how, gain in [(a, low, p.syrinx, 0.32), (b, high, p.syrinx, 0.32), (a, low, p.aulos, 0.24), (b, high, p.aulos, 0.25), (a, low, p.syrinx, 0.3), (b, high, p.lyre, 0.9)]:
        p.strum(at, chords, SIX, 0.46)
        at = p.tune(at, tune, how, gain)
    p.strum(at, [0, 6, 0], SIX, 0.42)
    return p.out


ALL = {
    "harbour": ("Morning at the harbour", harbour),
    "barley": ("The barley dance", barley),
    "lamps": ("Lamps in the evening", lamps),
    "bronze": ("Bronze and marble", bronze),
    "shields": ("Shields", shields),
    "voyage": ("The voyage", voyage),
}
