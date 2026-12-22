//! Frame timing. Once started it needs no input, so that phones and browsers can run it.
//! Results appear on screen and in the log as `BENCH` lines.

use bevy::prelude::*;
use bevy::time::Real;

use crate::{Camera, SimCost};

const WARM_UP: f32 = 3.0;
const SAMPLE: f32 = 10.0;

#[derive(Resource, Default)]
pub struct Bench {
    phase: usize,
    elapsed: f32,
    frames_ms: Vec<f32>,
    pub report: String,
}

/// Grass and meadow.
pub const GROUND: [[u8; 3]; 2] = [[122, 158, 84], [164, 178, 84]];
/// Close up, then the whole map: few sprites drawn large, then all of them.
const PHASES: [&str; 2] = ["near", "far"];

impl Bench {
    pub fn finished(&self) -> bool {
        self.phase >= PHASES.len()
    }
}

/// Mean fps, and the frame times that half and 99% of frames came in under.
fn summarise(frames_ms: &mut [f32]) -> (f32, f32, f32) {
    frames_ms.sort_by(f32::total_cmp);
    let n = frames_ms.len();
    let mean = frames_ms.iter().sum::<f32>() / n as f32;
    (
        1000.0 / mean,
        frames_ms[n / 2],
        frames_ms[(n * 99 / 100).min(n - 1)],
    )
}

pub fn run(
    time: Res<Time<Real>>,
    mut bench: ResMut<Bench>,
    mut camera: ResMut<Camera>,
    mut cost: ResMut<SimCost>,
) {
    if bench.finished() {
        return;
    }
    if bench.elapsed == 0.0 {
        camera.show_all = bench.phase == 1;
    }
    bench.elapsed += time.delta_secs();
    if bench.elapsed < WARM_UP {
        *cost = SimCost::default();
        return;
    }
    bench.frames_ms.push(time.delta_secs() * 1000.0);
    if bench.elapsed < WARM_UP + SAMPLE {
        return;
    }
    let mut frames = std::mem::take(&mut bench.frames_ms);
    let (fps, p50, p99) = summarise(&mut frames);
    let line = format!(
        "{} fps={fps:.1} p50={p50:.2}ms p99={p99:.2}ms frames={} sim_tick={:.0}us",
        PHASES[bench.phase],
        frames.len(),
        cost.mean_us()
    );
    info!("BENCH {line}");
    bench.report.push_str(&line);
    bench.report.push('\n');
    bench.phase += 1;
    bench.elapsed = 0.0;
    if bench.finished() {
        camera.show_all = false;
        info!("BENCH done");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn summary_reports_mean_median_and_tail() {
        let mut frames = vec![10.0; 98];
        frames.extend([110.0, 110.0]);
        let (fps, p50, p99) = super::summarise(&mut frames);
        assert!((fps - 1000.0 / 12.0).abs() < 0.01);
        assert_eq!((p50, p99), (10.0, 110.0));
    }
}
