//! A small shapely-like layer over i_overlay: areal geometry (multipolygons), boolean operations,
//! offsets, and the handful of queries the planner needs. Rings are stored open (no repeated first
//! point). Outer rings run counter-clockwise and holes clockwise, as i_overlay returns them and as its
//! offsets require.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::clip::FloatClip;
use i_overlay::float::overlay::FloatOverlay;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, OutlineStyle, StrokeStyle};
use i_overlay::string::clip::ClipRule;

pub type Pt = [f64; 2];
pub type Ring = Vec<Pt>;

/// Far enough to cross any printable part; kept small so the integer grid of i_overlay stays fine.
pub const FAR: f64 = 1e3;

#[derive(Clone, Debug)]
pub struct Poly {
    pub ext: Ring,
    pub holes: Vec<Ring>,
    pub bb: [f64; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Geom(pub Vec<Poly>);

// ------------------------------------------------------------------ rings
pub fn ring_area_signed(r: &[Pt]) -> f64 {
    let n = r.len();
    if n < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..n {
        let a = r[i];
        let b = r[(i + 1) % n];
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

pub fn ring_bounds(r: &[Pt]) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in r {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    b
}

pub fn ring_length(r: &[Pt]) -> f64 {
    let n = r.len();
    (0..n).map(|i| dist(r[i], r[(i + 1) % n])).sum()
}

#[inline]
pub fn dist(a: Pt, b: Pt) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn oriented(mut r: Ring, ccw: bool) -> Ring {
    if let (Some(f), Some(l)) = (r.first(), r.last()) {
        if r.len() > 1 && f == l {
            r.pop();
        }
    }
    if (ring_area_signed(&r) > 0.0) != ccw {
        r.reverse();
    }
    r
}

/// Point at distance d along a closed ring, from its first point.
pub fn ring_interpolate(r: &[Pt], d: f64) -> Pt {
    let n = r.len();
    let mut left = d.max(0.0);
    for i in 0..n {
        let a = r[i];
        let b = r[(i + 1) % n];
        let l = dist(a, b);
        if left <= l && l > 0.0 {
            let f = left / l;
            return [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])];
        }
        left -= l;
    }
    r[0]
}

/// Nearest point of a closed ring to p: shapely's ring.interpolate(ring.project(p)).
pub fn ring_nearest(r: &[Pt], p: Pt) -> Pt {
    let n = r.len();
    let mut best = (f64::INFINITY, r[0]);
    for i in 0..n {
        let q = seg_closest(r[i], r[(i + 1) % n], p);
        let d = dist(q, p);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

#[inline]
fn seg_closest(a: Pt, b: Pt, p: Pt) -> Pt {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 <= 0.0 {
        return a;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
    [a[0] + t * dx, a[1] + t * dy]
}

fn segs_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o = |p: Pt, q: Pt, r: Pt| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    let on = |p: Pt, q: Pt, r: Pt, v: f64| v == 0.0 && r[0] >= p[0].min(q[0]) && r[0] <= p[0].max(q[0]) && r[1] >= p[1].min(q[1]) && r[1] <= p[1].max(q[1]);
    on(c, d, a, d1) || on(c, d, b, d2) || on(a, b, c, d3) || on(a, b, d, d4)
}

/// Closest pair of points between two sets of closed rings (a from the first, b from the second).
pub fn closest_pair(ra: &[&Ring], rb: &[&Ring]) -> (Pt, Pt, f64) {
    let mut best = ([0.0, 0.0], [0.0, 0.0], f64::INFINITY);
    let bbs: Vec<[f64; 4]> = rb.iter().map(|r| ring_bounds(r)).collect();
    for r in ra {
        for &p in r.iter() {
            for (k, s) in rb.iter().enumerate() {
                let bb = bbs[k];
                let dx = (bb[0] - p[0]).max(p[0] - bb[2]).max(0.0);
                let dy = (bb[1] - p[1]).max(p[1] - bb[3]).max(0.0);
                if (dx * dx + dy * dy).sqrt() >= best.2 {
                    continue;
                }
                let n = s.len();
                for i in 0..n {
                    let q = seg_closest(s[i], s[(i + 1) % n], p);
                    let d = dist(p, q);
                    if d < best.2 {
                        best = (p, q, d);
                    }
                }
            }
        }
    }
    let abs: Vec<[f64; 4]> = ra.iter().map(|r| ring_bounds(r)).collect();
    for s in rb {
        for &p in s.iter() {
            for (k, r) in ra.iter().enumerate() {
                let bb = abs[k];
                let dx = (bb[0] - p[0]).max(p[0] - bb[2]).max(0.0);
                let dy = (bb[1] - p[1]).max(p[1] - bb[3]).max(0.0);
                if (dx * dx + dy * dy).sqrt() >= best.2 {
                    continue;
                }
                let n = r.len();
                for i in 0..n {
                    let q = seg_closest(r[i], r[(i + 1) % n], p);
                    let d = dist(p, q);
                    if d < best.2 {
                        best = (q, p, d);
                    }
                }
            }
        }
    }
    best
}

// ------------------------------------------------------------------ polygons
impl Poly {
    pub fn new(ext: Ring, holes: Vec<Ring>) -> Poly {
        let ext = oriented(ext, true);
        let holes = holes.into_iter().map(|h| oriented(h, false)).filter(|h| h.len() >= 3).collect();
        let bb = ring_bounds(&ext);
        Poly { ext, holes, bb }
    }
    fn raw(ext: Ring, holes: Vec<Ring>) -> Poly {
        let bb = ring_bounds(&ext);
        Poly { ext, holes, bb }
    }
    pub fn area(&self) -> f64 {
        ring_area_signed(&self.ext).abs() - self.holes.iter().map(|h| ring_area_signed(h).abs()).sum::<f64>()
    }
    pub fn bounds(&self) -> [f64; 4] {
        self.bb
    }
    /// The polygon of its outer ring alone.
    pub fn shell(&self) -> Poly {
        Poly::raw(self.ext.clone(), vec![])
    }
    /// Each hole as a polygon of its own.
    pub fn hole_polys(&self) -> Vec<Poly> {
        self.holes.iter().map(|h| Poly::new(h.clone(), vec![])).collect()
    }
    pub fn geom(self) -> Geom {
        Geom(vec![self])
    }
    pub fn rings(&self) -> impl Iterator<Item = &Ring> {
        std::iter::once(&self.ext).chain(self.holes.iter())
    }
    pub fn column(&self, x: f64) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        if x >= self.bb[0] && x <= self.bb[2] {
            column_poly(self, x, &mut out);
            out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        }
        out
    }
    pub fn to_geom(&self) -> Geom {
        Geom(vec![self.clone()])
    }
    /// Area shared with another polygon.
    pub fn inter_area(&self, o: &Poly) -> f64 {
        if !bb_overlap(self.bb, o.bb) {
            return 0.0;
        }
        self.to_geom().intersection(&o.to_geom()).area()
    }
    pub fn intersects(&self, o: &Geom) -> bool {
        o.0.iter().any(|b| poly_intersects(self, b))
    }
    fn contains_pt(&self, p: Pt) -> bool {
        if p[0] < self.bb[0] || p[0] > self.bb[2] || p[1] < self.bb[1] || p[1] > self.bb[3] {
            return false;
        }
        let mut inside = false;
        for r in self.rings() {
            let n = r.len();
            let mut j = n - 1;
            for i in 0..n {
                let (a, b) = (r[i], r[j]);
                if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                    inside = !inside;
                }
                j = i;
            }
        }
        inside
    }
}

pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Poly {
    Poly::raw(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], vec![])
}

pub fn boxg(x0: f64, y0: f64, x1: f64, y1: f64) -> Geom {
    if !(x1 > x0 && y1 > y0) {
        return Geom::empty();
    }
    Geom(vec![rect(x0, y0, x1, y1)])
}

/// A point buffered by r: shapely's Point.buffer(r), 8 segments per quarter.
pub fn circle(c: Pt, r: f64) -> Geom {
    let ring: Ring = (0..32)
        .map(|k| {
            let a = k as f64 * std::f64::consts::PI / 16.0;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect();
    Geom(vec![Poly::raw(ring, vec![])])
}

/// A thin rectangle along the segment a-b, half as wide as `half` on each side: a line buffered with flat caps.
pub fn seg_rect(a: Pt, b: Pt, half: f64) -> Geom {
    let l = dist(a, b);
    if l <= 0.0 {
        return Geom::empty();
    }
    let (nx, ny) = (-(b[1] - a[1]) / l * half, (b[0] - a[0]) / l * half);
    Geom(vec![Poly::new(vec![[a[0] - nx, a[1] - ny], [b[0] - nx, b[1] - ny], [b[0] + nx, b[1] + ny], [a[0] + nx, a[1] + ny]], vec![])])
}

// ------------------------------------------------------------------ conversion to and from i_overlay
type Shapes = Vec<Vec<Vec<Pt>>>;

fn to_shapes(g: &Geom) -> Shapes {
    g.0.iter().map(|p| p.rings().cloned().collect()).collect()
}

fn from_shapes(s: Shapes) -> Geom {
    Geom(
        s.into_iter()
            .filter_map(|mut shape| {
                if shape.is_empty() || shape[0].len() < 3 {
                    return None;
                }
                let ext = shape.remove(0);
                Some(Poly::raw(ext, shape.into_iter().filter(|h| h.len() >= 3).collect()))
            })
            .collect(),
    )
}

fn overlay(a: &Geom, b: &Geom, rule: OverlayRule) -> Geom {
    let sa = to_shapes(a);
    let sb = to_shapes(b);
    from_shapes(FloatOverlay::with_subj_and_clip(&sa, &sb).overlay(rule, FillRule::NonZero))
}

const MITRE: f64 = 0.4027; // minimum interior angle, in radians, of a mitred corner: shapely's mitre limit 5

#[derive(Clone, Copy)]
pub enum Join {
    Mitre,
    /// Round corners with this many segments per quarter circle (shapely's quad_segs).
    Round(u32),
}

pub const ROUND: Join = Join::Round(8);

// ------------------------------------------------------------------ geometry
impl Geom {
    pub fn empty() -> Geom {
        Geom(vec![])
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn area(&self) -> f64 {
        self.0.iter().map(|p| p.area()).sum()
    }
    /// [x0, y0, x1, y1]. An empty geometry has NaN bounds, as in shapely.
    pub fn bounds(&self) -> [f64; 4] {
        if self.0.is_empty() {
            return [f64::NAN; 4];
        }
        let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in &self.0 {
            b[0] = b[0].min(p.bb[0]);
            b[1] = b[1].min(p.bb[1]);
            b[2] = b[2].max(p.bb[2]);
            b[3] = b[3].max(p.bb[3]);
        }
        b
    }
    pub fn length(&self) -> f64 {
        self.0.iter().map(|p| p.rings().map(|r| ring_length(r)).sum::<f64>()).sum()
    }
    /// Polygons larger than min_area.
    pub fn parts(&self, min_area: f64) -> Vec<Poly> {
        self.0.iter().filter(|p| p.ext.len() >= 3 && p.area() > min_area).cloned().collect()
    }
    pub fn parts_ref(&self, min_area: f64) -> Vec<&Poly> {
        self.0.iter().filter(|p| p.ext.len() >= 3 && p.area() > min_area).collect()
    }
    pub fn from_polys(p: Vec<Poly>) -> Geom {
        Geom(p)
    }

    pub fn union(&self, o: &Geom) -> Geom {
        if o.is_empty() {
            return self.clean();
        }
        if self.is_empty() {
            return o.clean();
        }
        overlay(self, o, OverlayRule::Union)
    }
    pub fn difference(&self, o: &Geom) -> Geom {
        if self.is_empty() {
            return Geom::empty();
        }
        if o.is_empty() || !bb_overlap(self.bounds(), o.bounds()) {
            return self.clone();
        }
        overlay(self, o, OverlayRule::Difference)
    }
    pub fn intersection(&self, o: &Geom) -> Geom {
        if self.is_empty() || o.is_empty() || !bb_overlap(self.bounds(), o.bounds()) {
            return Geom::empty();
        }
        overlay(self, o, OverlayRule::Intersect)
    }
    /// Resolves overlaps and self-intersections: shapely's buffer(0) or unary_union of one geometry.
    pub fn clean(&self) -> Geom {
        if self.is_empty() {
            return Geom::empty();
        }
        from_shapes(to_shapes(self).simplify_shape(FillRule::NonZero))
    }

    /// shapely buffer: positive grows, negative shrinks.
    pub fn buffer(&self, d: f64, join: Join) -> Geom {
        if self.is_empty() {
            return Geom::empty();
        }
        if d == 0.0 {
            return self.clean();
        }
        let lj = match join {
            Join::Mitre => LineJoin::Miter(MITRE),
            Join::Round(q) => LineJoin::Round(std::f64::consts::FRAC_PI_2 / q.max(1) as f64),
        };
        let st = OutlineStyle::new(d).line_join(lj);
        if d < 0.0 {
            // A polygon narrower than 2|d| has nothing left, and slivers with thousands of tiny edges are very slow to
            // offset, so leave those out and drop points that lie within a micron of the line through their neighbours.
            let keep: Vec<Vec<Vec<Pt>>> = self
                .0
                .iter()
                .filter(|p| p.bb[2] - p.bb[0] > -2.0 * d && p.bb[3] - p.bb[1] > -2.0 * d)
                .map(|p| p.rings().map(|r| simplify_ring(r, 1e-3)).collect())
                .collect();
            if keep.is_empty() {
                return Geom::empty();
            }
            return from_shapes(keep.outline(&st));
        }
        from_shapes(to_shapes(self).outline(&st))
    }
    pub fn buf(&self, d: f64) -> Geom {
        self.buffer(d, ROUND)
    }
    pub fn mitre(&self, d: f64) -> Geom {
        self.buffer(d, Join::Mitre)
    }

    /// Union of the outer rings: the shape with its holes filled.
    pub fn fill(&self) -> Geom {
        let shells: Vec<Poly> = self.parts_ref(0.0).into_iter().map(|p| p.shell()).collect();
        if shells.len() == 1 {
            return Geom(shells);
        }
        Geom(shells).clean()
    }

    /// shapely.covers, with a tolerance for the integer grid of the boolean operations.
    pub fn covers(&self, o: &Geom) -> bool {
        if o.is_empty() {
            return true;
        }
        o.difference(self).area() <= 1e-7_f64.max(1e-9 * o.area())
    }

    pub fn intersects(&self, o: &Geom) -> bool {
        if self.is_empty() || o.is_empty() || !bb_overlap(self.bounds(), o.bounds()) {
            return false;
        }
        for a in &self.0 {
            for b in &o.0 {
                if poly_intersects(a, b) {
                    return true;
                }
            }
        }
        false
    }

    /// Intervals (y from, y to) of the shape along the vertical line at x, lowest first.
    pub fn column(&self, x: f64) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for p in &self.0 {
            if x < p.bb[0] || x > p.bb[2] {
                continue;
            }
            column_poly(p, x, &mut out);
        }
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    pub fn rotate(&self, deg: f64) -> Geom {
        if deg == 0.0 {
            return self.clone();
        }
        let (s, c) = deg.to_radians().sin_cos();
        self.map(|p| [c * p[0] - s * p[1], s * p[0] + c * p[1]])
    }
    pub fn translate(&self, dx: f64, dy: f64) -> Geom {
        self.map(|p| [p[0] + dx, p[1] + dy])
    }
    /// shapely affine_transform [a, b, d, e, xoff, yoff].
    pub fn affine(&self, m: [f64; 6]) -> Geom {
        let det = m[0] * m[3] - m[1] * m[2];
        let g = self.map(|p| [m[0] * p[0] + m[1] * p[1] + m[4], m[2] * p[0] + m[3] * p[1] + m[5]]);
        if det < 0.0 {
            Geom(g.0.into_iter().map(|p| Poly::new(p.ext, p.holes)).collect())
        } else {
            g
        }
    }
    fn map(&self, f: impl Fn(Pt) -> Pt) -> Geom {
        Geom(
            self.0
                .iter()
                .map(|p| {
                    let ext: Ring = p.ext.iter().map(|&q| f(q)).collect();
                    let holes = p.holes.iter().map(|h| h.iter().map(|&q| f(q)).collect()).collect();
                    Poly::raw(ext, holes)
                })
                .collect(),
        )
    }

    /// Outlines of a closed-ring stroke of half-width `half`, with round joins: the boundary of this shape buffered.
    pub fn boundary_band(&self, half: f64) -> Geom {
        let paths: Vec<Vec<Pt>> = self.0.iter().flat_map(|p| p.rings().cloned()).collect();
        if paths.is_empty() {
            return Geom::empty();
        }
        let st = StrokeStyle::new(2.0 * half)
            .line_join(LineJoin::Round(std::f64::consts::FRAC_PI_2 / 8.0))
            .start_cap(LineCap::Round(std::f64::consts::FRAC_PI_2 / 8.0))
            .end_cap(LineCap::Round(std::f64::consts::FRAC_PI_2 / 8.0));
        from_shapes(paths.stroke(st, true))
    }

    /// Length of the longest piece of this shape's boundary that lies outside `area`.
    pub fn longest_boundary_outside(&self, area: &Geom) -> f64 {
        let mut paths: Vec<Vec<Pt>> = Vec::new();
        for p in &self.0 {
            for r in p.rings() {
                let mut c = r.clone();
                c.push(r[0]);
                paths.push(c);
            }
        }
        if paths.is_empty() {
            return 0.0;
        }
        let pieces: Vec<Vec<Pt>> = if area.is_empty() {
            paths
        } else {
            let sa = to_shapes(area);
            let mut all = Vec::new();
            for path in &paths {
                let r: Vec<Vec<Pt>> = path.clip_by(&sa, FillRule::NonZero, ClipRule { invert: true, boundary_included: false });
                all.extend(r);
            }
            all
        };
        merged_lengths(pieces).into_iter().fold(0.0, f64::max)
    }
}

/// Lengths of polylines after joining those whose ends meet.
fn merged_lengths(mut pieces: Vec<Vec<Pt>>) -> Vec<f64> {
    pieces.retain(|p| p.len() >= 2);
    let len = |p: &Vec<Pt>| p.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    let mut lens: Vec<f64> = pieces.iter().map(len).collect();
    let near = |a: Pt, b: Pt| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    let mut ends: Vec<(Pt, Pt)> = pieces.iter().map(|p| (p[0], *p.last().unwrap())).collect();
    let mut alive = vec![true; pieces.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..ends.len() {
            if !alive[i] {
                continue;
            }
            for j in 0..ends.len() {
                if i == j || !alive[j] {
                    continue;
                }
                let (a0, a1) = ends[i];
                let (b0, b1) = ends[j];
                let joined = if near(a1, b0) {
                    Some((a0, b1))
                } else if near(b1, a0) {
                    Some((b0, a1))
                } else if near(a1, b1) {
                    Some((a0, b0))
                } else if near(a0, b0) {
                    Some((a1, b1))
                } else {
                    None
                };
                if let Some(e) = joined {
                    ends[i] = e;
                    lens[i] += lens[j];
                    alive[j] = false;
                    changed = true;
                }
            }
        }
    }
    lens.into_iter().zip(alive).filter(|(_, a)| *a).map(|(l, _)| l).collect()
}

fn bb_overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn poly_intersects(a: &Poly, b: &Poly) -> bool {
    if !bb_overlap(a.bb, b.bb) {
        return false;
    }
    for ra in a.rings() {
        let bba = ring_bounds(ra);
        for rb in b.rings() {
            if !bb_overlap(bba, ring_bounds(rb)) {
                continue;
            }
            let (na, nb) = (ra.len(), rb.len());
            for i in 0..na {
                let (p, q) = (ra[i], ra[(i + 1) % na]);
                let sb = [p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])];
                if !bb_overlap(sb, bba) {
                    continue;
                }
                for j in 0..nb {
                    let (r, s) = (rb[j], rb[(j + 1) % nb]);
                    if r[0].max(s[0]) < sb[0] || r[0].min(s[0]) > sb[2] || r[1].max(s[1]) < sb[1] || r[1].min(s[1]) > sb[3] {
                        continue;
                    }
                    if segs_cross(p, q, r, s) {
                        return true;
                    }
                }
            }
        }
    }
    a.contains_pt(b.ext[0]) || b.contains_pt(a.ext[0])
}

fn column_poly(p: &Poly, x: f64, out: &mut Vec<(f64, f64)>) {
    let mut ys: Vec<f64> = Vec::new();
    for r in p.rings() {
        let n = r.len();
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            if (a[0] <= x && x < b[0]) || (b[0] <= x && x < a[0]) {
                ys.push(a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]));
            }
        }
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for w in ys.chunks_exact(2) {
        if w[1] - w[0] > 0.0 {
            out.push((w[0], w[1]));
        }
    }
}

/// Union of many geometries.
pub fn union_all<'a>(gs: impl IntoIterator<Item = &'a Geom>) -> Geom {
    let mut shapes: Shapes = Vec::new();
    for g in gs {
        shapes.extend(to_shapes(g));
    }
    if shapes.is_empty() {
        return Geom::empty();
    }
    from_shapes(shapes.simplify_shape(FillRule::NonZero))
}

pub fn union_polys(ps: &[Poly]) -> Geom {
    if ps.is_empty() {
        return Geom::empty();
    }
    let shapes: Shapes = ps.iter().map(|p| p.rings().cloned().collect()).collect();
    from_shapes(shapes.simplify_shape(FillRule::NonZero))
}

/// Loops of a cross-section combined even-odd: an island inside a hole inside the outline stays solid.
pub fn even_odd(loops: Vec<Ring>) -> Geom {
    if loops.is_empty() {
        return Geom::empty();
    }
    let shapes: Shapes = loops.into_iter().filter(|l| l.len() >= 3).map(|l| vec![l]).collect();
    from_shapes(shapes.simplify_shape(FillRule::EvenOdd))
}

/// Direction of the longest side of the smallest rectangle around the points, and that rectangle's two side lengths.
pub fn min_rect(g: &Geom) -> (f64, f64, f64) {
    let mut pts: Vec<Pt> = g.0.iter().flat_map(|p| p.ext.iter().cloned()).collect();
    let hull = convex_hull(&mut pts);
    let n = hull.len();
    if n < 3 {
        return (0.0, 0.0, 0.0);
    }
    let mut best = (f64::INFINITY, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (hull[i], hull[(i + 1) % n]);
        let l = dist(a, b);
        if l <= 0.0 {
            continue;
        }
        let (ux, uy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
        let (mut lo_u, mut hi_u, mut lo_v, mut hi_v) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in &hull {
            let u = (p[0] - a[0]) * ux + (p[1] - a[1]) * uy;
            let v = -(p[0] - a[0]) * uy + (p[1] - a[1]) * ux;
            lo_u = lo_u.min(u);
            hi_u = hi_u.max(u);
            lo_v = lo_v.min(v);
            hi_v = hi_v.max(v);
        }
        let (w, h) = (hi_u - lo_u, hi_v - lo_v);
        if w * h < best.0 {
            let ang = if w >= h { uy.atan2(ux) } else { ux.atan2(-uy) };
            best = (w * h, ang.to_degrees(), w.max(h), w.min(h));
        }
    }
    (best.1, best.2, best.3)
}

fn convex_hull(pts: &mut Vec<Pt>) -> Vec<Pt> {
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    pts.dedup();
    if pts.len() < 3 {
        return pts.clone();
    }
    let cross = |o: Pt, a: Pt, b: Pt| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<Pt> = Vec::new();
    for &p in pts.iter() {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Pt> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Douglas-Peucker on a closed ring, for drawing.
pub fn simplify_ring(r: &[Pt], tol: f64) -> Ring {
    let n = r.len();
    if n < 4 {
        return r.to_vec();
    }
    let mut pts = r.to_vec();
    pts.push(r[0]);
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        if j <= i + 1 {
            continue;
        }
        let (mut worst, mut at) = (0.0, i);
        for k in i + 1..j {
            let d = dist(seg_closest(pts[i], pts[j], pts[k]), pts[k]);
            if d > worst {
                worst = d;
                at = k;
            }
        }
        if worst > tol {
            keep[at] = true;
            stack.push((i, at));
            stack.push((at, j));
        }
    }
    let mut out: Ring = pts.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    out.pop();
    if out.len() < 3 {
        return r.to_vec();
    }
    out
}

impl Geom {
    /// Quick sufficient test for covers: along vertical lines `step` apart, every interval of `o` lies within one of
    /// this shape's, give or take `tol`. Anything it misses is narrower than `step` across the lines.
    pub fn covers_columns(&self, o: &Geom, step: f64, tol: f64) -> bool {
        if o.is_empty() {
            return true;
        }
        if self.is_empty() {
            return false;
        }
        let (a, b) = (self.bounds(), o.bounds());
        if b[0] < a[0] - tol || b[1] < a[1] - tol || b[2] > a[2] + tol || b[3] > a[3] + tol {
            return false;
        }
        let mut x = b[0] + step / 2.0;
        while x < b[2] {
            let ca = self.column(x);
            for (y0, y1) in o.column(x) {
                if !ca.iter().any(|&(c0, c1)| c0 - tol <= y0 && y1 <= c1 + tol) {
                    return false;
                }
            }
            x += step;
        }
        true
    }
}

impl Geom {
    /// Offset without the shortcuts of buffer(), for tests.
    pub fn buffer_plain(&self, d: f64, join: Join) -> Geom {
        let lj = match join {
            Join::Mitre => LineJoin::Miter(MITRE),
            Join::Round(q) => LineJoin::Round(std::f64::consts::FRAC_PI_2 / q.max(1) as f64),
        };
        from_shapes(to_shapes(self).outline(&OutlineStyle::new(d).line_join(lj)))
    }
}

/// A ring without points closer than `eps` to the one before, and without zero-width spikes (out and back to the
/// same point), which boolean results can carry and which would extrude to slivers touching the rest along an edge.
pub fn clean_ring(r: &[Pt], eps: f64) -> Ring {
    let mut v: Ring = r.to_vec();
    let mut changed = true;
    while changed && v.len() >= 3 {
        changed = false;
        let n = v.len();
        let mut out: Ring = Vec::with_capacity(n);
        let mut skip_next = false;
        for i in 0..n {
            if skip_next {
                skip_next = false;
                continue;
            }
            let (p, q, nx) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            if dist(p, q) < eps {
                changed = true;
                continue;
            }
            if dist(p, nx) < eps {
                // q is the tip of a spike: drop it and the point that returns to p
                changed = true;
                skip_next = true;
                continue;
            }
            out.push(q);
        }
        if out.len() == n && !changed {
            break;
        }
        v = out;
    }
    if v.len() < 3 {
        return vec![];
    }
    v
}
