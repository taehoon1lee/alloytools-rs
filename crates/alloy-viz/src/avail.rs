//! Port of `edu.mit.csail.sdg.alloy4graph.AvailableSpace` (a set of rectangles that edges and
//! edge labels must avoid).
//!
//! Java uses `int` throughout; coordinates here are `i32` with the same inclusive-edge tests,
//! so `ok` answers exactly like Java for every rectangle that does not overflow `int`.

/// Java `AvailableSpace.Box`: `(x,y)` is the top-left corner, `(w,h)` the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Box {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Java `AvailableSpace`: a mutable list of occupied rectangles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AvailableSpace {
    /// Every rectangle here has `w > 0` and `h > 0` (`add` drops the others).
    list: Vec<Box>,
}

impl AvailableSpace {
    /// Java `AvailableSpace()`: an empty space.
    pub fn new() -> Self {
        Self::default()
    }

    /// Java `ok(x, y, w, h)`: true if the rectangle does not overlap any existing rectangle.
    /// A rectangle with `w <= 0 || h <= 0` is always okay.
    pub fn ok(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return true;
        }
        for b in &self.list {
            // Java: a corner of the new rectangle inside the box ...
            if (x >= b.x && x <= b.x + b.w - 1) || (x + w >= b.x + 1 && x + w <= b.x + b.w) {
                if (y >= b.y && y <= b.y + b.h - 1) || (y + h >= b.y + 1 && y + h <= b.y + b.h) {
                    return false;
                }
            }
            // ... or a corner of the box inside the new rectangle.
            if (b.x >= x && b.x <= x + w - 1) || (b.x + b.w >= x + 1 && b.x + b.w <= x + w) {
                if (b.y >= y && b.y <= y + h - 1) || (b.y + b.h >= y + 1 && b.y + b.h <= y + h) {
                    return false;
                }
            }
        }
        true
    }

    /// Java `add(x, y, w, h)`: records the rectangle; a no-op when `w <= 0 || h <= 0`.
    pub fn add(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.list.push(Box { x, y, w, h });
    }

    /// Java `clear()`: erases every rectangle.
    pub fn clear(&mut self) {
        self.list.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_space_and_degenerate_rects_are_ok() {
        let mut s = AvailableSpace::new();
        assert!(s.ok(0, 0, 10, 10));
        s.add(0, 0, 10, 10);
        assert!(s.ok(0, 0, 0, 10), "w == 0 is always okay");
        assert!(s.ok(0, 0, 10, -1), "h < 0 is always okay");
        s.add(5, 5, 0, 5);
        assert_eq!(s.list.len(), 1, "add ignores empty rectangles");
    }

    #[test]
    fn overlap_and_touching() {
        let mut s = AvailableSpace::new();
        s.add(0, 0, 10, 10); // covers columns 0..=9, rows 0..=9 (Java's inclusive tests)
        assert!(!s.ok(9, 0, 5, 5), "one column of overlap collides");
        assert!(s.ok(10, 0, 5, 5), "touching the right edge does not collide");
        assert!(s.ok(0, 10, 5, 5), "touching the bottom edge does not collide");
        assert!(!s.ok(-2, -2, 20, 20), "a rectangle containing the box collides");
        assert!(!s.ok(2, 2, 3, 3), "a rectangle inside the box collides");
    }

    #[test]
    fn clear_forgets_everything() {
        let mut s = AvailableSpace::new();
        s.add(0, 0, 10, 10);
        assert!(!s.ok(1, 1, 1, 1));
        s.clear();
        assert!(s.ok(1, 1, 1, 1));
    }
}
