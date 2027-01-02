//! Port of the planner in vase_wing.py (version 0.5.3). It follows the Python closely, name for name,
//! so a change there can be carried over here. Comments that explain the geometry live in vase_wing.py.

use crate::geom::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const MIN_THICK: f64 = 3.0;
pub const MAX_BRIDGE: f64 = 10.0;
pub const SHORT_BRIDGE: f64 = 6.0;
pub const MAX_STAGGER: f64 = 0.15;
pub const MAX_ZIGZAG: f64 = 0.5;
pub const MAX_ANGLE: f64 = 89.0;
pub const MAX_STRINGERS: f64 = 10.0;
pub const MIN_STRINGER_GAP: f64 = 3.0;
pub const MIN_CAMBER: f64 = 0.005;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub rib_angle_1: f64,
    pub rib_angle_2: f64,
    pub rib_spacing_1: f64,
    pub rib_spacing_2: f64,
    pub rib_start_z: f64,
    pub rib_end_z: f64,
    pub lightening_holes: bool,
    pub slit_width: f64,
    pub rib_strip: f64,
    pub hole_shape: String,
    pub rib_return_coefficient: f64,
    pub contact_length: f64,
    pub one_sided_ribs: bool,
    pub stringers_per_bay: f64,
    pub stringer_height: f64,
    pub stringer_direction: String,
    pub stringer_position: String,
    pub stringer_zigzag: bool,
    pub stringer_zigzag_width: f64,
    pub rib_overhang_limit: f64,
    pub seam_zigzag: f64,
    pub seam_side: String,
    pub stagger_crossings: bool,
    pub top_layers: f64,
    pub bottom_layers: f64,
    pub bridge_islands: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            rib_angle_1: 45.0,
            rib_angle_2: -45.0,
            rib_spacing_1: 50.0,
            rib_spacing_2: 50.0,
            rib_start_z: 0.0,
            rib_end_z: 0.0,
            lightening_holes: true,
            slit_width: 0.02,
            rib_strip: 2.0,
            hole_shape: "straight".into(),
            rib_return_coefficient: 0.5,
            contact_length: 3.0,
            one_sided_ribs: false,
            stringers_per_bay: 1.0,
            stringer_height: 1.5,
            stringer_direction: "span".into(),
            stringer_position: "intersection".into(),
            stringer_zigzag: false,
            stringer_zigzag_width: 2.0,
            rib_overhang_limit: 65.0,
            seam_zigzag: 0.25,
            seam_side: "nearest".into(),
            stagger_crossings: false,
            top_layers: 3.0,
            bottom_layers: 3.0,
            bridge_islands: true,
        }
    }
}

impl Config {
    /// "Settings used", in the order of DEFAULTS in vase_wing.py.
    fn settings_note(&self) -> String {
        let b = |v: bool| if v { "True" } else { "False" }.to_string();
        let items: Vec<(&str, String)> = vec![
            ("rib_angle_1", fmt_g(self.rib_angle_1)),
            ("rib_angle_2", fmt_g(self.rib_angle_2)),
            ("rib_spacing_1", fmt_g(self.rib_spacing_1)),
            ("rib_spacing_2", fmt_g(self.rib_spacing_2)),
            ("rib_start_z", fmt_g(self.rib_start_z)),
            ("rib_end_z", fmt_g(self.rib_end_z)),
            ("lightening_holes", b(self.lightening_holes)),
            ("slit_width", fmt_g(self.slit_width)),
            ("rib_strip", fmt_g(self.rib_strip)),
            ("hole_shape", self.hole_shape.clone()),
            ("rib_return_coefficient", fmt_g(self.rib_return_coefficient)),
            ("contact_length", fmt_g(self.contact_length)),
            ("one_sided_ribs", b(self.one_sided_ribs)),
            ("stringers_per_bay", fmt_g(self.stringers_per_bay)),
            ("stringer_height", fmt_g(self.stringer_height)),
            ("stringer_direction", self.stringer_direction.clone()),
            ("stringer_position", self.stringer_position.clone()),
            ("stringer_zigzag", b(self.stringer_zigzag)),
            ("stringer_zigzag_width", fmt_g(self.stringer_zigzag_width)),
            ("rib_overhang_limit", fmt_g(self.rib_overhang_limit)),
            ("seam_zigzag", fmt_g(self.seam_zigzag)),
            ("seam_side", self.seam_side.clone()),
            ("stagger_crossings", b(self.stagger_crossings)),
            ("top_layers", fmt_g(self.top_layers)),
            ("bottom_layers", fmt_g(self.bottom_layers)),
            ("bridge_islands", b(self.bridge_islands)),
        ];
        format!("Settings used: {}.", items.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "))
    }
}

#[derive(Debug, Clone)]
pub enum PlanError {
    Refuse(String),
    /// Some layers failed. Joining the holes to the other skin may still work.
    NoLine(String, f64),
}

impl PlanError {
    pub fn message(&self) -> &str {
        match self {
            PlanError::Refuse(m) | PlanError::NoLine(m, _) => m,
        }
    }
}

fn refuse<T>(m: impl Into<String>) -> Result<T, PlanError> {
    Err(PlanError::Refuse(m.into()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Join,
    Web,
    Rib,
    Stringer,
}

/// One row of a slit: (layer, x, y from, y to).
pub type SlitRow = (usize, f64, f64, f64);

/// Every cut and added strip, so the converter can build a solid. Lists stop at the last layer with material.
#[derive(Default)]
pub struct Record {
    pub turn: f64,
    pub dz: Vec<f64>,
    pub slits: BTreeMap<(Kind, i64), Vec<SlitRow>>,
    pub layers: Vec<Geom>,
    pub split: Option<usize>,
    pub section: Vec<Geom>,
    pub fills: Vec<Geom>,
    pub combs: BTreeMap<usize, Vec<Geom>>,
    pub seats: Vec<Geom>,
    pub sides: Vec<Vec<Geom>>,
    pub loose: Option<usize>,
    pub ties: Vec<Geom>,
}

// ------------------------------------------------------------------ formatting like Python
/// Python's format(x, "g").
pub fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return format!("{x}");
    }
    let e = format!("{:.5e}", x);
    let exp: i32 = e.split('e').nth(1).unwrap().parse().unwrap();
    if !(-4..6).contains(&exp) {
        let (m, _) = e.split_once('e').unwrap();
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        return format!("{m}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs());
    }
    let dec = (5 - exp).max(0) as usize;
    let s = format!("{:.*}", dec, x);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

/// Python's str() of a float already rounded to one decimal.
fn py_float(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{:.1}", x)
    } else {
        format!("{}", x)
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// numpy.arange(start, stop, step), for a positive step.
fn arange(start: f64, stop: f64, step: f64) -> Vec<f64> {
    let n = ((stop - start) / step).ceil();
    if !(n > 0.0) {
        return vec![];
    }
    (0..n as usize).map(|k| start + k as f64 * step).collect()
}

/// numpy.searchsorted, side left.
fn ss_left(zs: &[f64], v: f64) -> usize {
    zs.partition_point(|&z| z < v)
}

/// numpy.searchsorted, side right.
fn ss_right(zs: &[f64], v: f64) -> usize {
    zs.partition_point(|&z| z <= v)
}

fn clip(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

// ------------------------------------------------------------------ geometry helpers
/// Hairline grooves cut into the walls of holes. A seam replaces them, and crossing one would leave slivers.
fn grooves(g: &Geom, width: f64) -> Geom {
    let mut out: Vec<Poly> = Vec::new();
    for p in g.parts_ref(0.0) {
        for h in p.hole_polys() {
            let hg = h.to_geom();
            let wide = hg.mitre(-width / 2.0).buffer(width / 2.0 + 1e-3, Join::Mitre);
            if !wide.is_empty() {
                out.extend(hg.difference(&wide).parts(0.02));
            }
        }
    }
    union_polys(&out)
}

/// Openings from hairline slots just behind the skin out through it, kept as a double wall.
fn slots(g: &Geom, near: f64, width: f64) -> Geom {
    let mut out: Vec<Geom> = Vec::new();
    for p in g.parts_ref(0.0) {
        for h in p.hole_polys() {
            if h.area() <= 0.02 || !h.to_geom().mitre(-width / 2.0).is_empty() {
                continue;
            }
            let (a, b, d) = closest_pair(&[&h.ext], &[&p.ext]);
            if d < near && d > 1e-6 {
                let (ux, uy) = ((b[0] - a[0]) / d * 0.05, (b[1] - a[1]) / d * 0.05);
                out.push(seg_rect([a[0] - ux, a[1] - uy], [b[0] + ux, b[1] + uy], 0.03));
            }
        }
    }
    union_all(out.iter())
}

fn sum_len(c: &[(f64, f64)]) -> f64 {
    c.iter().map(|(a, b)| b - a).sum()
}

// ------------------------------------------------------------------ the planner
/// S: solid cross-section per layer, zs: heights. Returns the slit layers and the notes.
pub fn plan(s: &[Geom], zs: &[f64], lw: f64, cfg: &Config, rec: Option<&mut Record>) -> Result<(Vec<Geom>, Vec<String>), PlanError> {
    let full: Vec<bool> = s.iter().map(|g| !g.parts_ref(0.05).is_empty()).collect();
    if !full.iter().any(|f| *f) {
        return refuse("No material found in any layer. Is this one solid wing panel?");
    }
    let n = full.len() - full.iter().rev().position(|f| *f).unwrap();
    if let Some(k) = full[..n].iter().position(|f| !*f) {
        return refuse(format!("No material found at {:.1} mm, with the wing above it. Is this one solid wing panel?", zs[k]));
    }
    if n < 2 {
        return refuse("The wing is only one layer high.");
    }
    let side = seam_side(cfg)?;
    let mut tmp = Record::default();
    let rec = rec.unwrap_or(&mut tmp);
    let (mut out, note) = match plan_inner(&s[..n], &zs[..n], lw, cfg, None, rec) {
        Ok(r) => r,
        Err(PlanError::NoLine(m, turn)) => {
            if side != "nearest" {
                return Err(PlanError::NoLine(
                    format!("{m} The seams were kept on the {side} skin. seam_side nearest lets them move to the other skin, which may work."),
                    turn,
                ));
            }
            match plan_inner(&s[..n], &zs[..n], lw, cfg, Some(turn + 180.0), rec) {
                Ok(r) => r,
                Err(_) => return Err(PlanError::NoLine(m, turn)),
            }
        }
        Err(e) => return Err(e),
    };
    out.extend((n..s.len()).map(|_| Geom::empty()));
    Ok((out, note))
}

fn seam_side(cfg: &Config) -> Result<String, PlanError> {
    let side = cfg.seam_side.trim().to_lowercase();
    if !["nearest", "bottom", "top"].contains(&side.as_str()) {
        return refuse("seam_side must be nearest, bottom or top.");
    }
    Ok(side)
}

/// Mean camber of sections laid with the chord along x, as a part of the chord. Positive bulges toward +y.
pub fn camber(s: &[Geom]) -> f64 {
    let (mut total, mut weight) = (0.0, 0.0);
    let step = (s.len() / 40).max(1);
    for g in s.iter().step_by(step) {
        let g = g.fill();
        if g.is_empty() {
            continue;
        }
        let [x0, _, x1, _] = g.bounds();
        let c = x1 - x0;
        if c < 5.0 {
            continue;
        }
        let xe = [x0 + 0.01 * c, x1 - 0.01 * c];
        let ends: Vec<Vec<(f64, f64)>> = xe.iter().map(|&x| g.column(x)).collect();
        if ends.iter().any(|e| e.is_empty()) {
            continue;
        }
        let mid = |e: &Vec<(f64, f64)>| (e[0].0 + e[e.len() - 1].1) / 2.0;
        let (xa, ya, xb, yb) = (xe[0], mid(&ends[0]), xe[1], mid(&ends[1]));
        let mut mids = Vec::new();
        for k in 0..37 {
            let x = x0 + 0.05 * c + (0.9 * c) * k as f64 / 36.0;
            let col = g.column(x);
            if !col.is_empty() {
                mids.push(mid(&col) - (ya + (yb - ya) * (x - xa) / (xb - xa)));
            }
        }
        if !mids.is_empty() {
            total += mids.iter().sum::<f64>() / mids.len() as f64;
            weight += c;
        }
    }
    if weight > 0.0 {
        total / weight
    } else {
        0.0
    }
}

/// Turn that lays the chord along x, with the skin the seams open through underneath.
pub fn chord_angle(s: &[Geom], side: &str) -> Result<f64, PlanError> {
    let r = &s[s.len() / 2];
    if r.is_empty() {
        return refuse("No material found halfway up. Is this one solid wing panel?");
    }
    let (a, _, _) = min_rect(&r.fill());
    let ang = (a + 90.0).rem_euclid(180.0) - 90.0;
    let (mut below, mut above) = (1e9_f64, 1e9_f64);
    for g in s.iter().step_by(4) {
        for p in g.rotate(-ang).parts(1.0) {
            let shell = p.shell();
            for h in p.hole_polys() {
                let x = (h.bb[0] + h.bb[2]) / 2.0;
                let (a, b) = (h.column(x), shell.column(x));
                if h.area() > 0.5 && !a.is_empty() && !b.is_empty() {
                    below = below.min(a[0].0 - b[0].0);
                    above = above.min(b[b.len() - 1].1 - a[a.len() - 1].1);
                }
            }
        }
    }
    if side == "nearest" {
        return Ok(if below <= above { ang } else { ang + 180.0 });
    }
    let rot: Vec<Geom> = s.iter().map(|g| g.rotate(-ang)).collect();
    let cam = camber(&rot);
    if cam.abs() < MIN_CAMBER {
        return Ok(ang);
    }
    Ok(if (cam > 0.0) == (side == "bottom") { ang } else { ang + 180.0 })
}

#[derive(Clone, Copy, Debug)]
pub struct RibSeg {
    pub k: i64,
    pub x: f64,
    pub y: f64,
    pub d: f64,
}

fn rib_box(r: &RibSeg, hs: f64) -> Geom {
    boxg(r.x - hs, r.y - if r.k < 0 { r.d } else { 0.0 }, r.x + hs, r.y + if r.k > 0 { r.d } else { 0.0 })
}

struct Track {
    at: BTreeMap<usize, usize>,
    x: HashMap<usize, f64>,
    xw: HashMap<usize, f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Straight,
    Arc,
    Parabola,
}

/// Everything a rib needs to know about the wing.
struct RibCtx<'a> {
    n: usize,
    zs: &'a [f64],
    dz: &'a [f64],
    xs: &'a [[f64; 4]],
    f: &'a [Geom],
    near: &'a [Geom],
    near_up: &'a [Geom],
    apart: &'a [Geom],
    starts: &'a [Vec<Pt>],
    gap: f64,
    lw: f64,
    stub: f64,
    one_sided: bool,
    shape: Shape,
    contact: f64,
    rib_rate: f64,
    back_rate: f64,
}

struct Row {
    x: f64,
    skin: (f64, f64),
    full: (f64, f64),
    on: (bool, bool),
}

impl<'a> RibCtx<'a> {
    /// Depth cut from a rib. at: (height to the nearest crossing, half the height between crossings).
    fn hole_cut(&self, at: Option<(f64, f64)>, s: f64) -> f64 {
        let Some((a0, a1)) = at else { return 0.0 };
        let (u, w) = (a0 - self.contact / 2.0, a1 - self.contact / 2.0);
        if u <= 0.0 || w <= 0.0 {
            return 0.0;
        }
        if self.shape == Shape::Straight {
            return u * self.back_rate;
        }
        let u = w.min(u * self.back_rate);
        if s <= 0.0 || u <= 0.0 {
            return 0.0;
        }
        let v = (w - u).max(0.0);
        if self.shape == Shape::Parabola {
            return s * (1.0 - (v / w).powi(2));
        }
        if s >= w {
            return (w * w - v * v).sqrt();
        }
        let r = (w * w + s * s) / (2.0 * s);
        (r * r - v * v).sqrt() - (r - s)
    }

    /// depth: a stringer, which reaches this far in from each skin and no further. Returns whether any of it was kept.
    #[allow(clippy::too_many_arguments)]
    fn rib(
        &self,
        ribs: &mut [Vec<RibSeg>],
        ids: &mut i64,
        xf: &dyn Fn(f64) -> f64,
        opened: &dyn Fn(f64) -> Option<(f64, f64)>,
        i_from: usize,
        i_to: usize,
        depth: Option<f64>,
    ) -> bool {
        *ids += 1;
        let id = *ids;
        let sided = self.one_sided && depth.is_none();
        let mut kept = false;
        let gap = self.gap;
        let mut rows: Vec<Option<Row>> = (i_from..i_to).map(|_| None).collect();
        for i in i_from..i_to {
            let x = xf(self.zs[i]);
            if !(self.xs[i][0] + 1.5 < x && x < self.xs[i][2] - 1.5) {
                continue;
            }
            let c = self.f[i].column(x);
            if c.is_empty() || c[c.len() - 1].1 - c[0].0 < MIN_THICK || c.iter().map(|q| q.1 - q.0).fold(f64::INFINITY, f64::min) <= gap {
                continue;
            }
            let (y0, y1) = (c[0].0, c[c.len() - 1].1);
            let mid = (y0 + y1) / 2.0;
            let mut top = if sided { c[0].1 - gap } else { (mid - gap / 2.0).min(c[0].1 - gap) };
            let free_top = top;
            for a in self.near[i].column(x) {
                if a.1 > y0 {
                    top = top.min(a.0);
                }
            }
            let mut bot = (if sided { top + gap } else { mid + gap / 2.0 }).max(c[c.len() - 1].0 + gap);
            let free = (free_top, bot);
            for a in self.near_up[i].column(x) {
                if a.0 < y1 {
                    bot = bot.max(a.1);
                }
            }
            let on = (top < free.0, bot > free.1);
            for a in self.apart[i].column(x) {
                if a.1 > y0 {
                    top = top.min(a.0);
                }
                if a.0 < y1 {
                    bot = bot.max(a.1);
                }
            }
            let (mut nl, mut nu) = ((top - y0).max(0.0), (y1 - bot).max(0.0));
            if sided && c.len() == 1 && top >= free_top - 0.01 {
                nu = 0.0;
            }
            for p in &self.starts[i] {
                if (p[0] - x).abs() < 1.5 * self.lw {
                    if p[1] < mid {
                        nl = 0.0;
                    } else {
                        nu = 0.0;
                    }
                }
            }
            rows[i - i_from] = Some(Row { x, skin: (y0, y1), full: (nl, nu), on });
        }
        let at: Vec<Option<(f64, f64)>> = (i_from..i_to).map(|i| if rows[i - i_from].is_some() { opened(self.zs[i]) } else { None }).collect();
        for e in 0..2 {
            let pick = |t: (f64, f64)| if e == 0 { t.0 } else { t.1 };
            let pickb = |t: (bool, bool)| if e == 0 { t.0 } else { t.1 };
            let mut cut: Vec<Option<f64>> = (i_from..i_to)
                .map(|i| rows[i - i_from].as_ref().map(|r| self.hole_cut(at[i - i_from], pick(r.full) - self.stub)))
                .collect();
            if self.shape != Shape::Straight || self.rib_rate < self.back_rate {
                if i_to >= 2 {
                    let mut i = i_to as i64 - 2;
                    while i >= i_from as i64 {
                        let iu = i as usize;
                        if let (Some(a), Some(b)) = (cut[iu - i_from], cut[iu + 1 - i_from]) {
                            cut[iu - i_from] = Some(a.min(b + self.dz[iu + 1] * self.rib_rate));
                        }
                        i -= 1;
                    }
                }
            }
            let mut ahead = vec![0.0; i_to - i_from];
            let mut reach: Option<f64> = None;
            for i in (i_from..i_to).rev() {
                if let Some(r) = &rows[i - i_from] {
                    if pickb(r.on) {
                        reach = Some(self.zs[i]);
                    }
                }
                ahead[i - i_from] = match reach {
                    None => 1e9,
                    Some(z) => z - self.zs[i],
                };
            }
            let mut last = 0.0;
            for i in i_from..i_to {
                let mut d = 0.0;
                if let Some(r) = &rows[i - i_from] {
                    let fe = pick(r.full);
                    d = fe.min(self.stub.max(fe - cut[i - i_from].unwrap().min(ahead[i - i_from] * self.rib_rate)));
                    let mut on = r.on;
                    if let Some(dp) = depth {
                        d = if fe >= dp { dp } else { 0.0 };
                        on = (false, false);
                    }
                    if (i > i_from || i_from > 0)
                        && !(pickb(on) && d <= SHORT_BRIDGE && (i_from == 0 || self.zs[i] - self.zs[i_from] >= d / self.rib_rate))
                    {
                        d = d.min(last + self.dz[i] * self.rib_rate);
                    }
                    if d > 0.25 {
                        ribs[i].push(RibSeg { k: if e == 0 { id } else { -id }, x: r.x, y: pick(r.skin), d });
                        kept = true;
                    }
                }
                last = d;
            }
        }
        let _ = self.n;
        kept
    }
}

/// Slits that close the upward faces.
struct CombCtx<'a> {
    room: &'a [Geom],
    f: &'a [Geom],
    pitch: f64,
    hs: f64,
    gap: f64,
}

type Found = Vec<(i64, Geom)>;

impl<'a> CombCtx<'a> {
    /// Parallel slits across a face. Each opens through the skin at one end and stops short of everything else.
    fn comb(&self, ids: &mut i64, i: usize, face: &Geom, block: &Geom, lean: f64, half: f64) -> Found {
        let (f_, r_, b_, o_) = (face.rotate(lean), self.room[i].rotate(lean), block.rotate(lean), self.f[i].rotate(lean));
        let mut found = Vec::new();
        if f_.is_empty() {
            return found;
        }
        let [x0, _, x1, _] = f_.bounds();
        let (hs, pitch) = (self.hs, self.pitch);
        let j0 = ((x0 + 0.1) / pitch - half).ceil() as i64;
        let j1 = ((x1 - 0.1) / pitch - half).trunc() as i64;
        for j in j0..=j1 {
            let x = (j as f64 + half) * pitch;
            let spans = o_.column(x);
            let edge: Vec<f64> = spans.iter().flat_map(|c| [c.0, c.1]).collect();
            let near_edge = |y: f64| edge.iter().map(|q| (y - q).abs()).fold(f64::INFINITY, f64::min) < 0.05;
            let every = b_.column(x);
            let rc = [r_.column(x - hs), r_.column(x + hs)];
            for (mut y0, mut y1) in f_.column(x) {
                let (mut free0, mut free1) = (near_edge(y0), near_edge(y1));
                let ins: Vec<Vec<(f64, f64)>> = rc.iter().map(|c| c.iter().filter(|q| q.1 > y0 && q.0 < y1).cloned().collect()).collect();
                if ins.iter().any(|q| q.is_empty()) {
                    continue;
                }
                let lo_ = ins.iter().map(|q| q[0].0).fold(y0, f64::max);
                let hi_ = ins.iter().map(|q| q[q.len() - 1].1).fold(y1, f64::min);
                let walls: Vec<(f64, f64)> = every.iter().filter(|a| a.1 > y0 && a.0 < y1).cloned().collect();
                let (skin0, skin1) = spans.iter().find(|(a, c)| a - 0.05 <= y0 && y1 <= c + 0.05).cloned().unwrap_or((y0, y1));
                let reach0 = !free0 && y0 - skin0 <= MAX_BRIDGE && !every.iter().any(|a| a.1 > skin0 && a.0 < y0);
                let reach1 = !free1 && skin1 - y1 <= MAX_BRIDGE && !every.iter().any(|a| a.1 > y1 && a.0 < skin1);
                if !walls.is_empty() || !(free0 || free1) {
                    if reach0 && (!walls.is_empty() || !reach1 || y0 - skin0 <= skin1 - y1) {
                        y0 = skin0;
                        free0 = true;
                    }
                    if reach1 && (!walls.is_empty() || !free0) {
                        y1 = skin1;
                        free1 = true;
                    }
                }
                let mut ends: Vec<(f64, f64)> = Vec::new();
                if !walls.is_empty() {
                    if free0 {
                        ends.push((y0 - 1.0, walls[0].0.min(hi_)));
                    }
                    if free1 {
                        ends.push((walls[walls.len() - 1].1.max(lo_), y1 + 1.0));
                    }
                } else if free0 && (j.rem_euclid(2) == 1 || !free1) {
                    ends.push((y0 - 1.0, hi_));
                } else if free1 {
                    ends.push((lo_, y1 + 1.0));
                }
                for (a, c) in ends {
                    if c - a > 1.25 {
                        *ids += 1;
                        found.push((*ids, boxg(x - hs, a, x + hs, c).rotate(-lean)));
                    }
                }
            }
        }
        found
    }

    /// The part of a face that these slits leave open.
    fn bare(&self, face: &Geom, block: &Geom, new: &Found) -> Geom {
        let mut all = vec![block.clone()];
        all.extend(new.iter().map(|(_, q)| q.mitre(self.pitch / 2.0 + 0.05)));
        let g = face.difference(&union_all(all.iter()));
        g.mitre(-0.4).mitre(0.4)
    }

    /// Diagonal slits. Strips that no diagonal reaches, such as beside a pocket, get straight ones first.
    #[allow(clippy::too_many_arguments)]
    fn comb_all(&self, ids: &mut i64, i: usize, face: &Geom, block: &Geom, turned: f64, half: f64, least: f64) -> Found {
        let mut new = self.comb(ids, i, face, block, turned, half);
        let missed = self.bare(face, block, &new).parts(least);
        if !missed.is_empty() {
            let zone = union_all(missed.iter().map(|q| boxg(q.bb[0] - 0.3, -FAR, q.bb[2] + 0.3, FAR)).collect::<Vec<_>>().iter());
            new = self.comb(ids, i, &face.intersection(&zone), block, 0.0, half);
            let rest = union_polys(&face.difference(&zone).parts(2.0));
            if !rest.is_empty() {
                let mut bl = vec![block.clone()];
                bl.extend(new.iter().map(|(_, q)| q.buf(self.gap)));
                let more = self.comb(ids, i, &rest, &union_all(bl.iter()), turned, half);
                new.extend(more);
            }
        }
        new
    }
}

fn nozzle_start_points(shapes: &[Geom], points: &[Pt], from: usize, lw: f64) -> Vec<(usize, Vec<Pt>)> {
    let mut res = Vec::new();
    let mut points = points.to_vec();
    for (i, s) in shapes.iter().enumerate().skip(from) {
        let e = s.mitre(-lw / 2.0).parts(0.0);
        if e.is_empty() || points.is_empty() {
            break;
        }
        let ring = &e.iter().max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap()).unwrap().ext;
        let moved: Vec<Pt> = points.iter().map(|&p| ring_nearest(ring, p)).collect();
        let mut order: Vec<(i64, i64)> = Vec::new();
        let mut val: HashMap<(i64, i64), Pt> = HashMap::new();
        for p in moved {
            let k = ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64);
            if !val.contains_key(&k) {
                order.push(k);
            }
            val.insert(k, p);
        }
        points = order.iter().map(|k| val[k]).collect();
        res.push((i, points.clone()));
    }
    res
}

#[allow(clippy::needless_range_loop)]
fn plan_inner(s_in: &[Geom], zs: &[f64], lw: f64, cfg: &Config, turn: Option<f64>, rec: &mut Record) -> Result<(Vec<Geom>, Vec<String>), PlanError> {
    let n = s_in.len();
    #[cfg(not(target_arch = "wasm32"))] let t0 = std::time::Instant::now();
    macro_rules! tick { ($l:expr) => { #[cfg(not(target_arch = "wasm32"))] if std::env::var("VW_TIMING").is_ok() { eprintln!("{:>8.2}s {}", t0.elapsed().as_secs_f64(), $l); } } }
    let mut note: Vec<String> = Vec::new();
    let mut dz = vec![0.0; n];
    dz[0] = zs[1] - zs[0];
    for i in 1..n {
        dz[i] = zs[i] - zs[i - 1];
    }
    let (slit, stub) = (cfg.slit_width, cfg.rib_strip);
    let mut sets: Vec<(f64, f64)> = Vec::new();
    for (j, a, p) in [(1, cfg.rib_angle_1, cfg.rib_spacing_1), (2, cfg.rib_angle_2, cfg.rib_spacing_2)] {
        if p == 0.0 {
            continue;
        }
        if p < 5.0 {
            return refuse(format!("rib_spacing_{j} must be 0 (off) or at least 5 mm."));
        }
        if a.abs() > MAX_ANGLE {
            return refuse(format!("rib_angle_{j} must be between -{MAX_ANGLE:.0} and {MAX_ANGLE:.0} degrees, or the ribs would print over air."));
        }
        sets.push((a.to_radians().tan(), p));
    }
    let (start, end) = (cfg.rib_start_z, cfg.rib_end_z);
    if !(start >= 0.0 && end >= 0.0) {
        return refuse("rib_start_z and rib_end_z must be 0 or more, in mm above the bed.");
    }
    if end != 0.0 && end <= start {
        return refuse(format!("rib_end_z ({} mm) must be above rib_start_z ({} mm), or 0 to run the ribs to the top.", fmt_g(end), fmt_g(start)));
    }
    if start > zs[n - 1] {
        return refuse(format!(
            "rib_start_z ({} mm) is above the top of the wing. To leave out the ribs, set rib_spacing_1 and rib_spacing_2 to 0.",
            fmt_g(start)
        ));
    }
    let rib_from = ss_left(zs, start);
    let rib_to = if end != 0.0 { ss_right(zs, end) } else { n };
    if rib_from >= rib_to {
        return refuse(format!("No layer lies between rib_start_z ({} mm) and rib_end_z ({} mm).", fmt_g(start), fmt_g(end)));
    }
    if !sets.is_empty() && (rib_from > 0 || rib_to < n) {
        note.push(format!(
            "Ribs only from {:.1} mm to {:.1} mm. Spar holes and pockets are still joined to the skin outside that range.",
            zs[rib_from],
            zs[rib_to - 1]
        ));
    }
    let shape = match cfg.hole_shape.trim().to_lowercase().as_str() {
        "straight" => Shape::Straight,
        "arc" => Shape::Arc,
        "parabola" => Shape::Parabola,
        _ => return refuse("hole_shape must be straight, arc or parabola."),
    };
    let contact = cfg.contact_length;
    if !(0.0..=50.0).contains(&contact) {
        return refuse("contact_length must be 0 to 50 mm.");
    }
    let one_sided = cfg.one_sided_ribs;
    let overhang = cfg.rib_overhang_limit;
    if !(overhang > 0.0 && overhang <= 90.0) {
        return refuse("rib_overhang_limit must be more than 0 and at most 90 degrees from vertical. 90 means no limit.");
    }
    let r12 = |v: f64| (v * 1e12).round() / 1e12;
    let rib_rate = if overhang >= 90.0 { 1e6 } else { r12(overhang.to_radians().tan()) };
    let back = cfg.rib_return_coefficient;
    if !(0.0..=1.0).contains(&back) {
        return refuse("rib_return_coefficient must be 0 to 1. 0.5 gives 45 degree edges, 1 returns to the skin at once.");
    }
    let back_rate = if back >= 1.0 { 1e6 } else { r12((back * 90.0).to_radians().tan()) };
    let (stringers_f, stringer_h) = (cfg.stringers_per_bay, cfg.stringer_height);
    if stringers_f != stringers_f.trunc() || !(0.0..=MAX_STRINGERS).contains(&stringers_f) {
        return refuse(format!("stringers_per_bay must be a whole number from 0 to {}.", MAX_STRINGERS as i64));
    }
    let stringers = stringers_f as usize;
    if stringers > 0 && !(0.5..=20.0).contains(&stringer_h) {
        return refuse("stringer_height must be 0.5 to 20 mm.");
    }
    let (stringer_zig, stringer_zw) = (cfg.stringer_zigzag, cfg.stringer_zigzag_width);
    let on_crossings = match cfg.stringer_position.trim().to_lowercase().as_str() {
        "bay" => false,
        "intersection" => true,
        _ => return refuse("stringer_position must be bay or intersection."),
    };
    let along_ribs = match cfg.stringer_direction.trim().to_lowercase().as_str() {
        "span" => false,
        "ribs" => true,
        _ => return refuse("stringer_direction must be span or ribs."),
    };
    if stringers > 0 && stringer_zig && !(0.6..=20.0).contains(&stringer_zw) {
        return refuse("stringer_zigzag_width must be 0.6 to 20 mm. A narrower zigzag would not cross the gap between the lines.");
    }
    if stringers > 0 && sets.is_empty() {
        return refuse("stringers_per_bay needs at least one set of ribs, whose spacing sets the gaps the stringers divide.");
    }
    if cfg.seam_zigzag > MAX_ZIGZAG {
        note.push(format!(
            "seam_zigzag {} is more than the largest, {}, so {} was used.",
            fmt_g(cfg.seam_zigzag),
            fmt_g(MAX_ZIGZAG),
            fmt_g(MAX_ZIGZAG)
        ));
    }
    let gap = lw * 1.55;
    let hs = slit / 2.0;
    let mut s: Vec<Geom> = s_in.iter().map(|g| union_polys(&g.parts(0.05))).collect();
    let thin: Vec<Geom> = s.iter().map(|g| grooves(g, 0.3)).collect();
    let slot: Vec<Geom> = s.iter().map(|g| slots(g, gap, 0.3)).collect();
    let nslot = slot.iter().filter(|t| !t.is_empty()).count();
    if nslot > 0 {
        note.push(format!("Kept a hairline slot just behind the skin in {nslot} layers, as a double wall that the line runs in and out of."));
    }
    for i in 0..n {
        if !thin[i].is_empty() {
            s[i] = s[i].union(&thin[i].mitre(2e-3));
        }
    }
    let nthin = thin.iter().filter(|t| !t.is_empty()).count();
    if nthin > 0 {
        note.push(format!("Filled hairline grooves inside holes in {nthin} layers. The new seams replace them."));
    }
    for i in 0..n {
        if !slot[i].is_empty() {
            s[i] = s[i].difference(&slot[i]);
        }
    }

    tick!("grooves and slots");
    // work in a frame with the chord along x
    let side_name = seam_side(cfg)?;
    let ang = match turn {
        None => chord_angle(&s, &side_name)?,
        Some(t) => t,
    };
    let mut s: Vec<Geom> = s.iter().map(|g| g.rotate(-ang)).collect();
    let b = s[n / 2].fill().bounds();
    if (b[2] - b[0]) < 2.0 * (b[3] - b[1]) {
        return refuse("This does not look like a wing standing on end. Rotate it so the span points up.");
    }
    let cam = camber(&s);
    if side_name != "nearest" && cam.abs() < MIN_CAMBER {
        return refuse(format!(
            "seam_side {side_name} needs a cambered section, but this one is symmetric (mean camber {:.1}% of the chord), so it has no top or bottom. Use seam_side nearest.",
            100.0 * cam.abs()
        ));
    }
    if cam.abs() >= MIN_CAMBER {
        note.push(format!(
            "Spar holes and pockets open through the {} skin (mean camber {:.1}% of the chord), {}",
            if cam > 0.0 { "bottom" } else { "top" },
            100.0 * cam.abs(),
            if side_name != "nearest" {
                "as seam_side asked."
            } else if turn.is_none() {
                "the skin they sit nearest."
            } else {
                "the skin they sit furthest from, because the near one did not give one line."
            }
        ));
    } else {
        note.push(format!(
            "The section is symmetric, so it has no top or bottom. Spar holes and pockets open through the skin they sit {}",
            if turn.is_none() { "nearest." } else { "furthest from, because the near one did not give one line." }
        ));
    }

    if cfg.stagger_crossings && sets.len() == 2 && (sets[0].1 - sets[1].1).abs() < 0.02 * sets[0].1 && (sets[0].0 - sets[1].0).abs() > 0.05 {
        let wide = 1.0 + MAX_STAGGER.min(1.0 / ((b[2] - b[0]) / sets[1].1).round().max(1.0));
        sets[1] = (sets[1].0, sets[1].1 * wide);
        note.push(format!(
            "Second rib spacing widened by {:.0}% to {:.1} mm, so the ribs do not all cross on the same layer. Turn off staggering to keep the spacings equal.",
            100.0 * (wide - 1.0),
            sets[1].1
        ));
    }

    tick!("chord frame");
    // layers that split into pieces
    let pieces: Vec<usize> = s.iter().map(|g| g.parts_ref(1.0).len()).collect();
    for i in 0..n {
        if pieces[i] > 1 {
            s[i] = union_polys(&s[i].parts(1.0));
        }
    }
    let untied = s.clone();
    let mut tied = vec![false; n];
    let mut split: Option<usize> = None;
    let mut gaps: Vec<(f64, f64)> = Vec::new();
    if pieces.iter().max().cloned().unwrap_or(0) > 1 {
        let sp = pieces.iter().position(|&k| k > 1).unwrap();
        split = Some(sp);
        let where_ = format!("From {:.1} mm up, the wing splits into {} separate pieces, which one line cannot print.", zs[sp], pieces[sp]);
        if sp == 0 {
            return refuse(format!("{where_} Try standing it on its other end."));
        }
        if !cfg.bridge_islands {
            return refuse(format!("{where_} Set bridge_islands to true in the plugin's Config tab to tie them together with a strip that you cut off after printing."));
        }
        let last = (sp..n).find(|&i| pieces[i] < 2).unwrap_or(n);
        if pieces[last..].iter().cloned().max().unwrap_or(1) > 1 {
            return refuse(format!("{where_} It splits more than once along the span, which this version cannot tie together."));
        }
        let mut ps = s[sp].parts(0.0);
        ps.sort_by(|a, b| a.bb[0].partial_cmp(&b.bb[0]).unwrap());
        gaps = ps.windows(2).map(|w| (w[0].bb[2], w[1].bb[0])).collect();
        let near2: Vec<(Pt, Pt, f64)> = ps
            .windows(2)
            .map(|w| {
                let ra: Vec<&Ring> = w[0].rings().collect();
                let rb: Vec<&Ring> = w[1].rings().collect();
                closest_pair(&ra, &rb)
            })
            .collect();
        let longest = near2.iter().map(|q| q.2).fold(0.0, f64::max);
        if last < n && longest > MAX_BRIDGE {
            return refuse(format!("{where_} They join again at {:.1} mm, so a wide wall there would start in mid-air. Try its other end.", zs[last]));
        }
        let short = near2.iter().all(|q| q.2 <= MAX_BRIDGE);
        let length;
        if short {
            let mut ties = Vec::new();
            for &(a, b, l) in &near2 {
                let (ux, uy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
                ties.push(seg_rect([a[0] - ux, a[1] - uy], [b[0] + ux, b[1] + uy], gap / 2.0));
            }
            for i in sp..last {
                let mut all = vec![s[i].clone()];
                all.extend(ties.iter().cloned());
                s[i] = union_all(all.iter());
                tied[i] = true;
            }
            length = near2.iter().map(|q| q.2).sum::<f64>();
        } else {
            if gaps.iter().any(|(g0, g1)| g1 <= g0) {
                return refuse(format!("{where_} They overlap along the chord, so they cannot be tied along the skin."));
            }
            let whole = s[sp - 1].fill();
            let ends = [gaps[0].0 - 1.0, gaps[gaps.len() - 1].1 + 1.0];
            let skin_band = |sign: f64| -> Option<Poly> {
                let b = whole.difference(&whole.translate(0.0, sign * gap));
                let b = b.intersection(&boxg(ends[0] - 1.0, -FAR, ends[1] + 1.0, FAR));
                b.parts(0.0).into_iter().max_by(|a, c| a.area().partial_cmp(&c.area()).unwrap())
            };
            let broken = |b: &Poly| b.bb[0] > gaps[0].0 || b.bb[2] < gaps[gaps.len() - 1].1;
            let mut best: Option<(bool, f64, f64, Poly)> = None;
            for q in [1.0, -1.0] {
                if let Some(bd) = skin_band(q) {
                    let key = (broken(&bd), bd.to_geom().length(), q);
                    let better = match &best {
                        None => true,
                        Some((b0, l0, q0, _)) => (key.0, key.1, key.2).partial_cmp(&(*b0, *l0, *q0)) == Some(std::cmp::Ordering::Less),
                    };
                    if better {
                        best = Some((key.0, key.1, key.2, bd));
                    }
                }
            }
            let Some((_, k, sign, band)) = best else {
                return refuse(format!("{where_} They cannot be tied along the skin."));
            };
            let band = band.to_geom();
            let back_i = ss_left(zs, zs[sp - 1] - 5.0);
            let old = s[back_i].fill();
            let edge = |g: &Geom, x: f64| -> Option<f64> {
                let c = g.column(x);
                if c.is_empty() {
                    None
                } else if sign > 0.0 {
                    Some(c[0].0)
                } else {
                    Some(c[c.len() - 1].1)
                }
            };
            let dzh = zs[sp - 1] - zs[back_i];
            let rate: Vec<f64> = ends
                .iter()
                .map(|&x| match (edge(&whole, x), edge(&old, x)) {
                    (Some(a), Some(b)) if dzh > 0.0 => (a - b) / dzh,
                    _ => 0.0,
                })
                .collect();
            let tilt = (rate[1] - rate[0]) / (ends[1] - ends[0]);
            let mut legs: BTreeMap<(usize, bool), f64> = BTreeMap::new();
            for i in sp..last {
                let mut ps = s[i].parts(0.0);
                ps.sort_by(|a, b| a.bb[0].partial_cmp(&b.bb[0]).unwrap());
                if ps.len() != gaps.len() + 1 {
                    return refuse(format!("{where_} The number of pieces changes higher up, which this version cannot tie together."));
                }
                let up = zs[i] - zs[sp - 1];
                let moved = band.affine([1.0, 0.0, tilt * up, 1.0, 0.0, (rate[0] - tilt * ends[0]) * up]);
                let mut add: Vec<Geom> = ps.windows(2).map(|w| moved.intersection(&boxg(w[0].bb[2] - 0.8, -FAR, w[1].bb[0] + 0.8, FAR))).collect();
                for j in 0..ps.len() - 1 {
                    let (p, q) = (&ps[j], &ps[j + 1]);
                    for (e, x, is_q) in [(p, p.bb[2] - 0.1 - gap / 2.0, false), (q, q.bb[0] + 0.1 + gap / 2.0, true)] {
                        let (a, c) = (e.column(x), add[j].column(x));
                        if a.is_empty() || c.is_empty() || e.to_geom().intersection(&add[j]).area() > 0.1 {
                            continue;
                        }
                        let (m1, m2) = ((a[0].0 + a[0].1) / 2.0, (c[0].0 + c[0].1) / 2.0);
                        let (y0, y1) = (m1.min(m2), m1.max(m2));
                        if y1 - y0 > MAX_BRIDGE {
                            return refuse(format!("{where_} A piece stands {:.0} mm from the skin, too far to tie to it.", y1 - y0));
                        }
                        legs.insert((j, is_q), y1 - y0);
                        add.push(boxg(x - gap / 2.0, y0, x + gap / 2.0, y1));
                    }
                }
                let mut all = vec![s[i].clone()];
                all.extend(add);
                s[i] = union_all(all.iter());
                tied[i] = true;
            }
            length = k / 2.0 - 4.0 + legs.values().sum::<f64>();
        }
        note.push(format!(
            "CUT OFF AFTER PRINTING: a double line about {:.0} mm long ties the pieces together from {:.1} mm to {:.1} mm, {}",
            length,
            zs[sp],
            zs[last - 1],
            if short { "straight across the gap." } else { "along the skin." }
        ));
    }

    tick!("split");
    let f: Vec<Geom> = s.iter().map(|g| g.fill()).collect();
    let room: Vec<Geom> = f.iter().map(|g| g.buf(-gap)).collect();
    let mut u: Vec<Geom> = s
        .iter()
        .map(|g| {
            let hs: Vec<Poly> = g.parts_ref(0.0).iter().flat_map(|p| p.hole_polys()).filter(|h| h.area() > 0.02).collect();
            union_polys(&hs)
        })
        .collect();
    let u0 = u.clone();
    // blind holes: taper both ends at 45 degrees, so tubes and pockets never start in mid-air
    for (order, step) in [((0..n - 1).rev().collect::<Vec<_>>(), 1i64), ((1..n).collect::<Vec<_>>(), -1i64)] {
        for i in order {
            let j = (i as i64 + step) as usize;
            if u[j].is_empty() {
                continue;
            }
            let d = dz[i.max(j)];
            let seat = u[j].mitre(-d);
            if seat.is_empty() || u[i].covers(&seat) {
                continue;
            }
            let seat = seat.intersection(&room[i]).difference(&u[i].buf(1e-4));
            let seat = seat.parts(0.01);
            if !seat.is_empty() {
                let mut all = vec![u[i].clone()];
                all.extend(seat.iter().map(|p| p.to_geom().buf(2e-4)));
                u[i] = union_all(all.iter());
            }
        }
    }
    tick!("taper");
    let comps: Vec<Vec<Poly>> = u.iter().map(|g| g.parts(0.01)).collect();

    // follow each hole down the wing
    let mut side: Vec<Vec<Geom>> = vec![Vec::new(); n];
    let mut tracks: Vec<Track> = Vec::new();
    let mut live: Vec<usize> = Vec::new();
    for i in (0..n).rev() {
        let mut free: BTreeSet<usize> = (0..comps[i].len()).collect();
        let mut nxt: Vec<usize> = Vec::new();
        let mut order = live.clone();
        order.sort_by_key(|&t| std::cmp::Reverse(tracks[t].at.len()));
        for t in order {
            let prev = &comps[i + 1][tracks[t].at[&(i + 1)]];
            let mut best: Option<(f64, usize)> = None;
            for &k in &free {
                let a = prev.inter_area(&comps[i][k]);
                if best.map_or(true, |b| (a, k) > b) {
                    best = Some((a, k));
                }
            }
            if let Some((a, k)) = best {
                if a > 0.0 {
                    tracks[t].at.insert(i, k);
                    free.remove(&k);
                    nxt.push(t);
                }
            }
        }
        for k in free {
            let mut at = BTreeMap::new();
            at.insert(i, k);
            tracks.push(Track { at, x: HashMap::new(), xw: HashMap::new() });
            nxt.push(tracks.len() - 1);
        }
        live = nxt;
    }
    let sweep_part = cfg.seam_zigzag.max(0.0).min(MAX_ZIGZAG);
    for t in tracks.iter_mut() {
        let mut x: Option<f64> = None;
        let ids: Vec<usize> = t.at.keys().rev().cloned().collect();
        for &i in &ids {
            let bb = comps[i][t.at[&i]].bb;
            let (x0, x1) = (bb[0], bb[2]);
            let (c, m) = ((x0 + x1) / 2.0, 1.0f64.min((x1 - x0) / 3.0));
            let mut xv = match x {
                None => c,
                Some(xp) => xp + clip(c - xp, -0.9 * dz[i], 0.9 * dz[i]),
            };
            xv = xv.max(x0 + m).min(x1 - m);
            x = Some(xv);
            t.x.insert(i, xv);
        }
        let mut widths: Vec<f64> = t.at.iter().map(|(&i, &k)| comps[i][k].bb[2] - comps[i][k].bb[0]).collect();
        widths.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let m = widths.len();
        let width = if m % 2 == 1 { widths[m / 2] } else { (widths[m / 2 - 1] + widths[m / 2]) / 2.0 };
        let sweep = sweep_part * width;
        if sweep >= 0.6 && t.at.len() > 15 {
            let half = sweep / 0.9;
            let (mut at_, mut aw): (Option<f64>, Option<f64>) = (None, None);
            for &i in &ids {
                let bb = comps[i][t.at[&i]].bb;
                let (x0, x1) = (bb[0], bb[2]);
                let (m, c) = (1.0f64.min((x1 - x0) / 5.0), t.x[&i]);
                let w = |q: f64| c + sweep * (((zs[i] / half + q).rem_euclid(2.0) - 1.0).abs() - 0.5);
                let (want, ww) = (w(0.0), w(0.5));
                let a = match at_ {
                    None => want,
                    Some(p) => p + clip(want - p, -dz[i], dz[i]),
                };
                let b = match aw {
                    None => ww,
                    Some(p) => p + clip(ww - p, -dz[i], dz[i]),
                };
                let a = a.max(x0 + m).min(x1 - m);
                let b = b.max(x0 + m).min(x1 - m);
                t.x.insert(i, a);
                t.xw.insert(i, b);
                at_ = Some(a);
                aw = Some(b);
            }
        }
    }
    tick!("tracks");
    let mut keep: Vec<Track> = Vec::new();
    for t in tracks {
        let ids: Vec<usize> = t.at.keys().cloned().collect();
        let (i1, i0) = (ids[ids.len() - 1], ids[0]);
        let mut edge = false;
        for (i, j) in [(i1, i1 as i64 + 1), (i0, i0 as i64 - 1)] {
            if j >= 0 && (j as usize) < n && ids.len() <= 12 && !edge {
                let p = &comps[i][t.at[&i]];
                edge = p.to_geom().difference(&f[j as usize]).area() > 0.2 * p.area();
            }
        }
        if edge {
            for &i in &ids {
                let [x0, y0, x1, y1] = comps[i][t.at[&i]].bb;
                let fb = f[i].bounds();
                let (fx0, fx1) = (fb[0], fb[2]);
                let m = 0.05 * (y1 - y0);
                side[i].push(if x0 - fx0 < fx1 - x1 { boxg(fx0 - 1.0, y0 + m, x1 - 0.01, y1 - m) } else { boxg(x0 + 0.01, y0 + m, fx1 + 1.0, y1 - m) });
            }
        } else {
            keep.push(t);
        }
    }
    keep.sort_by_key(|t| std::cmp::Reverse(t.at.len()));
    let tracks = keep;

    // join every hole to the lower skin, and brace it toward the upper skin
    let mut low: Vec<Vec<Geom>> = vec![Vec::new(); n];
    let mut web: Vec<Vec<Geom>> = vec![Vec::new(); n];
    let mut joined: Vec<HashSet<usize>> = vec![HashSet::new(); n];
    let mut slits: BTreeMap<(Kind, i64), Vec<SlitRow>> = BTreeMap::new();

    let add_low = |i: usize, x: f64, top: f64, name: i64, own: Option<usize>, low: &mut Vec<Vec<Geom>>, joined: &mut Vec<HashSet<usize>>, slits: &mut BTreeMap<(Kind, i64), Vec<SlitRow>>| {
        let c = f[i].column(x);
        if c.is_empty() {
            return;
        }
        let mut y0 = c[0].0 - 1.0;
        for &k in &joined[i] {
            if Some(k) != own {
                for a in comps[i][k].column(x) {
                    if a.0 < top {
                        y0 = y0.max(a.1 - 0.02);
                    }
                }
            }
        }
        if top - y0 > 0.02 {
            let r = boxg(x - hs, y0, x + hs, top);
            slits.entry((Kind::Join, name)).or_default().push((i, x, y0, top));
            for (k, p) in comps[i].iter().enumerate() {
                if !joined[i].contains(&k) && p.intersects(&r) {
                    joined[i].insert(k);
                }
            }
            low[i].push(r);
        }
    };

    for (name, t) in tracks.iter().enumerate() {
        let name = name as i64;
        let ids: Vec<usize> = t.at.keys().cloned().collect();
        let i0 = ids[0];
        for &i in &ids {
            let k = t.at[&i];
            let x = t.x[&i];
            let col = comps[i][k].column(x);
            if col.is_empty() {
                continue;
            }
            if !joined[i].contains(&k) {
                add_low(i, x, col[0].0 + 0.03, name, Some(k), &mut low, &mut joined, &mut slits);
            }
            let x = *t.xw.get(&i).unwrap_or(&x);
            let col = comps[i][k].column(x);
            if col.is_empty() {
                continue;
            }
            let ctop = col[col.len() - 1].1;
            let ins = [room[i].column(x - hs), room[i].column(x + hs)];
            let mut up = if ins.iter().all(|q| !q.is_empty()) { ins.iter().map(|q| q[q.len() - 1].1).fold(f64::INFINITY, f64::min) } else { -1e9 };
            if i0 > 0 {
                up = up.min(zs[i] - zs[i0] + ctop);
            }
            for (j, p) in comps[i].iter().enumerate() {
                if j != k {
                    for a in p.column(x) {
                        if a.0 > ctop {
                            up = up.min(a.0 - gap);
                        }
                    }
                }
            }
            if up > ctop + 0.3 && comps[i][k].bb[2] - comps[i][k].bb[0] > 3.0 {
                web[i].push(boxg(x - hs, ctop - 0.03, x + hs, up));
                slits.entry((Kind::Web, name)).or_default().push((i, x, ctop - 0.03, up));
            }
        }
        if i0 > 0 {
            let x = t.x[&i0];
            let (col, sk) = (comps[i0][t.at[&i0]].column(x), f[i0].column(x));
            if !col.is_empty() && !sk.is_empty() {
                let reach = col[0].0 - sk[0].0;
                for i in (0..i0).rev() {
                    let grow = reach - (zs[i0] - zs[i]);
                    let c = f[i].column(x);
                    if grow < 0.3 || c.is_empty() {
                        break;
                    }
                    add_low(i, x, c[0].0 + grow, name, None, &mut low, &mut joined, &mut slits);
                }
            }
        }
    }

    tick!("seams");
    // Where each layer will start: follow the loose patch of the last solid layer upward, to keep every rib clear of it
    let base: Vec<Geom> = (0..n)
        .map(|i| {
            let mut all = vec![u[i].clone()];
            all.extend(side[i].iter().cloned());
            all.extend(low[i].iter().cloned());
            all.extend(web[i].iter().cloned());
            s[i].difference(&union_all(all.iter()))
        })
        .collect();
    let last_solid: i64 = cfg.bottom_layers.trunc() as i64 - 1;
    let mut patch: Option<Geom> = None;
    let mut seeds: Vec<Pt> = Vec::new();
    let mut starts: Vec<Vec<Pt>> = vec![Vec::new(); n];
    let mut patch_at = 0.0;
    if 0 < last_solid && last_solid < n as i64 - 1 {
        let i = last_solid as usize;
        let [x0, _, x1, _] = f[i].bounds();
        let tb = f[(n - 1).min(split.filter(|&v| v > 0).unwrap_or(n)) - 1].bounds();
        let (t0, t1) = (tb[0], tb[2]);
        let clear: Vec<f64> = [(x0, 1.0), (x1, -1.0)]
            .iter()
            .map(|&(e, sg)| arange(0.5, (x1 - x0) / 4.0, 0.5).into_iter().find(|&d| sum_len(&f[i].column(e + sg * d)) > MIN_THICK).unwrap_or(0.0))
            .collect();
        let lean_in = (t0 - x0) - (x1 - t1);
        let step = if if lean_in.abs() > 0.02 * zs[n - 1] { lean_in > 0.0 } else { clear[0] >= clear[1] } { 1.0 } else { -1.0 };
        let tip = if step > 0.0 { x0 } else { x1 };
        let wide = arange(3.0, (x1 - x0) / 4.0, 0.5).into_iter().find(|&d| sum_len(&f[i].column(tip + step * d)) > 2.5);
        if let Some(w) = wide {
            let w = w + 1.5;
            let p = f[i].intersection(&boxg(tip.min(tip + step * w) - 1.0, -FAR, tip.max(tip + step * w) + if step < 0.0 { 1.0 } else { 0.0 }, FAR));
            patch_at = tip + step * w;
            for q in p.parts(0.0) {
                let l = ring_length(&q.ext);
                for d in arange(0.0, l, 1.0) {
                    let pt = ring_interpolate(&q.ext, d);
                    if (pt[0] - patch_at).abs() > 0.5 {
                        seeds.push(pt);
                    }
                }
            }
            for (i, points) in nozzle_start_points(&base, &seeds, (last_solid + 1) as usize, lw) {
                starts[i] = points;
            }
            patch = Some(p);
        }
    }

    tick!("starts");
    // ribs
    let near: Vec<Geom> = (0..n)
        .map(|i| {
            let hollow = f[i].mitre(1.0).mitre(-1.0).fill().difference(&f[i]).buf(-0.04).buf(0.04);
            let mut all = vec![u[i].clone(), hollow];
            all.extend(side[i].iter().cloned());
            union_all(all.iter()).buffer(gap, Join::Round(4))
        })
        .collect();
    let near_up: Vec<Geom> = (0..n)
        .map(|i| {
            let mut all = vec![near[i].clone()];
            all.extend(low[i].iter().chain(web[i].iter()).map(|r| r.buffer(gap, Join::Round(2))));
            union_all(all.iter())
        })
        .collect();
    let apart: Vec<Geom> = (0..n)
        .map(|i| {
            let boxes: Vec<Geom> = low[i]
                .iter()
                .chain(web[i].iter())
                .map(|r| {
                    let b = r.bounds();
                    boxg(b[0] - 3.0 * lw, b[1] - gap, b[2] + 3.0 * lw, b[3] + gap)
                })
                .collect();
            union_all(boxes.iter())
        })
        .collect();
    tick!("near");
    let mut ribs: Vec<Vec<RibSeg>> = vec![Vec::new(); n];
    let xs: Vec<[f64; 4]> = f.iter().map(|g| g.bounds()).collect();
    let x_min = xs.iter().map(|b| b[0]).fold(f64::INFINITY, f64::min);
    let x_max = xs.iter().map(|b| b[2]).fold(f64::NEG_INFINITY, f64::max);
    let mut ids: i64 = 0;
    let ctx = RibCtx {
        n,
        zs,
        dz: &dz,
        xs: &xs,
        f: &f,
        near: &near,
        near_up: &near_up,
        apart: &apart,
        starts: &starts,
        gap,
        lw,
        stub,
        one_sided,
        shape,
        contact,
        rib_rate,
        back_rate,
    };

    let span = zs[n - 1];
    for si in 0..sets.len() {
        let (lean, p) = sets[si];
        let mut other = if sets.len() == 2 { Some(sets[1 - si]) } else { None };
        if let Some(o) = other {
            if (o.0 - lean).abs() < 0.05 {
                other = None;
            }
        }
        let holes = cfg.lightening_holes;
        let reach = [0.0, lean * span];
        let (rmax, rmin) = (reach[0].max(reach[1]), reach[0].min(reach[1]));
        let k0 = ((x_min - rmax) / p).floor() as i64;
        let k1 = ((x_max - rmin) / p).ceil() as i64;
        for k in k0..=k1 {
            let c = k as f64 * p;
            let line = move |z: f64| c + lean * z;
            let opened = move |z: f64| -> Option<(f64, f64)> {
                let o = other?;
                if !holes {
                    return None;
                }
                let d = (line(z) - o.0 * z + o.1 / 2.0).rem_euclid(o.1) - o.1 / 2.0;
                let rel = (lean - o.0).abs();
                Some((d.abs() / rel, o.1 / 2.0 / rel))
            };
            ctx.rib(&mut ribs, &mut ids, &line, &opened, rib_from, rib_to, None);
        }
    }

    tick!("ribs");
    // stringers
    let none = |_: f64| -> Option<(f64, f64)> { None };
    let mut stringer_ids: BTreeSet<i64> = BTreeSet::new();
    let mut zw = 0.0;
    let mut half_w = 1.0;
    let mut zig_note = String::new();
    if stringers > 0 {
        zw = if stringer_zig { stringer_zw } else { 0.0 };
        let own = if along_ribs { sets.iter().map(|(t, _)| t.abs()).fold(0.0, f64::max) } else { 0.0 };
        let zig_slope = 0.9f64.min(rib_rate - own);
        if zw != 0.0 && zig_slope < 0.1 {
            return refuse(format!(
                "stringer_zigzag has no room to lean: ribs at {:.0} degrees already use the rib_overhang_limit of {} degrees. Raise rib_overhang_limit, use smaller rib angles, or turn off stringer_zigzag.",
                own.atan().to_degrees(),
                fmt_g(overhang)
            ));
        }
        half_w = if zw != 0.0 { zw / zig_slope } else { 1.0 };
        if zw != 0.0 {
            zig_note = format!(", weaving {} mm side to side", fmt_g(zw));
            if zig_slope < 0.9 {
                zig_note += &format!(
                    " and leaning at most {:.0} degrees more than the stringer, to keep within rib_overhang_limit",
                    zig_slope.atan().to_degrees()
                );
            }
        }
    }
    let wave = move |z: f64| if zw != 0.0 { zw * (((z / half_w).rem_euclid(2.0) - 1.0).abs() - 0.5) } else { 0.0 };

    if stringers > 0 && along_ribs {
        let apart_: Vec<f64> = sets.iter().map(|(_, p)| p / (stringers as f64 + 1.0)).collect();
        let every = apart_.iter().cloned().fold(f64::INFINITY, f64::min);
        if every < MIN_STRINGER_GAP {
            return refuse(format!(
                "With {stringers} stringers per bay, they would be {every:.1} mm apart along the chord. Use fewer stringers_per_bay, or a larger rib spacing, to keep them at least {} mm apart.",
                fmt_g(MIN_STRINGER_GAP)
            ));
        }
        if stringer_zig && stringer_zw > every {
            return refuse(format!("stringer_zigzag_width ({} mm) must be no more than the gap between stringers, {every:.1} mm here.", fmt_g(stringer_zw)));
        }
        for (&(lean, p), &step) in sets.iter().zip(&apart_) {
            let reach = [0.0, lean * zs[n - 1]];
            let (rmax, rmin) = (reach[0].max(reach[1]), reach[0].min(reach[1]));
            let k0 = ((x_min - rmax) / p).floor() as i64 - 1;
            let k1 = ((x_max - rmin) / p).ceil() as i64;
            for k in k0..=k1 {
                for j in 0..stringers {
                    let c = k as f64 * p + (j as f64 + 1.0) * step;
                    let line = move |z: f64| c + lean * z + wave(z);
                    if ctx.rib(&mut ribs, &mut ids, &line, &none, rib_from, rib_to, Some(stringer_h)) {
                        stringer_ids.insert(ids);
                    }
                }
            }
        }
        if on_crossings != (Config::default().stringer_position == "intersection") {
            // a position other than the default was asked for
            note.push("stringer_position applies only to stringers along the span, so it was not used.".into());
        }
        let mut uniq: Vec<String> = Vec::new();
        for q in &apart_ {
            let t = format!("{q:.1}");
            if !uniq.contains(&t) {
                uniq.push(t);
            }
        }
        note.push(format!(
            "{} stringers parallel to the ribs, {} mm high on each skin, {} between neighbouring ribs of each set, {} mm apart along the chord{}. Where one meets a rib or another stringer, the skin has a short opening like the one at each rib crossing.",
            stringer_ids.len(),
            fmt_g(stringer_h),
            stringers,
            uniq.join(" and "),
            zig_note
        ));
    } else if stringers > 0 {
        let crossing = sets.len() == 2 && (sets[0].0 - sets[1].0).abs() > 0.05;
        let width = if crossing { sets.iter().map(|s| s.1).fold(f64::INFINITY, f64::min) } else { sets[0].1 };
        let gap_ = if crossing && !on_crossings { width / 2.0 } else { width };
        let every = gap_ / (stringers as f64 + 1.0);
        if every < MIN_STRINGER_GAP {
            return refuse(format!(
                "With {stringers} stringers per bay, they would be {every:.1} mm apart along the chord. Use fewer stringers_per_bay, or a larger rib spacing, to keep them at least {} mm apart.",
                fmt_g(MIN_STRINGER_GAP)
            ));
        }
        if stringer_zig && stringer_zw > every {
            return refuse(format!("stringer_zigzag_width ({} mm) must be no more than the gap between stringers, {every:.1} mm here.", fmt_g(stringer_zw)));
        }
        let (z_lo, z_hi) = (zs[rib_from], zs[rib_to - 1]);
        let mut offsets: Vec<f64> = (0..stringers).map(|j| (j as f64 + 1.0) * every - gap_ / 2.0).collect();
        if crossing && !on_crossings {
            offsets = [-1.0, 1.0].iter().flat_map(|sd| offsets.iter().map(move |u| sd * gap_ / 2.0 + u)).collect();
        }
        let r6 = |v: f64| (v * 1e6).round() / 1e6;
        let mut runs: Vec<(f64, usize, usize)> = Vec::new();
        if crossing {
            let ((t1, p1), (t2, p2)) = (sets[0], sets[1]);
            let slope = t1.abs().min(t2.abs()).max(0.1);
            let inside = |x: f64, t: f64, p: f64, a: f64| -> (f64, f64) {
                if t.abs() < 1e-9 {
                    return if a * p <= x && x <= (a + 1.0) * p { (-1e9, 1e9) } else { (1.0, 0.0) };
                }
                let (lo, hi) = ((x - (a + 1.0) * p) / t, (x - a * p) / t);
                if lo < hi {
                    (lo, hi)
                } else {
                    (hi, lo)
                }
            };
            let reach1 = [0.0, t1 * zs[n - 1]];
            let a0 = ((x_min - reach1[0].max(reach1[1])) / p1).floor() as i64 - 1;
            let a1 = ((x_max - reach1[0].min(reach1[1])) / p1).ceil() as i64 + 2;
            for a in a0..a1 {
                let af = a as f64;
                let bs: Vec<f64> = [z_lo - width, z_hi + width].iter().map(|&z| ((af + 0.5) * p1 + (t1 - t2) * z) / p2 - 0.5).collect();
                let b0 = bs[0].min(bs[1]).floor() as i64;
                let b1 = bs[0].max(bs[1]).ceil() as i64;
                for bi in b0..=b1 {
                    let bf = bi as f64;
                    let zc = ((bf + 0.5) * p2 - (af + 0.5) * p1) / (t1 - t2);
                    let xc = (af + 0.5) * p1 + t1 * zc;
                    if !(x_min - width < xc && xc < x_max + width) {
                        continue;
                    }
                    for &uo in &offsets {
                        let x = r6(xc + uo);
                        let ((l1, h1), (l2, h2)) = (inside(x, t1, p1, af), inside(x, t2, p2, bf));
                        let z0 = l1.max(l2).max(z_lo) - zw / slope;
                        let z1 = h1.min(h2).min(z_hi) + zw / slope;
                        let mut best: Option<(usize, usize)> = None;
                        let mut cur: Option<(usize, usize)> = None;
                        for i in ss_left(zs, z0)..ss_right(zs, z1) {
                            if !(rib_from <= i && i < rib_to) {
                                continue;
                            }
                            let w = x + wave(zs[i]);
                            let qa = (w - t1 * zs[i]) / p1 - af;
                            let qb = (w - t2 * zs[i]) / p2 - bf;
                            if (0.0..=1.0).contains(&qa) && (0.0..=1.0).contains(&qb) {
                                cur = match cur {
                                    Some((c0, c1)) if c1 == i => Some((c0, i + 1)),
                                    _ => Some((i, i + 1)),
                                };
                                let c = cur.unwrap();
                                if best.map_or(true, |b| c.1 - c.0 > b.1 - b.0) {
                                    best = Some(c);
                                }
                            }
                        }
                        if let Some((b0, b1)) = best {
                            if zs[b1 - 1] - zs[b0] > 1.0 {
                                runs.push((x, b0, b1));
                            }
                        }
                    }
                }
            }
        } else {
            let k0 = (x_min / width).floor() as i64 - 1;
            let k1 = (x_max / width).ceil() as i64 + 1;
            for k in k0..k1 {
                for &uo in &offsets {
                    runs.push((r6(k as f64 * width + width / 2.0 + uo), rib_from, rib_to));
                }
            }
        }
        runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let dz_max = dz.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let mut joined_: Vec<(f64, usize, usize)> = Vec::new();
        for (x, i0, i1) in runs {
            if let Some(l) = joined_.last_mut() {
                if l.0 == x && zs[i0] - zs[l.2 - 1] <= zw + 1.5 * dz_max {
                    l.2 = l.2.max(i1);
                    continue;
                }
            }
            joined_.push((x, i0, i1));
        }
        for (x, i0, i1) in joined_ {
            let line = move |z: f64| x + wave(z);
            if i1 - i0 > 1 && ctx.rib(&mut ribs, &mut ids, &line, &none, i0, i1, Some(stringer_h)) {
                stringer_ids.insert(ids);
            }
        }
        let place = if crossing && on_crossings {
            "in line with the rib crossings, "
        } else if crossing {
            "between the rib crossings, "
        } else {
            ""
        };
        let how = if stringers == 1 {
            (if crossing && on_crossings { "centred on each diamond between ribs" } else { "centred in each bay" }).to_string()
        } else {
            format!("{} {}, {:.1} mm apart", stringers, if crossing && on_crossings { "across each diamond between ribs" } else { "in each bay" }, every)
        };
        note.push(format!(
            "{} stringer lengths, {} mm high on each skin, {}{}{}. Where one meets a rib, the skin has a short opening like the one at each rib crossing.",
            stringer_ids.len(),
            fmt_g(stringer_h),
            place,
            how,
            zig_note
        ));
    }

    if let Some(sp) = split {
        // carry the walls and floor where the wing splits
        let i_from = ss_left(zs, zs[sp] - 11.0);
        for &(g0, g1) in &gaps {
            let mut xs_ = vec![g0 - lw / 2.0, g1 + lw / 2.0];
            xs_.extend(arange(g0 + 6.0, g1 - 4.0, 6.0));
            for x in xs_ {
                let line = move |_: f64| x;
                ctx.rib(&mut ribs, &mut ids, &line, &none, i_from, sp, None);
            }
        }
    }

    tick!("stringers");
    // close the top: many slits side by side, so the line itself fills the last layers under each upward face
    let count = cfg.top_layers.trunc() as i64;
    let pitch = 2.0 * lw - 0.04 + slit;
    let cc = CombCtx { room: &room, f: &f, pitch, hs, gap };
    let mut caps: BTreeMap<usize, Found> = BTreeMap::new();
    let mut before: Vec<(Geom, i64)> = Vec::new();
    for i in 0..(if count > 0 { n } else { 0 }) {
        let over: Vec<Option<&Geom>> = (i + 1..i + 1 + count as usize).map(|j| if j < n { Some(&f[j]) } else { None }).collect();
        let mut faces: Vec<Geom> = Vec::new();
        if !over.iter().all(|o| o.map_or(false, |o| o.covers_columns(&f[i], 0.5, 0.05) || o.covers(&f[i]))) {
            let diffs: Vec<Geom> = over.iter().map(|o| match o { Some(o) => f[i].difference(o), None => f[i].clone() }).collect();
            let up_ = union_all(diffs.iter()).mitre(-1.0).mitre(1.01);
            faces = up_.intersection(&f[i]).parts(40.0).into_iter().map(|p| p.to_geom()).collect();
        }
        if let Some(sp) = split {
            if i >= sp {
                for p in untied[i].parts(1.0) {
                    let pg = p.to_geom();
                    let pa = p.area();
                    let ends_ = (i + 1..i + 1 + count as usize).any(|j| j >= n || pg.intersection(&untied[j]).area() < pa / 2.0);
                    if ends_ && !faces.iter().any(|fc| pg.intersection(fc).area() > pa / 2.0) {
                        faces.push(pg);
                    }
                }
            }
        }
        if faces.is_empty() {
            before.clear();
            continue;
        }
        tick!(format!("caps layer {i} faces {}", faces.len()));
        let whole_ = f[i].buf(-gap).mitre(gap + 0.01);
        let mut now: Vec<(Geom, i64)> = Vec::new();
        let mut combs: Found = Vec::new();
        let mut keep_: Vec<RibSeg> = ribs[i].clone();
        for face in faces {
            let run = before.iter().filter(|(g, _)| g.intersection(&face).area() > 5.0).map(|(_, r)| r + 1).max().unwrap_or(0);
            now.push((face.clone(), run));
            let face = face.union(&face.mitre(1.0).intersection(&whole_)).intersection(&f[i]);
            keep_.retain(|r| !face.intersects(&rib_box(r, hs)));
            tick!("  retain");
            let mut bl: Vec<Geom> = vec![near_up[i].clone()];
            bl.extend(keep_.iter().map(|r| rib_box(r, hs).buf(gap)));
            bl.extend(combs.iter().map(|(_, q)| q.buf(gap)));
            bl.extend(starts[i].iter().map(|&p| circle(p, gap)));
            let block = union_all(bl.iter());
            tick!("  block");
            let (turned, half) = if run % 2 == 1 { (45.0, 0.5) } else { (-45.0, 0.0) };
            let new = if run == 0 {
                cc.comb(&mut ids, i, &face, &block, 0.0, half)
            } else {
                let mut new = cc.comb_all(&mut ids, i, &face, &block, turned, half, 8.0);
                if cc.bare(&face, &block, &new).area() > 5.0 {
                    let alt1 = cc.comb_all(&mut ids, i, &face, &block, -turned, half, 8.0);
                    let alt2 = cc.comb(&mut ids, i, &face, &block, 0.0, half);
                    let mut best = (cc.bare(&face, &block, &new).area(), 0);
                    for (k, c) in [&alt1, &alt2].iter().enumerate() {
                        let a = cc.bare(&face, &block, c).area();
                        if a < best.0 {
                            best = (a, k + 1);
                        }
                    }
                    new = match best.1 {
                        1 => alt1,
                        2 => alt2,
                        _ => new,
                    };
                }
                new
            };
            combs.extend(new);
            tick!("  comb");
        }
        before = now;
        if !combs.is_empty() {
            caps.insert(i, combs);
            ribs[i] = keep_;
        }
    }
    if !caps.is_empty() {
        let (a, b) = (*caps.keys().next().unwrap(), *caps.keys().last().unwrap());
        note.push(format!(
            "Closed the top in {} layers, from {:.1} mm to {:.1} mm. The first of them bridges from skin to skin, so check it in the preview.",
            caps.len(),
            zs[a],
            zs[b]
        ));
    }
    tick!("caps");
    // fill the last solid layer with the line itself, all but a patch at one edge, so every layer above starts there
    let mut island: Option<(i64, Geom)> = None;
    if 0 < last_solid && last_solid < n as i64 - 1 && !caps.contains_key(&(last_solid as usize)) {
        let i = last_solid as usize;
        if let Some(patch) = &patch {
            let face = union_polys(&f[i].difference(patch).parts(2.0));
            let keep_: Vec<RibSeg> = ribs[i].iter().filter(|r| !face.intersects(&rib_box(r, hs))).cloned().collect();
            let pb = patch.bounds();
            let cut = boxg(patch_at - hs, pb[1] - 1.0, patch_at + hs, pb[3] + 1.0);
            let mut bl = vec![near_up[i].clone(), cut.buf(gap)];
            bl.extend(keep_.iter().map(|r| rib_box(r, hs).buf(gap)));
            let block = union_all(bl.iter());
            let solid = &base[i];
            let patch_b = patch.buf(0.6);
            let left = |c: &Found| -> f64 {
                let qs: Vec<Geom> = c.iter().map(|(_, q)| q.clone()).collect();
                let g = solid.difference(&union_all(qs.iter())).mitre(-lw).difference(&patch_b);
                g.buf(-0.03).buf(0.03).parts(0.02).iter().map(|q| q.area()).sum()
            };
            let mut best: Option<(f64, Found)> = None;
            for a in [45.0, -45.0, 30.0, -30.0, 0.0] {
                for h in [0.0, 0.5] {
                    for m in [8.0, 1.0] {
                        let c = cc.comb_all(&mut ids, i, &face, &block, a, h, m);
                        let l = left(&c);
                        if best.as_ref().map_or(true, |b| l < b.0) {
                            best = Some((l, c));
                        }
                    }
                }
            }
            let combs = best.map(|b| b.1).unwrap_or_default();
            if !combs.is_empty() {
                ids += 1;
                island = Some((ids, cut.clone()));
                let mut c = combs;
                c.push((ids, cut));
                caps.insert(i, c);
                ribs[i] = keep_;
            }
        }
    }
    let comb_ids: HashSet<i64> = caps.values().flat_map(|c| c.iter().map(|(k, _)| *k)).collect();

    tick!("island");
    // cut, then check that the nozzle can really follow each layer in one line
    let mut out: Vec<Geom> = Vec::with_capacity(n);
    let mut dropped: Vec<i64> = Vec::new();
    let mut bad: Vec<usize> = Vec::new();
    let mut specks: Vec<usize> = Vec::new();
    let one_line = |g: &Geom| {
        let e = g.mitre(-lw / 2.0 - 0.005).parts(1e-3);
        e.len() == 1 && e[0].holes.is_empty()
    };
    let island_id = island.as_ref().map(|(k, _)| *k);
    let mut limit: HashMap<i64, f64> = HashMap::new();
    let mut caps_out: BTreeMap<usize, Vec<Geom>> = BTreeMap::new();
    for i in 0..n {
        let mut todo: Vec<(i64, Geom)> = Vec::new();
        for r in &ribs[i] {
            let mut d = r.d;
            if let Some(l) = limit.get_mut(&r.k) {
                *l += dz[i];
                if *l >= d {
                    limit.remove(&r.k);
                } else {
                    d = *l;
                }
            }
            todo.push((r.k, if r.k > 0 { boxg(r.x - hs, r.y - 1.0, r.x + hs, r.y + d) } else { boxg(r.x - hs, r.y - d, r.x + hs, r.y + 1.0) }));
        }
        if let Some(c) = caps.get(&i) {
            todo.extend(c.iter().filter(|(k, _)| Some(*k) != island_id || i != last_solid as usize).cloned());
        }
        let mut whole = base[i].clone();
        let mut e = whole.mitre(-lw / 2.0 - 0.005).parts(0.0);
        e.sort_by(|a, b| b.area().partial_cmp(&a.area()).unwrap());
        if e.len() > 1 && e[1..].iter().map(|p| p.area()).sum::<f64>() < 1.5 {
            specks.push(i);
            // trimming can leave a smaller remnant beside a narrow neck: trim again until one part is left
            for _ in 0..4 {
                whole = whole.intersection(&e[0].to_geom().mitre(lw / 2.0 + 0.01));
                e = whole.mitre(-lw / 2.0 - 0.005).parts(0.0);
                e.sort_by(|a, b| b.area().partial_cmp(&a.area()).unwrap());
                if e.len() <= 1 {
                    break;
                }
            }
        }
        let mut g = if todo.is_empty() {
            whole.clone()
        } else {
            let qs: Vec<Geom> = todo.iter().map(|(_, q)| q.clone()).collect();
            whole.difference(&union_all(qs.iter()))
        };
        let mut used: Vec<(i64, Geom)> = todo.clone();
        if !one_line(&g) {
            g = whole.clone();
            used.clear();
            for (k, q) in &todo {
                let h = g.difference(q);
                if one_line(&h) {
                    g = h;
                    used.push((*k, q.clone()));
                } else {
                    dropped.push(*k);
                    limit.insert(*k, 0.0);
                }
            }
            if !one_line(&g) {
                bad.push(i);
            }
        }
        if let Some(c) = caps.get(&i) {
            let own: HashSet<i64> = c.iter().map(|(k, _)| *k).collect();
            caps_out.insert(i, used.iter().filter(|(k, _)| own.contains(k)).map(|(_, q)| q.clone()).collect());
            used.retain(|(k, _)| !own.contains(k));
        }
        for (k, q) in &used {
            let b = q.bounds();
            let kind = if stringer_ids.contains(&k.abs()) { Kind::Stringer } else { Kind::Rib };
            slits.entry((kind, *k)).or_default().push((i, (b[0] + b[2]) / 2.0, b[1], b[3]));
        }
        if let Some((_, cut)) = &island {
            if i == last_solid as usize {
                caps_out.entry(i).or_default().push(cut.clone());
                out.push(union_polys(&g.difference(cut).parts(0.5)));
                continue;
            }
        }
        let ps = g.parts(0.0);
        out.push(match ps.into_iter().max_by(|a, b| a.area().partial_cmp(&b.area()).unwrap()) {
            Some(p) => p.to_geom(),
            None => g,
        });
    }
    if !bad.is_empty() {
        let lo = bad.iter().map(|&i| zs[i]).fold(f64::INFINITY, f64::min);
        let hi = bad.iter().map(|&i| zs[i]).fold(f64::NEG_INFINITY, f64::max);
        return Err(PlanError::NoLine(
            format!(
                "{} layers cannot be drawn as one line, from {lo:.1} mm to {hi:.1} mm. A wall there is probably thinner than two printed lines.",
                bad.len()
            ),
            ang,
        ));
    }
    if island.is_some() {
        let caught: Vec<usize> = nozzle_start_points(&out, &seeds, (last_solid + 1) as usize, lw)
            .into_iter()
            .filter(|(i, points)| points.iter().any(|p| starts[*i].iter().map(|q| dist(*p, *q)).fold(9.0, f64::min) > 0.5))
            .map(|(i, _)| i)
            .collect();
        if !caught.is_empty() {
            note.push(format!(
                "The start of the layer moves onto a rib or a closing layer in {} layers, first at {:.1} mm. Look for a one-layer gap around the wing there.",
                caught.len(),
                zs[*caught.iter().min().unwrap()]
            ));
        } else {
            note.push(format!("Every layer starts at the wing's edge, clear of the ribs, if the slicer prints {} bottom layers.", last_solid + 1));
        }
    }
    if !specks.is_empty() {
        let mut hs_: Vec<f64> = specks.iter().map(|&i| zs[i].round()).collect();
        hs_.sort_by(|a, b| a.partial_cmp(b).unwrap());
        hs_.dedup();
        let txt: Vec<String> = hs_.iter().take(8).map(|h| format!("{h:.0}")).collect();
        note.push(format!("Specks too small to print were trimmed in {} layers, near {} mm.", specks.len(), txt.join(", ")));
    }
    let dropped: HashSet<i64> = dropped.into_iter().filter(|k| !comb_ids.contains(k)).collect();
    if !dropped.is_empty() {
        note.push(format!("{} ribs have a small gap where they would have broken the line.", dropped.len()));
    }
    tick!("cut and check");
    let mut air: Vec<(f64, f64)> = Vec::new();
    let mut prev: Option<Geom> = None;
    for (i, g) in out.iter().enumerate() {
        let inner = g.mitre(-lw / 2.0);
        if let Some(p) = &prev {
            if !caps.contains_key(&i) {
                let m = inner.longest_boundary_outside(&p.boundary_band(lw));
                if m > 3.0 {
                    air.push((round1(m), round1(zs[i])));
                }
            }
        }
        prev = Some(inner);
    }
    if !air.is_empty() {
        air.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let txt: Vec<String> = air.iter().take(8).map(|(m, z)| format!("{} at {}", py_float(*m), py_float(*z))).collect();
        note.push(format!("Walls that start over air (length mm, height mm): {}", txt.join(", ")));
    }
    tick!("air");
    rec.turn = ang;
    rec.dz = dz.clone();
    rec.slits = slits;
    rec.layers = out.clone();
    rec.split = split;
    rec.fills = thin.iter().map(|t| t.rotate(-ang)).collect();
    rec.combs = caps_out;
    rec.seats = (0..n).map(|i| u[i].difference(&u0[i])).collect();
    rec.sides = (0..n)
        .map(|i| {
            let mut v = side[i].clone();
            if !slot[i].is_empty() {
                v.push(slot[i].rotate(-ang));
            }
            v
        })
        .collect();
    rec.loose = if island.is_some() { Some(last_solid as usize) } else { None };
    rec.ties = (0..n).map(|i| if tied[i] { s[i].difference(&untied[i]) } else { Geom::empty() }).collect();
    rec.section = s;
    note.push(cfg.settings_note());
    let followed = tracks.iter().filter(|t| t.at.len() > 15).count();
    note.insert(0, format!("{n} layers, {followed} holes or pockets followed, one line per layer."));
    Ok((out.iter().map(|g| g.rotate(ang)).collect(), note))
}

// ------------------------------------------------------------------ quick sketch for the live preview
/// Walks what sketch() draws, in the chord frame (chord along x, the sections turned by -angle): calls `f(inside,
/// layer, a, b)` for each segment, `inside` false for the outer skin. Returns the angle and the turned sections.
fn sketch_walk(s: &[Geom], zs: &[f64], cfg: &Config, every: usize, f: &mut dyn FnMut(bool, usize, [f64; 3], [f64; 3])) -> Result<(f64, Vec<Geom>), PlanError> {
    let n = s.iter().rposition(|g| !g.is_empty()).map_or(0, |i| i + 1);
    if n < 2 {
        return refuse("No material found. Is this one solid wing panel?");
    }
    let (s, zs) = (&s[..n], &zs[..n]);
    let mut sets: Vec<(f64, f64)> = Vec::new();
    for (a, p) in [(cfg.rib_angle_1, cfg.rib_spacing_1), (cfg.rib_angle_2, cfg.rib_spacing_2)] {
        if p >= 5.0 && a.abs() <= MAX_ANGLE {
            sets.push((a.to_radians().tan(), p));
        }
    }
    let ang = chord_angle(s, &seam_side(cfg)?)?;
    let r: Vec<Geom> = s.iter().map(|g| g.rotate(-ang)).collect();
    let b = r[n / 2].fill().bounds();
    if cfg.stagger_crossings && sets.len() == 2 && (sets[0].1 - sets[1].1).abs() < 0.02 * sets[0].1 && (sets[0].0 - sets[1].0).abs() > 0.05 {
        let wide = 1.0 + MAX_STAGGER.min(1.0 / ((b[2] - b[0]) / sets[1].1).round().max(1.0));
        sets[1].1 *= wide;
    }
    let holes = cfg.lightening_holes && sets.len() == 2;
    let back_rate = if cfg.rib_return_coefficient >= 1.0 { 1e6 } else { (cfg.rib_return_coefficient.clamp(0.0, 1.0) * 90.0).to_radians().tan() };
    let top = zs[n - 1];
    // stringers, placed as plan() places them. Each is (x at z = 0, lean, diamond) where the diamond, for span
    // stringers between crossing ribs, is the pair of rib gaps (a, b) it must stay inside
    let nstr = if cfg.stringers_per_bay == cfg.stringers_per_bay.trunc() { cfg.stringers_per_bay.clamp(0.0, MAX_STRINGERS) as usize } else { 0 };
    let along_ribs = cfg.stringer_direction.trim().eq_ignore_ascii_case("ribs");
    let on_crossings = cfg.stringer_position.trim().eq_ignore_ascii_case("intersection");
    let mut strs: Vec<(f64, f64, Option<(f64, f64)>)> = Vec::new();
    let (xlo, xhi) = r.iter().filter(|g| !g.is_empty()).map(|g| g.bounds()).fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b[0]), a.1.max(b[2])));
    let crossing = sets.len() == 2 && (sets[0].0 - sets[1].0).abs() > 0.05;
    if nstr > 0 && !sets.is_empty() {
        if along_ribs {
            for &(lean, p) in &sets {
                let step = p / (nstr as f64 + 1.0);
                let reach = [0.0, lean * top];
                let k0 = ((xlo - reach[0].max(reach[1])) / p).floor() as i64 - 1;
                let k1 = ((xhi - reach[0].min(reach[1])) / p).ceil() as i64;
                for k in k0..=k1 {
                    for j in 0..nstr {
                        strs.push((k as f64 * p + (j as f64 + 1.0) * step, lean, None));
                    }
                }
            }
        } else {
            let width = if crossing { sets.iter().map(|s| s.1).fold(f64::INFINITY, f64::min) } else { sets[0].1 };
            let gap_ = if crossing && !on_crossings { width / 2.0 } else { width };
            let every = gap_ / (nstr as f64 + 1.0);
            let mut offsets: Vec<f64> = (0..nstr).map(|j| (j as f64 + 1.0) * every - gap_ / 2.0).collect();
            if crossing && !on_crossings {
                offsets = [-1.0, 1.0].iter().flat_map(|sd| offsets.iter().map(move |u| sd * gap_ / 2.0 + u)).collect();
            }
            if crossing {
                let ((t1, p1), (t2, p2)) = (sets[0], sets[1]);
                let reach1 = [0.0, t1 * top];
                let a0 = ((xlo - reach1[0].max(reach1[1])) / p1).floor() as i64 - 1;
                let a1 = ((xhi - reach1[0].min(reach1[1])) / p1).ceil() as i64 + 2;
                for a in a0..a1 {
                    let af = a as f64;
                    let bs: Vec<f64> = [-width, top + width].iter().map(|&z| ((af + 0.5) * p1 + (t1 - t2) * z) / p2 - 0.5).collect();
                    for bi in bs[0].min(bs[1]).floor() as i64..=bs[0].max(bs[1]).ceil() as i64 {
                        let bf = bi as f64;
                        let zc = ((bf + 0.5) * p2 - (af + 0.5) * p1) / (t1 - t2);
                        let xc = (af + 0.5) * p1 + t1 * zc;
                        if xlo - width < xc && xc < xhi + width {
                            for &u in &offsets {
                                strs.push((xc + u, 0.0, Some((af, bf))));
                            }
                        }
                    }
                }
            } else {
                for k in (xlo / width).floor() as i64 - 1..(xhi / width).ceil() as i64 + 1 {
                    for &u in &offsets {
                        strs.push((k as f64 * width + width / 2.0 + u, 0.0, None));
                    }
                }
            }
        }
    }
    let rib_rate = if cfg.rib_overhang_limit >= 90.0 { 1e6 } else { cfg.rib_overhang_limit.to_radians().tan() };
    let own = if along_ribs { sets.iter().map(|(t, _)| t.abs()).fold(0.0, f64::max) } else { 0.0 };
    let zig_slope = 0.9f64.min(rib_rate - own);
    let zw = if cfg.stringer_zigzag && zig_slope >= 0.1 { cfg.stringer_zigzag_width } else { 0.0 };
    let half_w = if zw != 0.0 { zw / zig_slope } else { 1.0 };
    let wave = |z: f64| if zw != 0.0 { zw * (((z / half_w).rem_euclid(2.0) - 1.0).abs() - 0.5) } else { 0.0 };
    let (from, to) = (cfg.rib_start_z, if cfg.rib_end_z > 0.0 { cfg.rib_end_z } else { f64::INFINITY });
    for i in (0..n).step_by(every.max(1)) {
        let (z, g) = (zs[i], &r[i]);

        // the outer skin as the outline; spar holes and pockets go with the ribs, as inside structure
        for p in &g.0 {
            for k in 0..p.ext.len() {
                let (a, c) = (p.ext[k], p.ext[(k + 1) % p.ext.len()]);
                f(false, i, [a[0], a[1], z], [c[0], c[1], z]);
            }
            for ring in &p.holes {
                for k in 0..ring.len() {
                    let (a, c) = (ring[k], ring[(k + 1) % ring.len()]);
                    f(true, i, [a[0], a[1], z], [c[0], c[1], z]);
                }
            }
        }
        if z < from || z > to || z > top - 0.6 {
            continue;
        }
        let bb = g.bounds();
        for si in 0..sets.len() {
            let (lean, p) = sets[si];
            let other = if sets.len() == 2 && (sets[1 - si].0 - lean).abs() >= 0.05 { Some(sets[1 - si]) } else { None };
            let k0 = ((bb[0] - lean * z) / p).floor() as i64;
            let k1 = ((bb[2] - lean * z) / p).ceil() as i64;
            for k in k0..=k1 {
                let x = k as f64 * p + lean * z;
                // how far up or down the nearest crossing is, in mm of height
                let away = match other {
                    Some(o) if holes => {
                        let d = (x - o.0 * z + o.1 / 2.0).rem_euclid(o.1) - o.1 / 2.0;
                        d.abs() / (lean - o.0).abs()
                    }
                    _ => 0.0,
                };
                let eat = ((away - cfg.contact_length / 2.0).max(0.0) * back_rate).min(1e6);
                for (y0, y1) in g.column(x) {
                    let keep = (y1 - y0) / 2.0 - eat;
                    if keep >= (y1 - y0) / 2.0 - 1e-9 || eat == 0.0 {
                        f(true, i, [x, y0, z], [x, y1, z]);
                    } else {
                        let k = keep.max(cfg.rib_strip.min((y1 - y0) / 2.0));
                        f(true, i, [x, y0, z], [x, y0 + k, z]);
                        f(true, i, [x, y1 - k, z], [x, y1, z]);
                    }
                }
            }
        }
        for &(c, lean, diamond) in &strs {
            let x = c + lean * z + wave(z);
            if let Some((a, b)) = diamond {
                let ((t1, p1), (t2, p2)) = (sets[0], sets[1]);
                let (qa, qb) = ((x - t1 * z) / p1 - a, (x - t2 * z) / p2 - b);
                if !((0.0..=1.0).contains(&qa) && (0.0..=1.0).contains(&qb)) {
                    continue;
                }
            }
            for (y0, y1) in g.column(x) {
                // left out where the two skins' stringers would meet
                if 2.0 * cfg.stringer_height < y1 - y0 - 0.2 {
                    f(true, i, [x, y0, z], [x, y0 + cfg.stringer_height, z]);
                    f(true, i, [x, y1 - cfg.stringer_height, z], [x, y1, z]);
                }
            }
        }
    }
    Ok((ang, r))
}

/// A fast outline of what plan() would make, for a preview while the real plan runs: every `every`-th layer's
/// section outline and the ribs as chords across it, placed as plan() places them (same sets, stagger and chord
/// frame), and stringers likewise. Lightening holes are drawn as straight returns from each crossing; curved holes,
/// one-sided ribs, seams and the closed top are left out. Returns line segments in the sections' frame, [x0, y0, z0,
/// x1, y1, z1] each: the outer skin, then the ribs with the spar holes and pockets.
pub fn sketch(s: &[Geom], zs: &[f64], cfg: &Config, every: usize) -> Result<(Vec<[f64; 6]>, Vec<[f64; 6]>), PlanError> {
    let (mut outline, mut inside): (Vec<[f64; 6]>, Vec<[f64; 6]>) = (Vec::new(), Vec::new());
    let mut raw: Vec<(bool, [f64; 3], [f64; 3])> = Vec::new();
    let (ang, _) = sketch_walk(s, zs, cfg, every, &mut |ins, _, a, b| raw.push((ins, a, b)))?;
    let (sn, cs) = ang.to_radians().sin_cos();
    let back = |p: [f64; 3]| [cs * p[0] - sn * p[1], sn * p[0] + cs * p[1], p[2]];
    for (ins, a, b) in raw {
        let (a, b) = (back(a), back(b));
        (if ins { &mut inside } else { &mut outline }).push([a[0], a[1], a[2], b[0], b[1], b[2]]);
    }
    Ok((outline, inside))
}

/// The skins' relief for the preview, like terrain: for each cell of a grid over the chord (`cell` mm) and the span
/// (the nearest whole number of layers to `cell`), how far the structure reaches in from each skin, in mm. 0 is bare
/// skin; a stringer stands its height, a rib the depth it keeps beside a hole, a crossing the whole thickness, and a
/// spar tube the depth to the far side of its hole. NaN outside the wing. Built from sketch_walk, so it is as quick.
pub struct Relief {
    pub cols: usize,
    pub rows: usize,
    pub x0: f64,
    pub dx: f64,
    pub z0: f64,
    pub dz: f64,
    /// `b` (the +y skin in the chord frame) is the top: the side the camber bulges toward
    pub b_is_top: bool,
    pub thickest: f64,
    pub a: Vec<f32>,
    pub b: Vec<f32>,
}

pub fn relief(s: &[Geom], zs: &[f64], cfg: &Config, cell: f64) -> Result<Relief, PlanError> {
    if zs.len() < 2 {
        return refuse("The wing is only one layer high.");
    }
    let lh = zs[1] - zs[0];
    let every = ((cell / lh).round() as usize).max(1);
    // upright segments (ribs and stringers) of each drawn layer: x, low y, high y
    let mut feats: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new(); zs.len()];
    let (_, r) = sketch_walk(s, zs, cfg, every, &mut |ins, i, a, b| {
        if ins && (a[0] - b[0]).abs() < 1e-9 {
            feats[i].push((a[0], a[1].min(b[1]), a[1].max(b[1])));
        }
    })?;
    for f in feats.iter_mut() {
        f.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap());
    }
    let n = r.len();
    let (xlo, xhi) = r.iter().filter(|g| !g.is_empty()).map(|g| g.bounds()).fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| (a.0.min(b[0]), a.1.max(b[2])));
    let cols = (((xhi - xlo) / cell).ceil() as usize).max(1);
    let layers: Vec<usize> = (0..n).step_by(every).collect();
    let rows = layers.len();
    let (mut a, mut b) = (vec![f32::NAN; cols * rows], vec![f32::NAN; cols * rows]);
    let half = cfg.rib_strip.min(0.5).max(0.45); // half the width a rib shows
    let mut thickest: f64 = 0.0;
    for (k, &i) in layers.iter().enumerate() {
        let g = &r[i];
        if g.is_empty() {
            continue;
        }
        let f = &feats[i];
        for c in 0..cols {
            let x = xlo + (c as f64 + 0.5) * cell;
            let col = g.column(x);
            if col.is_empty() {
                continue;
            }
            let (ymin, ymax) = (col[0].0, col[col.len() - 1].1);
            let t = ymax - ymin;
            thickest = thickest.max(t);
            let (mut da, mut db) = (0.0f64, 0.0f64);
            if col.len() > 1 {
                // a spar hole or pocket: its tube reaches from each skin to the hole's far side
                da = col[1].0 - ymin;
                db = ymax - col[col.len() - 2].1;
            }
            let from = f.partition_point(|p| p.0 < x - half);
            for p in &f[from..] {
                if p.0 > x + half {
                    break;
                }
                if p.1 <= ymin + 0.05 {
                    da = da.max(p.2 - p.1);
                }
                if p.2 >= ymax - 0.05 {
                    db = db.max(p.2 - p.1);
                }
            }
            a[k * cols + c] = da.min(t) as f32;
            b[k * cols + c] = db.min(t) as f32;
        }
    }
    Ok(Relief { cols, rows, x0: xlo, dx: cell, z0: zs[0], dz: lh * every as f64, b_is_top: camber(&r) >= 0.0, thickest, a, b })
}
