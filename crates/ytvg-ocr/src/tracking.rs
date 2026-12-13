use ytvg_core::{Rect, TextBlock};

/// Keep only the last delivered frame. Comparing against it (not the last raw
/// observation) lets a slow pan accumulate past the jitter tolerance.
#[derive(Default)]
pub(super) struct Tracker {
    last: Option<Vec<TextBlock>>,
    confirming: bool,
}

impl Tracker {
    pub fn confirming(&self) -> bool {
        self.confirming
    }

    pub fn update(&mut self, mut blocks: Vec<TextBlock>, debounce: bool) -> Option<Vec<TextBlock>> {
        if let Some(last) = &self.last {
            let mut used = vec![false; last.len()];
            let mut matched = 0;
            for block in &mut blocks {
                // One-to-one association matters for repeated UI labels. Do
                // not smooth a different string, even a one-digit change.
                let nearest = last
                    .iter()
                    .enumerate()
                    .filter(|(i, old)| !used[*i] && old.text == block.text)
                    .min_by_key(|(_, old)| displacement(old.rect, block.rect));
                let Some((index, old)) = nearest else {
                    continue;
                };
                let delta = displacement(old.rect, block.rect);
                let line = old.rect.h.min(old.rect.w) as u32;
                if delta > line.clamp(8, 64) {
                    continue;
                }
                used[index] = true;
                matched += 1;
                if delta <= (line / 10).clamp(1, 3) {
                    block.rect = old.rect;
                }
                if similar(old.bg_color, block.bg_color, 32)
                    && similar(old.fg_color, block.fg_color, 48)
                {
                    block.bg_color = old.bg_color;
                    block.fg_color = old.fg_color;
                }
            }
            // A single missed line during animation should not flash a hole
            // in the overlay. New dialogue and scene changes pass immediately.
            if debounce && !self.confirming && matched == blocks.len() && blocks.len() < last.len()
            {
                self.confirming = true;
                return None;
            }
            self.confirming = false;
            if *last == blocks {
                return None;
            }
        }
        self.last = Some(blocks.clone());
        Some(blocks)
    }
}

fn displacement(a: Rect, b: Rect) -> u32 {
    a.x.abs_diff(b.x)
        .max(a.y.abs_diff(b.y))
        .max((a.x + a.w).abs_diff(b.x + b.w))
        .max((a.y + a.h).abs_diff(b.y + b.h))
}

fn similar(a: u32, b: u32, tolerance: u8) -> bool {
    a.to_be_bytes()
        .into_iter()
        .zip(b.to_be_bytes())
        .all(|(a, b)| a.abs_diff(b) <= tolerance)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(x: i32) -> TextBlock {
        TextBlock {
            rect: Rect {
                x,
                y: -53,
                w: 110,
                h: 24,
            },
            text: "42".into(),
            bg_color: 0x202020,
            fg_color: 0xffffff,
        }
    }

    #[test]
    fn jitter_is_suppressed_but_motion_and_new_digits_pass() {
        let mut tracker = Tracker::default();
        let first = vec![item(-500), item(-300)];
        assert_eq!(tracker.update(first.clone(), true), Some(first));
        let mut jitter = item(-298);
        jitter.bg_color = 0x282930;
        assert!(tracker.update(vec![item(-501), jitter], true).is_none());
        let moved = vec![item(-496), item(-296)];
        assert_eq!(tracker.update(moved.clone(), true), Some(moved));
        let mut changed = item(-496);
        changed.text = "43".into();
        assert!(tracker.update(vec![changed], true).is_some());
        assert!(tracker.update(vec![item(130)], true).is_some());
    }

    #[test]
    fn confirms_loss_only_once_and_handles_recovery() {
        let mut tracker = Tracker::default();
        tracker.update(vec![item(10), item(200)], true);
        assert!(tracker.update(vec![item(200)], true).is_none());
        assert!(tracker.confirming());
        assert!(tracker.update(vec![item(10), item(200)], true).is_none());
        assert!(!tracker.confirming());
        assert!(tracker.update(vec![], true).is_none());
        assert_eq!(tracker.update(vec![], true), Some(vec![]));
        tracker.update(vec![item(10)], false);
        assert_eq!(tracker.update(vec![], false), Some(vec![]));
    }
}
