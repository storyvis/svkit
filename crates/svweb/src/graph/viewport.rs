//! Pure world/screen transform and viewport operations.

use super::geometry::{Point, Rect, Size};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GraphViewport {
    pub offset: Point,
    pub zoom: f64,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self {
            offset: Point::default(),
            zoom: 1.0,
        }
    }
}

impl GraphViewport {
    pub const MIN_ZOOM: f64 = 0.2;
    pub const MAX_ZOOM: f64 = 4.0;

    pub fn world_to_screen(self, point: Point) -> Point {
        Point::new(
            point.x * self.zoom + self.offset.x,
            point.y * self.zoom + self.offset.y,
        )
    }

    pub fn screen_to_world(self, point: Point) -> Point {
        Point::new(
            (point.x - self.offset.x) / self.zoom,
            (point.y - self.offset.y) / self.zoom,
        )
    }

    pub fn pan_by(&mut self, delta: Point) {
        self.offset.x += delta.x;
        self.offset.y += delta.y;
    }

    /// Pinch and translate together, preserving the world point beneath the
    /// previous midpoint. Coordinates are local to the canvas.
    pub fn pinch(&mut self, previous: (Point, Point), current: (Point, Point)) {
        let midpoint = |(a, b): (Point, Point)| Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        let distance = |(a, b): (Point, Point)| (a.x - b.x).hypot(a.y - b.y);
        let before = midpoint(previous);
        let after = midpoint(current);
        let old_distance = distance(previous);
        if old_distance > 1.0 {
            self.zoom_at(distance(current) / old_distance, before);
        }
        self.pan_by(Point::new(after.x - before.x, after.y - before.y));
    }

    /// Zoom while preserving the world point under `screen_anchor`.
    pub fn zoom_at(&mut self, factor: f64, screen_anchor: Point) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let world_anchor = self.screen_to_world(screen_anchor);
        self.zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        self.offset = Point::new(
            screen_anchor.x - world_anchor.x * self.zoom,
            screen_anchor.y - world_anchor.y * self.zoom,
        );
    }

    pub fn fit(bounds: Rect, viewport: Size, padding: f64) -> Self {
        if bounds.size.width <= 0.0
            || bounds.size.height <= 0.0
            || viewport.width <= 0.0
            || viewport.height <= 0.0
        {
            return Self::default();
        }
        let available_width = (viewport.width - padding * 2.0).max(1.0);
        let available_height = (viewport.height - padding * 2.0).max(1.0);
        let zoom = (available_width / bounds.size.width)
            .min(available_height / bounds.size.height)
            .clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let scaled_width = bounds.size.width * zoom;
        let scaled_height = bounds.size.height * zoom;
        Self {
            zoom,
            offset: Point::new(
                (viewport.width - scaled_width) * 0.5 - bounds.origin.x * zoom,
                (viewport.height - scaled_height) * 0.5 - bounds.origin.y * zoom,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn transforms_round_trip() {
        let viewport = GraphViewport {
            offset: Point::new(30.0, -12.0),
            zoom: 1.75,
        };
        let world = Point::new(40.0, 90.0);
        let actual = viewport.screen_to_world(viewport.world_to_screen(world));
        close(actual.x, world.x);
        close(actual.y, world.y);
    }

    #[test]
    fn pinch_preserves_midpoint_and_translates() {
        let mut viewport = GraphViewport::default();
        viewport.pinch(
            (Point::new(0.0, 0.0), Point::new(100.0, 0.0)),
            (Point::new(10.0, 20.0), Point::new(210.0, 20.0)),
        );
        close(viewport.zoom, 2.0);
        let point = viewport.world_to_screen(Point::new(50.0, 0.0));
        close(point.x, 110.0);
        close(point.y, 20.0);
    }

    #[test]
    fn pinch_with_coincident_fingers_keeps_viewport_finite() {
        let mut viewport = GraphViewport::default();
        viewport.pinch(
            (Point::new(5.0, 5.0), Point::new(5.0, 5.0)),
            (Point::new(10.0, 10.0), Point::new(10.0, 10.0)),
        );
        assert_eq!(viewport.zoom, 1.0);
        assert!(viewport.offset.x.is_finite() && viewport.offset.y.is_finite());
    }

    #[test]
    fn zoom_is_anchored_and_clamped() {
        let mut viewport = GraphViewport::default();
        let anchor = Point::new(300.0, 200.0);
        let before = viewport.screen_to_world(anchor);
        viewport.zoom_at(100.0, anchor);
        let after = viewport.screen_to_world(anchor);
        assert_eq!(viewport.zoom, GraphViewport::MAX_ZOOM);
        close(before.x, after.x);
        close(before.y, after.y);
    }

    #[test]
    fn fit_centers_bounds() {
        let viewport = GraphViewport::fit(
            Rect::new(100.0, 50.0, 400.0, 200.0),
            Size::new(1000.0, 600.0),
            100.0,
        );
        let top_left = viewport.world_to_screen(Point::new(100.0, 50.0));
        let bottom_right = viewport.world_to_screen(Point::new(500.0, 250.0));
        close(top_left.x, 100.0);
        close(bottom_right.x, 900.0);
        close(top_left.y + bottom_right.y, 600.0);
    }
}
