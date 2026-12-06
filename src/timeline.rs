use crate::data::Portfolio;
use chrono::{Days, NaiveDate};
use std::ops::RangeInclusive;

// Day cells are half open [day, day+1). A daily observation sits at its center.
pub struct Timeline {
    pub left: f64,
    pub span: f64,
    pub total: f64,
    axis_pixels: f64,
    // None keeps the entire archive fitted when the window is resized.
    day_spacing: Option<f64>,
    cursor: f64,
}

impl Timeline {
    pub const DEFAULT_PIXELS_PER_DAY: f64 = 4.5;

    pub fn new(days: i64) -> Self {
        let total = (days + 1) as f64;
        let span = 180_f64.min(total);
        Self {
            left: total - span,
            span,
            total,
            axis_pixels: span * Self::DEFAULT_PIXELS_PER_DAY,
            day_spacing: Some(Self::DEFAULT_PIXELS_PER_DAY),
            cursor: 1.,
        }
    }

    pub fn right(&self) -> f64 {
        self.left + self.span
    }

    pub fn go_to(&mut self, left: f64) {
        self.left = left.clamp(0., self.total - self.span);
    }

    pub fn pan(&mut self, pixels: f64) {
        self.go_to(self.left + pixels * self.span / self.axis_pixels);
    }

    pub fn resize(&mut self, axis_pixels: f64) {
        self.axis_pixels = axis_pixels.max(1.);
        let span = self.day_spacing.map_or(self.total, |spacing| {
            (self.axis_pixels / spacing).clamp(1., self.total)
        });
        let anchor = if self.total - self.right() < 0.01 {
            1.
        } else if self.left < 0.01 {
            0.
        } else {
            0.5
        };
        let left = self.left + (self.span - span) * anchor;
        self.span = span;
        self.go_to(left);
    }

    // Layout changes only change the pixel-to-day conversion. Both bounds and
    // the inspected date stay fixed when a panel opens or the phone rotates.
    pub fn fit_axis(&mut self, width: f64) {
        self.axis_pixels = width.max(1.);
        self.day_spacing = (self.span < self.total).then_some(self.axis_pixels / self.span);
    }

    pub fn latest_days(&mut self, days: f64) {
        self.set_interval((self.total - days).max(0.), self.total);
        self.cursor = 1.;
    }

    pub fn zoom_at(&mut self, factor: f64, fraction: f64) {
        if !factor.is_finite() || factor <= 0. || factor == 1. {
            return;
        }
        let anchor = fraction.clamp(0., 1.);
        let span = (self.span / factor).clamp(self.minimum_span(), self.total);
        let left = (self.left + (self.span - span) * anchor).clamp(0., self.total - span);
        self.set_interval(left, left + span);
    }

    fn minimum_span(&self) -> f64 {
        (self.axis_pixels / 20.).clamp(1., self.total)
    }

    pub fn zoom(&mut self, factor: f64) {
        if factor == 1. {
            return;
        }
        let span = (self.span / factor).clamp(self.minimum_span(), self.total);
        self.day_spacing = (span < self.total).then_some(self.axis_pixels / span);
        self.resize(self.axis_pixels);
    }

    pub fn fit_history(&mut self) {
        self.day_spacing = None;
        self.resize(self.axis_pixels);
    }

    pub fn reset_spacing(&mut self) {
        self.day_spacing = Some(Self::DEFAULT_PIXELS_PER_DAY);
        self.resize(self.axis_pixels);
    }

    pub fn move_start(&mut self, day: f64) {
        let right = self.right();
        self.set_interval(day.clamp(0., (right - self.minimum_span()).max(0.)), right);
    }

    pub fn move_end(&mut self, day: f64) {
        self.set_interval(
            self.left,
            day.clamp(
                (self.left + self.minimum_span()).min(self.total),
                self.total,
            ),
        );
    }

    fn set_interval(&mut self, left: f64, right: f64) {
        self.left = left;
        self.span = right - left;
        self.day_spacing = (self.span < self.total).then_some(self.axis_pixels / self.span);
    }

    pub fn days(&self) -> RangeInclusive<i64> {
        // Include the day centers inside the visible interval. A one-day window
        // at a fractional position can contain exactly one observation.
        let last = self.total as i64 - 1;
        let a = ((self.left - 0.5).ceil() as i64).clamp(0, last);
        let b = ((self.right() - 0.5).floor() as i64).clamp(a, last);
        a..=b
    }

    pub fn inspected(&self) -> i64 {
        let days = self.days();
        days.start() + ((days.end() - days.start()) as f64 * self.cursor).round() as i64
    }

    pub fn reveal(&mut self, day: i64) {
        if !self.days().contains(&day) {
            self.go_to(day as f64 + 0.5 - self.span / 2.);
        }
        self.inspect(day);
    }

    pub fn inspect(&mut self, day: i64) {
        let days = self.days();
        let length = days.end() - days.start();
        if length > 0 {
            self.cursor = ((day - days.start()) as f64 / length as f64).clamp(0., 1.);
        }
    }

    pub fn dates(&self, data: &Portfolio) -> (NaiveDate, NaiveDate) {
        let days = self.days();
        (
            data.start + Days::new(*days.start() as u64),
            data.start + Days::new(*days.end() as u64),
        )
    }

    pub fn fraction(&self, day_center: f64) -> f32 {
        ((day_center - self.left) / self.span) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_preserves_density_and_reaches_both_ends() {
        let mut t = Timeline::new(3651);
        t.resize(900.);
        assert_eq!(t.span, 200.);
        assert_eq!(t.inspected(), 3651);
        t.pan(-45.);
        assert_eq!(t.inspected(), 3641);
        t.go_to(-100.);
        assert_eq!(t.days(), 0..=199);
        t.resize(450.);
        assert_eq!(t.days(), 0..=99);
        t.inspect(49);
        t.pan(45.);
        assert_eq!(t.inspected(), 59);
        t.go_to(t.total);
        t.zoom(2.);
        t.resize(450.);
        assert_eq!(t.days(), 3602..=3651);
    }
    #[test]
    fn zoom_reaches_ten_years_and_remains_fitted_across_resizes() {
        let mut t = Timeline::new(3651);
        t.resize(800.);
        for _ in 0..20 {
            t.zoom(1. / 1.4);
        }
        assert_eq!(t.days(), 0..=3651);
        assert_eq!(t.span, t.total);
        t.resize(430.);
        assert_eq!(t.span, t.total);
        t.zoom(2.);
        assert_eq!(t.span, 1826.);
        assert_eq!(t.right(), t.total);
        t.fit_history();
        t.pan(400.);
        assert_eq!(t.left, 0.);
        t.reset_spacing();
        assert!(t.span < 100.);
    }

    #[test]
    fn dragging_either_edge_keeps_the_opposite_edge_in_place() {
        let mut t = Timeline::new(3651);
        t.resize(900.);
        t.go_to(500.);
        t.move_start(100.);
        assert_eq!((t.left, t.right()), (100., 700.));
        t.move_end(2200.);
        assert_eq!((t.left, t.right()), (100., 2200.));
        t.move_start(-50.);
        t.move_end(t.total + 20.);
        t.resize(700.);
        assert_eq!(t.days(), 0..=3651);
        t.move_start(t.total + 100.);
        assert_eq!(t.right(), t.total);
        assert_eq!(t.span, t.minimum_span());
    }

    #[test]
    fn event_navigation_preserves_zoom_and_visible_position() {
        let mut t = Timeline::new(3651);
        t.resize(900.);
        let span = t.span;
        t.reveal(28);
        assert_eq!((t.inspected(), t.span), (28, span));
        let left = t.left;
        t.reveal(42);
        assert_eq!((t.inspected(), t.left), (42, left));
        t.reveal(3651);
        assert_eq!((t.inspected(), t.span), (3651, span));
    }

    #[test]
    fn compact_range_and_pinch_anchor_survive_layout_changes() {
        let mut t = Timeline::new(3651);
        t.latest_days(90.);
        t.fit_axis(320.);
        assert_eq!(t.span, 90.);
        assert_eq!(t.days(), 3562..=3651);
        t.go_to(1000.);
        t.inspect(1040);
        t.fit_axis(720.);
        assert_eq!((t.left, t.span, t.inspected()), (1000., 90., 1040));
        let midpoint = t.left + 0.3 * t.span;
        t.zoom_at(2., 0.3);
        assert_eq!(t.span, 45.);
        assert_eq!(midpoint, t.left + 0.3 * t.span);
        t.fit_history();
        t.fit_axis(320.);
        assert_eq!(t.days(), 0..=3651);
    }

    #[test]
    fn short_snapshots_and_fractional_pans_stay_in_bounds() {
        let mut t = Timeline::new(0);
        t.resize(1000.);
        t.pan(1000.);
        assert_eq!(t.days(), 0..=0);
        let mut t = Timeline::new(90);
        t.resize(45.);
        t.go_to(8.8);
        assert_eq!(t.days(), 9..=18);
    }
}
