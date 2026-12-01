//! Port of `edu.mit.csail.sdg.alloy4graph.GraphNode.contains` (GraphNode.java:460) and the two JDK shape
//! tests it reaches: `java.awt.Polygon.contains(double, double)` for `Outline::Points` and
//! `java.awt.geom.Path2D.Float.contains` (non-zero winding, as `GeneralPath` uses) for `Outline::Path`.
//! The quad crossing counter is `sun.awt.geom.Curve.pointCrossingsForQuad`, subdivided like the JDK.

use crate::bounds::{Outline, PathSeg, Pt};

/// Java `GraphNode.contains(x, y)` after its `x - centerX` / `y - centerY` shift: `(x, y)` is relative to the
/// node centre. `Outline::None` (no shape, or a dummy node) contains nothing.
pub fn outline_contains(poly: &Outline, x: f64, y: f64) -> bool {
    match poly {
        Outline::None => false,
        Outline::Points(pts) => polygon_contains(pts, x, y),
        Outline::Path(segs) => path_contains(segs, x, y),
    }
}

/// Java `Polygon.contains(double, double)`: bounding-box test, then even-odd edge crossings.
pub fn polygon_contains(pts: &[Pt], x: f64, y: f64) -> bool {
    let n = pts.len();
    if n <= 2 {
        return false;
    }
    // Java `getBoundingBox()`: minx/miny and width = maxx - minx (ints), then `Rectangle2D.contains`.
    let (mut minx, mut miny, mut maxx, mut maxy) = (pts[0].0, pts[0].1, pts[0].0, pts[0].1);
    for &(px, py) in &pts[1..] {
        minx = minx.min(px);
        maxx = maxx.max(px);
        miny = miny.min(py);
        maxy = maxy.max(py);
    }
    let (bx, by) = (minx as f64, miny as f64);
    let (bw, bh) = ((maxx - minx) as f64, (maxy - miny) as f64);
    if !(x >= bx && y >= by && x < bx + bw && y < by + bh) {
        return false;
    }
    let mut hits = 0i32;
    for i in 0..n {
        // Java: `lastx`/`lasty` start at the last point and advance with each edge.
        let (curx, cury) = pts[i];
        let (lastx, lasty) = pts[(i + n - 1) % n];
        if cury == lasty {
            continue;
        }
        let leftx;
        if curx < lastx {
            if x >= lastx as f64 {
                continue;
            }
            leftx = curx;
        } else {
            if x >= curx as f64 {
                continue;
            }
            leftx = lastx;
        }
        let (test1, test2);
        if cury < lasty {
            if y < cury as f64 || y >= lasty as f64 {
                continue;
            }
            if x < leftx as f64 {
                hits += 1;
                continue;
            }
            test1 = x - curx as f64;
            test2 = y - cury as f64;
        } else {
            if y < lasty as f64 || y >= cury as f64 {
                continue;
            }
            if x < leftx as f64 {
                hits += 1;
                continue;
            }
            test1 = x - lastx as f64;
            test2 = y - lasty as f64;
        }
        if test1 < (test2 / (lasty - cury) as f64) * (lastx - curx) as f64 {
            hits += 1;
        }
    }
    hits & 1 != 0
}

/// Java `Path2D.Float.contains` with `WIND_NON_ZERO` (the `GeneralPath` default): any crossing counts.
pub fn path_contains(segs: &[PathSeg], x: f64, y: f64) -> bool {
    // Java `numTypes < 2` -> false.
    if segs.len() < 2 {
        return false;
    }
    point_crossings(segs, x, y) != 0
}

/// Java `Path2D.Float.pointCrossings`.
fn point_crossings(segs: &[PathSeg], px: f64, py: f64) -> i32 {
    let f = |p: Pt| (p.0 as f64, p.1 as f64);
    let PathSeg::Move(start) = segs[0] else {
        return 0;
    };
    let (mut movx, mut movy) = f(start);
    let (mut curx, mut cury) = (movx, movy);
    let mut crossings = 0;
    for seg in &segs[1..] {
        match *seg {
            PathSeg::Move(p) => {
                if cury != movy {
                    crossings += line_crossings(px, py, curx, cury, movx, movy);
                }
                (movx, movy) = f(p);
                (curx, cury) = (movx, movy);
            }
            PathSeg::Quad(c, e) => {
                let (cx, cy) = f(c);
                let (ex, ey) = f(e);
                crossings += quad_crossings(px, py, curx, cury, cx, cy, ex, ey, 0);
                (curx, cury) = (ex, ey);
            }
            PathSeg::Close => {
                if cury != movy {
                    crossings += line_crossings(px, py, curx, cury, movx, movy);
                }
                (curx, cury) = (movx, movy);
            }
        }
    }
    if cury != movy {
        crossings += line_crossings(px, py, curx, cury, movx, movy);
    }
    crossings
}

/// Java `sun.awt.geom.Curve.pointCrossingsForLine`.
pub fn line_crossings(px: f64, py: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> i32 {
    if py < y0 && py < y1 {
        return 0;
    }
    if py >= y0 && py >= y1 {
        return 0;
    }
    if px >= x0 && px >= x1 {
        return 0;
    }
    if px < x0 && px < x1 {
        return if y0 < y1 { 1 } else { -1 };
    }
    let xintercept = x0 + (py - y0) * (x1 - x0) / (y1 - y0);
    if px >= xintercept {
        return 0;
    }
    if y0 < y1 {
        1
    } else {
        -1
    }
}

/// Java `sun.awt.geom.Curve.pointCrossingsForQuad` (recursive midpoint subdivision).
#[allow(clippy::too_many_arguments)]
pub fn quad_crossings(px: f64, py: f64, x0: f64, y0: f64, xc: f64, yc: f64, x1: f64, y1: f64, level: u32) -> i32 {
    if py < y0 && py < yc && py < y1 {
        return 0;
    }
    if py >= y0 && py >= yc && py >= y1 {
        return 0;
    }
    if px >= x0 && px >= xc && px >= x1 {
        return 0;
    }
    if px < x0 && px < xc && px < x1 {
        if py >= y0 {
            if py < y1 {
                return 1;
            }
        } else if py >= y1 {
            return -1;
        }
        return 0;
    }
    // Java: double precision has 52 mantissa bits.
    if level > 52 {
        return line_crossings(px, py, x0, y0, x1, y1);
    }
    let x0c = (x0 + xc) / 2.0;
    let y0c = (y0 + yc) / 2.0;
    let xc1 = (xc + x1) / 2.0;
    let yc1 = (yc + y1) / 2.0;
    let xcm = (x0c + xc1) / 2.0;
    let ycm = (y0c + yc1) / 2.0;
    if xcm.is_nan() || ycm.is_nan() {
        return 0;
    }
    quad_crossings(px, py, x0, y0, x0c, y0c, xcm, ycm, level + 1)
        + quad_crossings(px, py, xcm, ycm, xc1, yc1, x1, y1, level + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ellipse(side: i32, updown: i32, d: i32) -> Vec<PathSeg> {
        vec![
            PathSeg::Move((-side, d)),
            PathSeg::Quad((-side, -updown), (0, -updown)),
            PathSeg::Quad((side, -updown), (side, d)),
            PathSeg::Quad((side, updown), (0, updown)),
            PathSeg::Quad((-side, updown), (-side, d)),
            PathSeg::Close,
        ]
    }

    #[test]
    fn polygon_box_inside_and_edges() {
        let sq = vec![(-14, -18), (14, -18), (14, 18), (-14, 18)];
        assert!(polygon_contains(&sq, 0.0, 0.0));
        assert!(polygon_contains(&sq, -14.0, 0.0)); // left edge is inside (x >= minx)
        assert!(!polygon_contains(&sq, 14.0, 0.0)); // right edge is outside (x < maxx)
        assert!(!polygon_contains(&sq, 0.0, 18.0)); // bottom edge is outside
        assert!(polygon_contains(&sq, 13.9, 17.9));
    }

    #[test]
    fn polygon_with_two_points_contains_nothing() {
        assert!(!polygon_contains(&[(0, 0), (10, 10)], 5.0, 5.0));
    }

    #[test]
    fn path_ellipse_inside_and_outside() {
        let e = ellipse(14, 18, 0);
        assert!(path_contains(&e, 0.0, 0.0));
        assert!(path_contains(&e, 13.0, 0.0));
        assert!(!path_contains(&e, 15.0, 0.0));
        assert!(!path_contains(&e, 0.0, 19.0));
        assert!(path_contains(&e, 10.0, 12.0)); // inside the quad outline (passes (10.5, 13.5))
        assert!(!path_contains(&e, 11.0, 14.5));
    }

    #[test]
    fn path_needs_two_segments() {
        assert!(!path_contains(&[PathSeg::Move((0, 0))], 0.0, 0.0));
    }

    #[test]
    fn line_crossing_signs() {
        // Ray to the right from (0,0) crosses the upward segment (5,-1)-(5,1): +1.
        assert_eq!(line_crossings(0.0, 0.0, 5.0, -1.0, 5.0, 1.0), 1);
        // Same segment reversed: -1.
        assert_eq!(line_crossings(0.0, 0.0, 5.0, 1.0, 5.0, -1.0), -1);
        // Segment behind the point: no crossing.
        assert_eq!(line_crossings(10.0, 0.0, 5.0, -1.0, 5.0, 1.0), 0);
    }

    #[test]
    fn node_contains_none_is_false() {
        assert!(!outline_contains(&Outline::None, 0.0, 0.0));
    }
}
