//! The `panning` script: the frame times while the camera crosses the map.

use super::*;

/// The frames allowed while the camera pans at full speed over the late game of
/// `panning`, on this PC, held to the screen's refresh (16.7 ms): the median
/// shows every object placed again every tick (25.6 ms before that was fixed);
/// the others show the spikes, road meshes built again for the whole map a few
/// times a second. A frame that just misses the refresh takes 33.3 ms, so the
/// spikes are counted above that. Each step judges all the frames of the pan so
/// far: taken alone, a leg over a busy part of the map runs higher.
const PAN_MEDIAN_MS: f64 = 20.0;
const PAN_P99_MS: f64 = 50.0;
const PAN_WORST_MS: f64 = 150.0;
const PAN_SPIKE_MS: f64 = 50.0;
const PAN_SPIKES_SHARE: f64 = 0.01;

/// GFX-VIEW-3.2: the arrow keys held, the camera crossing the map at full
/// speed: the frames stay short and the camera moves. A late game of computer
/// players at speed 3 (`crates/viewer/tests/play.rs`).
pub fn panning() -> Vec<Step> {
    let pan = |name, code, key| {
        step(
            name,
            vec![Act::Hold(code, key, 400)],
            10,
            Box::new(|v: &PlayView, _: &Named| {
                let mut frames = v.held_frames.to_vec();
                if frames.len() < 300 {
                    return Err(format!("{} frames were timed", frames.len()));
                }
                frames.sort_by(f64::total_cmp);
                let at = |q: f64| frames[((frames.len() - 1) as f64 * q).round() as usize];
                let (p99, worst) = (at(0.99), at(1.0));
                let spikes = frames.iter().filter(|&&ms| ms > PAN_SPIKE_MS).count();
                let share = spikes as f64 / frames.len() as f64;
                info!(
                    "play: {} frames panning: median {:.1} ms, p99 {p99:.1} ms, worst {worst:.1} ms, \
                     {spikes} over {PAN_SPIKE_MS} ms",
                    frames.len(),
                    at(0.5)
                );
                if at(0.5) > PAN_MEDIAN_MS
                    || p99 > PAN_P99_MS
                    || worst > PAN_WORST_MS
                    || share > PAN_SPIKES_SHARE
                {
                    return Err(format!(
                        "panning is slow: median {:.1} ms (limit {PAN_MEDIAN_MS}), p99 {p99:.1} ms \
                         (limit {PAN_P99_MS}), worst {worst:.1} ms (limit {PAN_WORST_MS}), {spikes} of \
                         {} frames over {PAN_SPIKE_MS} ms (limit {:.0} %)",
                        at(0.5),
                        frames.len(),
                        PAN_SPIKES_SHARE * 100.0
                    ));
                }
                Ok(())
            }),
        )
    };
    vec![
        pan(
            "panning right at full speed stays smooth (GFX-VIEW-3.2)",
            KeyCode::ArrowRight,
            Key::ArrowRight,
        ),
        pan(
            "panning down at full speed stays smooth (GFX-VIEW-3.2)",
            KeyCode::ArrowDown,
            Key::ArrowDown,
        ),
        pan(
            "panning left at full speed stays smooth (GFX-VIEW-3.2)",
            KeyCode::ArrowLeft,
            Key::ArrowLeft,
        ),
    ]
}
