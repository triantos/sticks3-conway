//! Active-low button timing, independent of GPIO and the device clock.
const DEBOUNCE_MS: u64 = 25;
const HOLD_MS: u64 = 550;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Tap,
    Hold,
}

#[derive(Default)]
pub struct Button {
    down: Option<u64>,
    released: Option<u64>,
    immediate: bool,
    hold_sent: bool,
}

impl Button {
    pub fn on_threshold() -> Self {
        Self {
            immediate: true,
            ..Self::default()
        }
    }

    pub fn on_release() -> Self {
        Self::default()
    }

    pub fn poll(&mut self, low: bool, now: u64) -> Option<Press> {
        if low {
            let start = *self.down.get_or_insert(now);
            self.released = None;
            if self.immediate && !self.hold_sent && now - start >= HOLD_MS {
                self.hold_sent = true;
                return Some(Press::Hold);
            }
        } else if let Some(start) = self.down {
            let end = *self.released.get_or_insert(now);
            if now - end >= DEBOUNCE_MS {
                self.down = None;
                let sent = core::mem::take(&mut self.hold_sent);
                // Use the first release sample, excluding the debounce delay.
                // A release can be the first poll past the hold threshold.
                if !sent && end - start >= DEBOUNCE_MS {
                    return Some(if end - start >= HOLD_MS {
                        Press::Hold
                    } else {
                        Press::Tap
                    });
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_hold_fires_once_even_with_release_bounce() {
        let mut key = Button::on_threshold();
        assert_eq!(key.poll(true, 100), None);
        assert_eq!(key.poll(true, 649), None);
        assert_eq!(key.poll(true, 650), Some(Press::Hold));
        assert_eq!(key.poll(true, 1800), None);
        assert_eq!(key.poll(false, 1810), None);
        assert_eq!(key.poll(true, 1820), None);
        assert_eq!(key.poll(false, 1830), None);
        assert_eq!(key.poll(false, 1855), None);
        assert_eq!(key.poll(true, 2000), None);
        assert_eq!(key.poll(true, 2551), Some(Press::Hold));
    }

    #[test]
    fn release_before_threshold_stays_a_tap() {
        let mut key = Button::on_threshold();
        assert_eq!(key.poll(true, 0), None);
        assert_eq!(key.poll(false, 549), None);
        assert_eq!(key.poll(false, 574), Some(Press::Tap));
    }

    #[test]
    fn release_can_be_first_sample_after_threshold() {
        let mut key = Button::on_threshold();
        key.poll(true, 0);
        key.poll(true, 540);
        assert_eq!(key.poll(false, 555), None);
        assert_eq!(key.poll(false, 580), Some(Press::Hold));
    }

    #[test]
    fn key2_still_waits_for_release() {
        let mut key = Button::on_release();
        key.poll(true, 0);
        assert_eq!(key.poll(true, 600), None);
        assert_eq!(key.poll(false, 700), None);
        assert_eq!(key.poll(false, 725), Some(Press::Hold));
    }
}
