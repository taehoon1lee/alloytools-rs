//! Port of `edu.mit.csail.sdg.alloy4graph.Curve` (a connected path of cubic Bezier segments).
//!
//! Java stores `CubicCurve2D.Double` objects and shares them between curves after `join`
//! (`Curve.join` copies references, `setCurve` mutates the object in place). That aliasing is
//! observable through `chopStart`/`chopEnd`, so each segment is an `Rc<Cell<Cubic>>`:
//! `join` clones the `Rc`s, `dup` allocates fresh cells, and `set` mutates the shared cell.
//! Not `Send` (the GUI path is single-threaded, like Java's AWT thread).

use std::cell::Cell;
use std::rc::Rc;

/// Java `CubicCurve2D.Double`: endpoints `x1,y1`/`x2,y2` and control points `ctrl*`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cubic {
    pub x1: f64,
    pub y1: f64,
    pub ctrlx1: f64,
    pub ctrly1: f64,
    pub ctrlx2: f64,
    pub ctrly2: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Cubic {
    #[allow(clippy::too_many_arguments)]
    pub fn new(x1: f64, y1: f64, ctrlx1: f64, ctrly1: f64, ctrlx2: f64, ctrly2: f64, x2: f64, y2: f64) -> Cubic {
        Cubic { x1, y1, ctrlx1, ctrly1, ctrlx2, ctrly2, x2, y2 }
    }
}

pub type Seg = Rc<Cell<Cubic>>;

fn seg(c: Cubic) -> Seg {
    Rc::new(Cell::new(c))
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub start_x: f64,
    pub start_y: f64,
    pub end_x: f64,
    pub end_y: f64,
    /// Java `list`: the segments, in order.
    pub list: Vec<Seg>,
}

/// Java `Curve.makeline`: a straight segment as a cubic with control points at 30% and 60%.
fn makeline(x1: f64, y1: f64, x2: f64, y2: f64) -> Cubic {
    Cubic::new(x1, y1, (x2 - x1) * 0.3 + x1, (y2 - y1) * 0.3 + y1, (x2 - x1) * 0.6 + x1, (y2 - y1) * 0.6 + y1, x2, y2)
}

/// Java `Curve.intersects`: does `(x1,y1)..(x2,y2)` cross the vertical span `(x,y3)..(x,y4)`?
fn intersects(x1: f64, y1: f64, x2: f64, y2: f64, x: f64, mut y3: f64, mut y4: f64) -> bool {
    if !(y3 < y4) {
        std::mem::swap(&mut y3, &mut y4);
    }
    if !((x1 <= x && x <= x2) || (x2 <= x && x <= x1)) {
        return false;
    }
    let m = (y2 - y1) / (x2 - x1);
    let i = (x - x1) * m + y1;
    (y3 <= i && i <= y4) || (y4 <= i && i <= y3)
}

/// Java `Curve.divide`: de Casteljau split at `t`, returning `(first, second)`.
pub fn divide(t: f64, curve: &Cubic) -> (Cubic, Cubic) {
    let mut first = *curve;
    let mut second = *curve;
    first.x1 = curve.x1;
    second.x2 = curve.x2;
    first.ctrlx1 = (1.0 - t) * curve.x1 + t * curve.ctrlx1;
    let x = (1.0 - t) * curve.ctrlx1 + t * curve.ctrlx2;
    second.ctrlx2 = (1.0 - t) * curve.ctrlx2 + t * curve.x2;
    first.ctrlx2 = (1.0 - t) * first.ctrlx1 + t * x;
    second.ctrlx1 = (1.0 - t) * x + t * second.ctrlx2;
    second.x1 = (1.0 - t) * first.ctrlx2 + t * second.ctrlx1;
    first.x2 = second.x1;
    first.y1 = curve.y1;
    second.y2 = curve.y2;
    first.ctrly1 = (1.0 - t) * curve.y1 + t * curve.ctrly1;
    let y = (1.0 - t) * curve.ctrly1 + t * curve.ctrly2;
    second.ctrly2 = (1.0 - t) * curve.ctrly2 + t * curve.y2;
    first.ctrly2 = (1.0 - t) * first.ctrly1 + t * y;
    second.ctrly1 = (1.0 - t) * y + t * second.ctrly2;
    second.y1 = (1.0 - t) * first.ctrly2 + t * second.ctrly1;
    first.y2 = second.y1;
    (first, second)
}

/// Java `(int) StrictMath.floor(t)`; i64 keeps every comparison with `n` identical.
fn floor_index(t: f64) -> (f64, i64) {
    let di = t.floor();
    (di, di as i64)
}

fn seg_x(c: &Cubic, t: f64) -> f64 {
    let px = (c.ctrlx1 - c.x1) * t + c.x1;
    let qx = (c.ctrlx2 - c.ctrlx1) * t + c.ctrlx1;
    let rx = (c.x2 - c.ctrlx2) * t + c.ctrlx2;
    let sx = (qx - px) * t + px;
    let tx = (rx - qx) * t + qx;
    (tx - sx) * t + sx
}

fn seg_y(c: &Cubic, t: f64) -> f64 {
    let py = (c.ctrly1 - c.y1) * t + c.y1;
    let qy = (c.ctrly2 - c.ctrly1) * t + c.ctrly1;
    let ry = (c.y2 - c.ctrly2) * t + c.ctrly2;
    let sy = (qy - py) * t + py;
    let ty = (ry - qy) * t + qy;
    (ty - sy) * t + sy
}

impl Curve {
    /// Java `new Curve(startX, startY)`.
    pub fn new(start_x: f64, start_y: f64) -> Curve {
        Curve { start_x, start_y, end_x: start_x, end_y: start_y, list: Vec::new() }
    }

    /// Java `dup()`: deep copy (fresh segment cells).
    pub fn dup(&self) -> Curve {
        let mut ans = Curve::new(self.start_x, self.start_y);
        ans.end_x = self.end_x;
        ans.end_y = self.end_y;
        for x in &self.list {
            ans.list.push(seg(x.get()));
        }
        ans
    }

    /// Java `join(that)`: the result shares the segment cells of both curves.
    pub fn join(&self, that: &Curve) -> Curve {
        let mut ans = Curve::new(self.start_x, self.start_y);
        ans.list.extend(self.list.iter().cloned());
        ans.list.extend(that.list.iter().cloned());
        ans.end_x = that.end_x;
        ans.end_y = that.end_y;
        ans
    }

    /// Java `lineTo(ax, ay)`.
    pub fn line_to(&mut self, ax: f64, ay: f64) -> &mut Curve {
        self.list.push(seg(makeline(self.end_x, self.end_y, ax, ay)));
        self.end_x = ax;
        self.end_y = ay;
        self
    }

    /// Java `cubicTo(ax, ay, bx, by, cx, cy)`.
    pub fn cubic_to(&mut self, ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64) -> &mut Curve {
        self.list.push(seg(Cubic::new(self.end_x, self.end_y, ax, ay, bx, by, cx, cy)));
        self.end_x = cx;
        self.end_y = cy;
        self
    }

    /// Java `bendUp(x, y1, y2, gap)`: detour the first segment crossing the vertical span above `y1`.
    pub fn bend_up(&mut self, x: f64, y1: f64, y2: f64, gap: f64) {
        self.bend(x, y1, y2, |_, _| y1 - gap);
    }

    /// Java `bendDown(x, y1, y2, gap)`: detour below `y2`.
    pub fn bend_down(&mut self, x: f64, y1: f64, y2: f64, gap: f64) {
        self.bend(x, y1, y2, |_, _| y2 + gap);
    }

    fn bend(&mut self, x: f64, y1: f64, y2: f64, bend_y: impl Fn(f64, f64) -> f64) {
        for i in 0..self.list.len() {
            let c = self.list[i].get();
            if intersects(c.x1, c.y1, c.x2, c.y2, x, y1, y2) {
                let by = bend_y(y1, y2);
                self.list[i] = seg(makeline(c.x1, c.y1, x, by));
                self.list.insert(i + 1, seg(makeline(x, by, c.x2, c.y2)));
                return;
            }
        }
    }

    /// Java `chopStart(t)`: drop the part of the curve before `t` (0..1 over the segments).
    pub fn chop_start(&mut self, t: f64) {
        let n = self.list.len() as i64;
        let t = t * n as f64;
        let (di, mut i) = floor_index(t);
        if i < 0 {
            return;
        }
        if i >= n {
            self.list.clear();
        }
        while i > 0 && !self.list.is_empty() {
            self.list.remove(0);
            i -= 1;
        }
        if self.list.is_empty() {
            self.start_x = self.end_x;
            self.start_y = self.end_y;
            let (ex, ey) = (self.end_x, self.end_y);
            self.list.push(seg(Cubic::new(ex, ey, ex, ey, ex, ey, ex, ey)));
            return;
        }
        let (_, second) = divide(t - di, &self.list[0].get());
        self.list[0].set(second);
        self.start_x = second.x1;
        self.start_y = second.y1;
    }

    /// Java `chopEnd(t)`: drop the part of the curve after `t`.
    pub fn chop_end(&mut self, t: f64) {
        let n = self.list.len() as i64;
        let t = t * n as f64;
        let (di, i) = floor_index(t);
        if i < 0 {
            self.list.clear();
        }
        if i >= n {
            return;
        }
        // Java `while (i + 1 < list.size()) list.remove(i + 1)`; i may be negative here (list is
        // already empty), so guard the index before truncating.
        let keep = (i + 1).max(0) as usize;
        if keep < self.list.len() {
            self.list.truncate(keep);
        }
        if self.list.is_empty() {
            self.end_x = self.start_x;
            self.end_y = self.start_y;
            let (ex, ey) = (self.end_x, self.end_y);
            self.list.push(seg(Cubic::new(ex, ey, ex, ey, ex, ey, ex, ey)));
            return;
        }
        let idx = i as usize;
        let (first, _) = divide(t - di, &self.list[idx].get());
        self.list[idx].set(first);
        self.end_x = first.x2;
        self.end_y = first.y2;
    }

    /// Java `getXatY(y, startT, endT, defaultValue)`: bisection on the monotonic y.
    pub fn get_x_at_y(&self, y: f64, start_t: f64, end_t: f64, default_value: f64) -> f64 {
        let (mut a, mut b) = (start_t, end_t);
        let (mut ay, mut by) = (self.get_y(a), self.get_y(b));
        if ay > by {
            std::mem::swap(&mut ay, &mut by);
            a = end_t;
            b = start_t;
        }
        if !(ay <= y && y <= by) {
            return default_value;
        }
        while (a - b).abs() > 0.001 {
            let t = (a + b) / 2.0;
            let ty = self.get_y(t);
            if ty == y {
                a = t;
                break;
            } else if ty < y {
                a = t;
            } else {
                b = t;
            }
        }
        self.get_x(a)
    }

    /// Java `getX(t)`, 0 <= t <= 1 over the whole path.
    pub fn get_x(&self, t: f64) -> f64 {
        self.eval(t, |c, t| seg_x(c, t), self.start_x, self.end_x)
    }

    /// Java `getY(t)`.
    pub fn get_y(&self, t: f64) -> f64 {
        self.eval(t, |c, t| seg_y(c, t), self.start_y, self.end_y)
    }

    fn eval(&self, t: f64, f: impl Fn(&Cubic, f64) -> f64, before: f64, after: f64) -> f64 {
        let n = self.list.len() as i64;
        let t = t * n as f64;
        let (di, i) = floor_index(t);
        if i < 0 {
            before
        } else if i >= n {
            after
        } else {
            f(&self.list[i as usize].get(), t - di)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn line_to_and_endpoints() {
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(10.0, 0.0);
        assert_eq!(c.list.len(), 1);
        assert!(close(c.get_x(0.0), 0.0));
        assert!(close(c.get_x(1.0), 10.0));
        assert!(close(c.get_y(0.5), 0.0));
        // Bezier with control points at 3 and 6: x(0.5) = (0 + 3*3 + 6*3 + 10) / 8
        assert!(close(c.get_x(0.5), 37.0 / 8.0));
    }

    #[test]
    fn divide_keeps_endpoints_and_meets_in_middle() {
        let c = makeline(0.0, 0.0, 10.0, 4.0);
        let (a, b) = divide(0.5, &c);
        assert!(close(a.x1, 0.0) && close(a.y1, 0.0));
        assert!(close(b.x2, 10.0) && close(b.y2, 4.0));
        assert!(close(a.x2, b.x1) && close(a.y2, b.y1));
    }

    #[test]
    fn chop_start_and_end_move_the_ends_to_the_split_point() {
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(10.0, 0.0);
        let mid = c.get_x(0.5);
        let mut s = c.dup();
        s.chop_start(0.5);
        assert!(close(s.start_x, mid));
        let mut e = c.dup();
        e.chop_end(0.5);
        assert!(close(e.end_x, mid));
        // the original is untouched by chopping a dup
        assert!(close(c.end_x, 10.0));
    }

    #[test]
    fn join_shares_segments_like_java() {
        let mut a = Curve::new(0.0, 0.0);
        a.line_to(10.0, 0.0);
        let b = a.dup();
        let j = a.join(&b);
        assert_eq!(j.list.len(), 2);
        assert!(Rc::ptr_eq(&j.list[0], &a.list[0]));
        assert!(!Rc::ptr_eq(&b.list[0], &a.list[0]));
    }

    #[test]
    fn bend_up_inserts_detour() {
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(10.0, 0.0);
        c.bend_up(5.0, -5.0, 5.0, 3.0);
        assert_eq!(c.list.len(), 2);
        assert!(close(c.list[0].get().x2, 5.0));
        assert!(close(c.list[0].get().y2, -8.0));
    }

    #[test]
    fn get_x_at_y_finds_crossing() {
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(0.0, 10.0);
        let x = c.get_x_at_y(5.0, 0.0, 1.0, f64::NAN);
        assert!(close(x, 0.0));
        assert!(c.get_x_at_y(20.0, 0.0, 1.0, f64::NAN).is_nan());
    }
}
