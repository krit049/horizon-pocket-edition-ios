//! Track total drag distance separately from per-event scroll deltas.
/// Scroll only enough to reveal the selected row, retaining the current offset.
pub(super) fn reveal(scroll: f32, row: [f32; 4], view: [f32; 3]) -> f32 {
    let [top, bottom, maximum] = view;
    let adjustment = if row[1] < top {
        row[1] - top
    } else if row[1] + row[3] > bottom {
        row[1] + row[3] - bottom
    } else {
        0.0
    };
    (scroll + adjustment).clamp(0.0, maximum.max(0.0))
}
pub(super) struct Drag {
    origin: [f64; 2],
    previous_y: f64,
    pub(super) moved: bool,
    previous_t: Option<std::time::Instant>,
    velocity: f32,
}

impl Drag {
    pub(super) fn new(x: f64, y: f64) -> Self {
        Self {
            origin: [x, y],
            previous_y: y,
            moved: false,
            previous_t: None,
            velocity: 0.0,
        }
    }

    pub(super) fn origin_y(&self) -> f64 {
        self.origin[1]
    }

    pub(super) fn update(&mut self, x: f64, y: f64, density: f64) -> f32 {
        let density = density.max(0.01);
        self.moved |= (x - self.origin[0]).hypot(y - self.origin[1]) > 12.0 * density;
        let delta = if self.moved {
            ((self.previous_y - y) / density) as f32
        } else {
            0.0
        };
        // The flick's speed, smoothed: the list glides with it after the release.
        let now = std::time::Instant::now();
        if let Some(then) = self.previous_t {
            let dt = now.duration_since(then).as_secs_f32();
            if dt > 0.0005 && delta != 0.0 {
                let instant = (delta / dt).clamp(-9000.0, 9000.0);
                self.velocity = if self.velocity == 0.0 {
                    instant
                } else {
                    self.velocity * 0.7 + instant * 0.3
                };
            }
        }
        self.previous_t = Some(now);
        self.previous_y = y;
        delta
    }

    /// The speed to glide with after the release (density points a second, the scroll's
    /// own sign): none when the finger rested before lifting.
    pub(super) fn release_velocity(&self) -> f32 {
        let rested = self
            .previous_t
            .is_none_or(|then| then.elapsed().as_secs_f32() > 0.08);
        if !self.moved || rested {
            0.0
        } else {
            self.velocity.clamp(-6000.0, 6000.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_scroll_reveals_rows_in_both_directions_and_stops_at_bounds() {
        assert_eq!(
            reveal(0.0, [0.0, 350.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            10.0
        );
        assert_eq!(
            reveal(200.0, [0.0, 80.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            180.0
        );
        assert_eq!(
            reveal(20.0, [0.0, 150.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            20.0
        );
        assert_eq!(
            reveal(490.0, [0.0, 700.0, 100.0, 60.0], [100.0, 400.0, 500.0]),
            500.0
        );
    }

    #[test]
    fn slow_vertical_drag_crosses_the_total_threshold() {
        let mut drag = Drag::new(100.0, 300.0);
        for y in [297.0, 294.0, 291.0, 288.0] {
            assert_eq!(drag.update(100.0, y, 1.0), 0.0);
        }
        assert_eq!(drag.update(100.0, 285.0, 1.0), 3.0);
        assert!(drag.moved);
        assert_eq!(drag.origin_y(), 300.0);
        assert_eq!(drag.update(100.0, 290.0, 1.0), -5.0);
    }

    #[test]
    fn density_scales_threshold_and_scroll_together() {
        let mut drag = Drag::new(200.0, 600.0);
        assert_eq!(drag.update(200.0, 580.0, 2.0), 0.0);
        assert_eq!(drag.update(200.0, 570.0, 2.0), 5.0);
        assert!(drag.moved);
    }

    #[test]
    fn a_drag_that_never_moved_releases_no_velocity() {
        let drag = Drag::new(200.0, 600.0);
        assert_eq!(drag.release_velocity(), 0.0);
    }
}
