use crate::capture::Frame;
use std::time::{Duration, Instant};
use ytvg_core::Config;

pub(crate) struct Signature {
    hash: u64,
    pixels: Vec<[u8; 3]>,
    // Strong, narrow light/dark strokes, sampled in the same order as pixels.
    strokes: Vec<i8>,
}

impl Signature {
    pub fn sample(frame: &Frame) -> Self {
        let (w, h) = (frame.rect.w, frame.rect.h);
        // Average a 9x8 grid for dHash, retaining the finer samples too.
        // A small subtitle or a flat color change may leave all 64 bits intact.
        let nx = (w / 9).clamp(1, 48);
        let ny = (h / 8).clamp(1, 32);
        let mut pixels = Vec::with_capacity((nx * ny * 72) as usize);
        let mut strokes = Vec::with_capacity(pixels.capacity());
        let luma = |[r, g, b]: [u8; 3]| (3 * i32::from(r) + 6 * i32::from(g) + i32::from(b)) / 10;
        let mut hash = 0;
        for row in 0..8 {
            let mut previous = 0;
            for col in 0..9 {
                let mut luminance = 0;
                for dy in 0..ny {
                    let y = ((row * ny + dy) * 2 + 1) * h / (16 * ny);
                    for dx in 0..nx {
                        let x = ((col * nx + dx) * 2 + 1) * w / (18 * nx);
                        let rgb = frame.rgb(x, y);
                        pixels.push(rgb);
                        let center = luma(rgb);
                        luminance += center;
                        let peak = |a: i32, b: i32| {
                            if center > a.max(b) + 48 {
                                1
                            } else if center < a.min(b) - 48 {
                                -1
                            } else {
                                0
                            }
                        };
                        let mut stroke = peak(
                            luma(frame.rgb((x - 3).max(0), y)),
                            luma(frame.rgb((x + 3).min(w - 1), y)),
                        );
                        if stroke == 0 {
                            stroke = peak(
                                luma(frame.rgb(x, (y - 3).max(0))),
                                luma(frame.rgb(x, (y + 3).min(h - 1))),
                            );
                        }
                        strokes.push(stroke);
                    }
                }
                if col != 0 {
                    hash = hash << 1 | u64::from(previous > luminance + 3 * nx * ny);
                }
                previous = luminance;
            }
        }
        Self {
            hash,
            pixels,
            strokes,
        }
    }

    fn stable_strokes(&self, next: &Self) -> bool {
        let mut count = 0;
        let mut changed = 0;
        for (&a, &b) in self.strokes.iter().zip(&next.strokes) {
            if a != 0 || b != 0 {
                count += 1;
                changed += usize::from(a != b);
            }
        }
        count >= 12 && changed * 5 <= count
    }

    fn differs(&self, other: &Self, threshold: u32) -> bool {
        let threshold = threshold.clamp(1, 64);
        if (self.hash ^ other.hash).count_ones() >= threshold
            || self.pixels.len() != other.pixels.len()
        {
            return true;
        }
        let required = (self.pixels.len() * threshold as usize / 30_000).max(1);
        self.pixels
            .iter()
            .zip(&other.pixels)
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) >= 20))
            .take(required)
            .count()
            >= required
    }
}

struct Pending {
    first: Instant,
    last: Instant,
    image: Signature,
}

#[derive(Default)]
pub(crate) struct Gate {
    sent: Option<Signature>,
    pending: Option<Pending>,
    motion_sample: Option<Instant>,
}

impl Gate {
    /// The caller commits only after successful OCR or encoding, so errors retry.
    pub fn ready(&mut self, image: Signature, cfg: &Config, now: Instant) -> Option<Signature> {
        let Some(sent) = &self.sent else {
            return Some(image);
        };
        if !sent.differs(&image, cfg.sensitivity) {
            self.pending = None;
            self.motion_sample = None;
            return None;
        }
        let wait = Duration::from_millis(cfg.debounce_ms);
        if wait.is_zero() {
            return Some(image);
        }
        let local = cfg.engine != "vision";
        if local && let Some(previous) = self.motion_sample {
            // Once continuous motion is established, sample at most once per
            // debounce period until a frame settles. Don't restart a multi-tick
            // wait for every new position of the same moving line.
            if now.duration_since(previous) < wait {
                return None;
            }
            self.motion_sample = Some(now);
            return Some(image);
        }
        if let Some(pending) = &mut self.pending {
            // Keep the more conservative request cadence for remote vision. Local
            // OCR can follow moving labels even when every frame is different.
            let deadline = if local {
                wait.max(Duration::from_millis(300))
            } else {
                wait.saturating_mul(3).max(Duration::from_millis(900))
            };
            let changing = pending.image.differs(&image, cfg.sensitivity);
            if now.duration_since(pending.first) >= deadline {
                if local && changing {
                    self.motion_sample = Some(now);
                }
                return Some(image);
            }
            if changing && !(local && pending.image.stable_strokes(&image)) {
                pending.last = now;
                pending.image = image;
            } else if now.duration_since(pending.last) >= wait {
                return Some(image);
            }
        } else {
            self.pending = Some(Pending {
                first: now,
                last: now,
                image,
            });
        }
        None
    }

    pub fn commit(&mut self, image: Signature) {
        self.sent = Some(image);
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(level: u8) -> Signature {
        Signature {
            hash: 0,
            pixels: vec![[level; 3]; 1024],
            strokes: vec![],
        }
    }

    #[test]
    fn stable_strokes_survive_brightness_animation_and_motion_is_bounded() -> anyhow::Result<()> {
        let mut gate = Gate::default();
        let rect = ytvg_core::Rect {
            x: -500,
            y: 0,
            w: 500,
            h: 100,
        };
        let sample = |x, paper| -> anyhow::Result<_> {
            Ok(Signature::sample(&Frame::sample(
                rect,
                "HELLO WORLD",
                x,
                36,
                0,
                paper,
            )?))
        };
        let cfg = Config::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        gate.commit(Signature::sample(&Frame::synthetic(rect, " ")?));
        assert!(gate.ready(sample(30, 255)?, &cfg, start).is_none());
        let still = gate.ready(sample(30, 205)?, &cfg, at(180)).unwrap();
        gate.commit(still);
        assert!(gate.ready(sample(45, 215)?, &cfg, at(200)).is_none());
        assert!(gate.ready(sample(60, 225)?, &cfg, at(380)).is_none());
        assert!(gate.ready(sample(75, 235)?, &cfg, at(560)).is_some());
        Ok(())
    }

    #[test]
    fn sustained_local_motion_tracks_each_tick_then_resumes_debounce() {
        let mut gate = Gate::default();
        let cfg = Config::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        gate.commit(flat(0));
        assert!(gate.ready(flat(40), &cfg, at(350)).is_none());
        let moving = gate.ready(flat(80), &cfg, at(700)).unwrap();
        gate.commit(moving);
        assert!(gate.ready(flat(120), &cfg, at(750)).is_none());
        let moving = gate.ready(flat(150), &cfg, at(1050)).unwrap();
        gate.commit(moving);
        assert!(gate.ready(flat(150), &cfg, at(1400)).is_none());
        assert!(gate.ready(flat(200), &cfg, at(1750)).is_none());
    }

    #[test]
    fn debounce_cancels_transients_and_emits_animation() {
        let mut gate = Gate::default();
        let cfg = Config {
            debounce_ms: 180,
            engine: "vision".into(),
            ..Config::default()
        };
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let first = gate.ready(flat(0), &cfg, start).unwrap();
        gate.commit(first);
        assert!(gate.ready(flat(0), &cfg, at(1)).is_none());
        assert!(gate.ready(flat(100), &cfg, at(10)).is_none());
        assert!(gate.ready(flat(0), &cfg, at(200)).is_none());
        assert!(gate.ready(flat(100), &cfg, at(210)).is_none());
        assert!(gate.ready(flat(100), &cfg, at(389)).is_none());
        let stable = gate.ready(flat(100), &cfg, at(390)).unwrap();
        gate.commit(stable);
        for (ms, level) in [(400, 10), (700, 50), (1000, 200)] {
            assert!(gate.ready(flat(level), &cfg, at(ms)).is_none());
        }
        assert!(gate.ready(flat(50), &cfg, at(1300)).is_some());
    }
}
