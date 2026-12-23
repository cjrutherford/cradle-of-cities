//! Turns raw renders into finished sprites, and packs them into one sheet.

use atlas::Rect;

/// Pixels in linear light. Renders have colour already multiplied by alpha.
#[derive(Clone)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub data: Vec<[f32; 4]>,
}

fn to_linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0 + 0.5) as u8
}

impl Pixels {
    pub fn from_srgb(w: usize, h: usize, bytes: &[u8]) -> Self {
        let table: Vec<f32> = (0..=255).map(to_linear).collect();
        let data = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                let [r, g, b] = [p[0], p[1], p[2]].map(|c| table[usize::from(c)]);
                [r, g, b, f32::from(p[3]) / 255.0]
            })
            .collect();
        Self { w, h, data }
    }

    /// Kuwahara filter: each pixel takes the colour of its calmest neighbouring
    /// patch, which flattens detail into dabs but keeps edges. The outline is
    /// left alone so that sprites still meet the ground exactly.
    pub fn brush(&self, radius: usize) -> Self {
        let mut out = self.clone();
        let r = radius as isize;
        for y in 0..self.h as isize {
            for x in 0..self.w as isize {
                let i = y as usize * self.w + x as usize;
                if radius == 0 || self.data[i][3] < 0.99 {
                    continue;
                }
                let mut best = f32::INFINITY;
                for (dx, dy) in [(-r, -r), (0, -r), (-r, 0), (0, 0)] {
                    let (mut n, mut sum, mut square) = (0.0, [0.0f32; 3], 0.0);
                    for yy in (y + dy).max(0)..=(y + dy + r).min(self.h as isize - 1) {
                        for xx in (x + dx).max(0)..=(x + dx + r).min(self.w as isize - 1) {
                            let p = self.data[yy as usize * self.w + xx as usize];
                            if p[3] < 0.99 {
                                continue;
                            }
                            n += 1.0;
                            for c in 0..3 {
                                sum[c] += p[c];
                                square += p[c] * p[c];
                            }
                        }
                    }
                    let mean = sum.map(|c| c / n);
                    let spread = square / n - mean.iter().map(|m| m * m).sum::<f32>();
                    if spread < best {
                        best = spread;
                        out.data[i][..3].copy_from_slice(&mean);
                    }
                }
            }
        }
        out
    }

    /// Shrink by a whole factor.
    pub fn shrink(&self, by: usize) -> Self {
        let (w, h) = (self.w / by, self.h / by);
        let mut data = vec![[0.0; 4]; w * h];
        for y in 0..h * by {
            for x in 0..w * by {
                let from = self.data[y * self.w + x];
                let to = &mut data[y / by * w + x / by];
                for c in 0..4 {
                    to[c] += from[c] / (by * by) as f32;
                }
            }
        }
        Self { w, h, data }
    }

    /// Left, top, right and bottom of what is drawn; right and bottom are outside.
    pub fn drawn(&self) -> Option<[usize; 4]> {
        let mut seen: Option<[usize; 4]> = None;
        for (i, p) in self.data.iter().enumerate() {
            if p[3] < 1.0 / 255.0 {
                continue;
            }
            let (x, y) = (i % self.w, i / self.w);
            let [l, t, r, b] = seen.unwrap_or([x, y, x, y]);
            seen = Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)]);
        }
        seen
    }

    pub fn crop(&self, [l, t, r, b]: [usize; 4]) -> Self {
        let rows = (t..b).flat_map(|y| &self.data[y * self.w + l..y * self.w + r]);
        Self {
            w: r - l,
            h: b - t,
            data: rows.copied().collect(),
        }
    }

    /// Share of pixels that are mostly opaque.
    pub fn coverage(&self) -> f32 {
        self.data.iter().filter(|p| p[3] > 0.5).count() as f32 / self.data.len() as f32
    }

    /// Plain sRGB with separate alpha, as PNG stores it.
    pub fn to_srgb(&self) -> Vec<[u8; 4]> {
        self.data
            .iter()
            .map(|&[r, g, b, a]| {
                if a < 1.0 / 255.0 {
                    return [0; 4];
                }
                let [r, g, b] = [r, g, b].map(|c| to_srgb(c / a));
                [r, g, b, (a * 255.0 + 0.5) as u8]
            })
            .collect()
    }
}

/// Cut a walker's frames to one common size. `feet` counts from the left and
/// bottom, before and after.
pub fn trim(frames: &mut [Pixels], feet: [u32; 2]) -> Result<[u32; 2], String> {
    let (w, h) = (frames[0].w, frames[0].h);
    let [l, t, r, b] = frames
        .iter()
        .filter_map(Pixels::drawn)
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        .ok_or("nothing was drawn")?;
    if l == 0 || t == 0 || r == w || b == h {
        return Err("it moves out of the picture; use a clip that walks on the spot".into());
    }
    // Keep the feet inside, even for something that floats.
    let b = b.max(h - feet[1] as usize);
    for f in frames {
        *f = f.crop([l, t, r, b]);
    }
    Ok([feet[0] - l as u32, feet[1] - (h - b) as u32])
}

/// Clear pixels between neighbouring sprites.
const GAP: u32 = 4;
/// Every device we target can load this.
const MAX_SIDE: u32 = 4096;

/// Place sprites on shelves, tallest first. Returns the sheet size too.
pub fn arrange(sizes: &[[u32; 2]]) -> Result<([u32; 2], Vec<Rect>), String> {
    let mut width = 256;
    while width <= MAX_SIDE {
        if let Some(rects) = shelves(sizes, width) {
            let used = rects.iter().map(|r| r.y + r.h).max().unwrap_or(0);
            // A power of two would nearly double some sheets for nothing.
            let height = used.next_multiple_of(256);
            if height <= width {
                return Ok(([width, height], rects));
            }
        }
        width *= 2;
    }
    Err(format!(
        "sprites do not fit in {MAX_SIDE}x{MAX_SIDE}; split the pack"
    ))
}

fn shelves(sizes: &[[u32; 2]], width: u32) -> Option<Vec<Rect>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(sizes[i][1]));
    let mut rects = vec![Rect::default(); sizes.len()];
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    for i in order {
        let [w, h] = sizes[i];
        if w > width {
            return None;
        }
        if x + w > width {
            (x, y) = (0, y + shelf + GAP);
            shelf = 0;
        }
        rects[i] = Rect { x, y, w, h };
        x += w + GAP;
        shelf = shelf.max(h);
    }
    Some(rects)
}

/// Give clear pixels the colour of a neighbour, so that filtering in the game
/// does not draw dark fringes.
pub fn bleed(w: usize, h: usize, px: &mut [[u8; 4]]) {
    let mut known: Vec<bool> = px.iter().map(|p| p[3] > 0).collect();
    for _ in 0..GAP / 2 {
        let before = known.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if before[i] {
                    continue;
                }
                let near = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ];
                if let Some(j) = near.into_iter().flatten().find(|&j| before[j]) {
                    px[i] = [px[j][0], px[j][1], px[j][2], 0];
                    known[i] = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_sprites_never_touch() {
        let sizes: Vec<[u32; 2]> = (0..40)
            .map(|i| [64 + i * 7 % 200, 50 + i * 13 % 300])
            .collect();
        let ([w, h], rects) = arrange(&sizes).unwrap();
        for (i, a) in rects.iter().enumerate() {
            assert_eq!([a.w, a.h], sizes[i]);
            assert!(a.x + a.w <= w && a.y + a.h <= h);
            for b in &rects[..i] {
                let apart = a.x >= b.x + b.w + GAP
                    || b.x >= a.x + a.w + GAP
                    || a.y >= b.y + b.h + GAP
                    || b.y >= a.y + a.h + GAP;
                assert!(apart, "{a:?} touches {b:?}");
            }
        }
        assert!(arrange(&[[5000, 10]]).is_err());
    }

    #[test]
    fn trimming_keeps_the_feet_in_place() {
        let dot = |x: usize, y: usize| {
            let mut data = vec![[0.0; 4]; 100];
            data[y * 10 + x] = [1.0; 4];
            Pixels { w: 10, h: 10, data }
        };
        let mut frames = [dot(3, 2), dot(6, 7)];
        // The feet are 5 from the left and 3 from the bottom: x 5, y 7.
        assert_eq!(trim(&mut frames, [5, 3]).unwrap(), [2, 1]);
        assert_eq!((frames[0].w, frames[0].h), (4, 6));
        assert_eq!(frames[1].data[5 * 4 + 3], [1.0; 4]);
        assert!(
            trim(&mut [dot(0, 5)], [5, 3]).is_err(),
            "cut off at the edge"
        );
    }

    #[test]
    fn shrinking_keeps_edge_colour_and_brushing_keeps_edges() {
        // Left half opaque red, right half clear.
        let red_half: Vec<u8> = (0..64)
            .flat_map(|i| if i % 8 < 3 { [200, 0, 0, 255] } else { [0; 4] })
            .collect();
        let small = Pixels::from_srgb(8, 8, &red_half)
            .brush(2)
            .shrink(2)
            .to_srgb();
        assert_eq!(small[0], [200, 0, 0, 255]);
        assert_eq!(
            small[1],
            [200, 0, 0, 128],
            "half covered, but still full red"
        );
        assert_eq!(small[2], [0; 4]);
    }
}
