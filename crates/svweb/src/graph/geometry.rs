//! Pure graph geometry shared by renderers and interaction code.

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn right(self) -> f64 {
        self.origin.x + self.size.width
    }

    pub fn bottom(self) -> f64 {
        self.origin.y + self.size.height
    }

    pub fn contains(self, point: Point) -> bool {
        point.x >= self.origin.x
            && point.x <= self.right()
            && point.y >= self.origin.y
            && point.y <= self.bottom()
    }

    pub fn union(self, other: Self) -> Self {
        let left = self.origin.x.min(other.origin.x);
        let top = self.origin.y.min(other.origin.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(left, top, right - left, bottom - top)
    }

    pub fn inflate(self, padding: f64) -> Self {
        Self::new(
            self.origin.x - padding,
            self.origin.y - padding,
            self.size.width + padding * 2.0,
            self.size.height + padding * 2.0,
        )
    }
}

/// Anchor a port at an evenly spaced position on a node's left or right edge.
pub fn port_anchor(
    node: Rect,
    direction: crate::graph::interaction::PortDirection,
    index: usize,
    count: usize,
) -> Point {
    let denominator = count.max(1) as f64 + 1.0;
    let y = node.origin.y + node.size.height * (index as f64 + 1.0) / denominator;
    let x = match direction {
        crate::graph::interaction::PortDirection::Input => node.origin.x,
        crate::graph::interaction::PortDirection::Output => node.right(),
    };
    Point::new(x, y)
}

/// Canonical semantic kind for a port/edge value type (audio, text, context, ...).
/// Shared by ports and edges so their color coding always agrees.
#[cfg(target_arch = "wasm32")]
pub(crate) fn semantic_value_kind(value_type: &str) -> &'static str {
    match value_type.trim().to_ascii_lowercase().as_str() {
        "audio" => "audio",
        "text" => "text",
        "context" | "prompt" => "context",
        "control" => "control",
        "event" => "event",
        _ => "data",
    }
}

/// An SVG cubic Bézier with horizontal tangents at both endpoints.
pub fn bezier_path(source: Point, target: Point) -> String {
    let horizontal_distance = target.x - source.x;
    let vertical_distance = (target.y - source.y).abs();
    let pull = if horizontal_distance >= 0.0 {
        (horizontal_distance * 0.45).clamp(52.0, 220.0)
    } else {
        (horizontal_distance.abs() * 0.35 + vertical_distance * 0.25).clamp(72.0, 240.0)
    };
    format!(
        "M {} {} C {} {} {} {} {} {}",
        source.x,
        source.y,
        source.x + pull,
        source.y,
        target.x - pull,
        target.y,
        target.x,
        target.y
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::interaction::PortDirection;

    #[test]
    fn rect_union_and_inflate_are_stable() {
        let bounds = Rect::new(10.0, 20.0, 30.0, 40.0)
            .union(Rect::new(-10.0, 50.0, 15.0, 20.0))
            .inflate(5.0);
        assert_eq!(bounds, Rect::new(-15.0, 15.0, 60.0, 60.0));
    }

    #[test]
    fn ports_are_evenly_distributed() {
        let node = Rect::new(10.0, 20.0, 200.0, 120.0);
        assert_eq!(
            port_anchor(node, PortDirection::Input, 0, 2),
            Point::new(10.0, 60.0)
        );
        assert_eq!(
            port_anchor(node, PortDirection::Output, 1, 2),
            Point::new(210.0, 100.0)
        );
    }

    #[test]
    fn short_bezier_keeps_visible_curve() {
        assert_eq!(
            bezier_path(Point::new(0.0, 0.0), Point::new(20.0, 0.0)),
            "M 0 0 C 52 0 -32 0 20 0"
        );
    }
}
