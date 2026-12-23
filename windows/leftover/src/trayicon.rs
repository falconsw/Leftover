//! What the tray icon draws: the app's mark, or a ring at the level of the busiest account.

use tauri::image::Image;

const SIZE: u32 = 32;
/// Samples per pixel along each axis, for smooth edges.
const SAMPLES: u32 = 4;

const AMPLE: [f64; 3] = [52.0, 211.0, 153.0];
const WATCH: [f64; 3] = [255.0, 204.0, 0.0];
const CRITICAL: [f64; 3] = [255.0, 69.0, 58.0];

pub fn logo() -> Image<'static> {
    Image::from_bytes(include_bytes!("../icons/32x32.png")).expect("the bundled icon is a PNG")
}

pub fn color(used: f64, watch: f64, critical: f64, ramp: bool) -> [f64; 3] {
    if ramp {
        let blend = |a: [f64; 3], b: [f64; 3], t: f64| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
        return if used < watch { blend(AMPLE, WATCH, used / watch) } else { blend(WATCH, CRITICAL, (used - watch) / (1.0 - watch).max(0.01)) };
    }
    if used >= critical { CRITICAL } else if used >= watch { WATCH } else { AMPLE }
}

/// A thick arc over a grey track that reads on light and dark taskbars alike.
pub fn ring(used: f64, remaining: bool, ink: [f64; 3]) -> Image<'static> {
    let used = used.clamp(0.0, 1.0);
    let level = if remaining { 1.0 - used } else { used };
    let (centre, outer, inner) = (SIZE as f64 / 2.0, 15.0, 8.5);
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (mut arc, mut track) = (0u32, 0u32);
            for s in 0..SAMPLES * SAMPLES {
                let dx = x as f64 + ((s % SAMPLES) as f64 + 0.5) / SAMPLES as f64 - centre;
                let dy = y as f64 + ((s / SAMPLES) as f64 + 0.5) / SAMPLES as f64 - centre;
                let distance = dx.hypot(dy);
                if distance > outer || distance < inner {
                    continue;
                }
                // Clockwise from twelve o'clock, 0–1
                let turn = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
                if turn < level { arc += 1 } else { track += 1 }
            }
            let total = (SAMPLES * SAMPLES) as f64;
            let (a, t) = (arc as f64 / total, track as f64 / total * 0.45);
            let alpha = a + t;
            for ink in ink {
                rgba.push(if alpha > 0.0 { ((ink * a + 140.0 * t) / alpha).round() as u8 } else { 0 });
            }
            rgba.push((alpha * 255.0).round() as u8);
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * SIZE + x) * 4) as usize;
        image.rgba()[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn the_arc_starts_at_the_top_and_runs_clockwise() {
        let image = ring(0.25, false, CRITICAL);
        assert_eq!(pixel(&image, 24, 7), [255, 69, 58, 255], "top right is filled");
        assert!(pixel(&image, 7, 7)[3] < 130, "top left is only track");
        assert_eq!(pixel(&image, 16, 16)[3], 0, "the middle is clear");
        let left = ring(0.25, true, CRITICAL);
        assert_eq!(pixel(&left, 7, 24)[3], 255, "what is left fills three quarters");
        assert!(pixel(&left, 7, 7)[3] < 130, "and stops at the used quarter");
    }

    #[test]
    fn colours_step_at_the_limits() {
        assert_eq!(color(0.49, 0.5, 0.7, false), AMPLE);
        assert_eq!(color(0.5, 0.5, 0.7, false), WATCH);
        assert_eq!(color(0.7, 0.5, 0.7, false), CRITICAL);
        assert_eq!(color(1.0, 0.5, 0.7, true), CRITICAL);
    }
}
