//! The converter: vase_convert.py's pipeline, with the 3D boolean cut left to manifold in the browser.

use crate::geom::*;
use crate::mesh::*;
use crate::plan::{plan, Config, PlanError, Record};
use crate::slice::{slice_mesh, Mesh};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Options that the converter adds around the planner's own settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub cfg: Config,
    pub up: String,
    pub layer_height: f64,
    pub line_width: f64,
    pub density: f64,
    pub original_coords: bool,
    pub format: String,
    pub name: String,
}

impl Default for Options {
    fn default() -> Self {
        let cfg = Config { slit_width: 0.11, ..Config::default() };
        Options {
            cfg,
            up: "auto".into(),
            layer_height: 0.2,
            line_width: 0.45,
            density: 1.24,
            original_coords: false,
            format: "3mf".into(),
            name: "wing_vase".into(),
        }
    }
}

impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.05..=0.6).contains(&self.layer_height) || !(0.2..=2.0).contains(&self.line_width) {
            return Err("Layer height must be 0.05 to 0.6 and line width 0.2 to 2.".into());
        }
        if !(0.02..=0.3).contains(&self.cfg.slit_width) {
            return Err("Slit must be 0.02 to 0.3.".into());
        }
        if self.up != "auto" && dir(&self.up).is_none() {
            return Err("Up must be auto, x, -x, y, -y, z or -z.".into());
        }
        Ok(())
    }
    pub fn closing(&self) -> f64 {
        if self.cfg.slit_width >= 0.1 {
            0.049
        } else {
            0.004
        }
    }
}

// ------------------------------------------------------------------ inspect
pub fn inspect(m: &Mesh) -> Result<Value, String> {
    let (up, why) = find_up(m)?;
    let (s, _) = stand(m, &up);
    let h = s.extents()[2];
    let zs: Vec<f64> = (0..80).map(|i| 0.1 + (h - 0.2) * i as f64 / 79.0).collect();
    let sec = slice_mesh(&s, &zs)?;
    let many: Vec<f64> = zs.iter().zip(&sec).filter(|(_, g)| g.parts_ref(1.0).len() > 1).map(|(z, _)| (z * 10.0).round() / 10.0).collect();
    let mid = &sec[40];
    let (_, long, short) = min_rect(&mid.fill());
    let mut holes: Vec<f64> = mid.parts_ref(0.0).iter().flat_map(|p| p.hole_polys()).map(|h| h.area()).filter(|a| *a > 0.5).map(|a| (a * 10.0).round() / 10.0).collect();
    holes.sort_by(|a, b| b.partial_cmp(a).unwrap());
    holes.truncate(10);
    let e = m.extents();
    let fa = mid.fill().area();
    Ok(json!({
        "ok": true,
        "size_mm": [r1(e[0]), r1(e[1]), r1(e[2])],
        "solid_volume_cm3": r1(m.volume() / 1000.0),
        "suggested_up": up, "why": why, "print_height_mm": r1(h),
        "mid_span": {"chord_mm": r1(long), "thickness_mm": r1(short), "hole_areas_mm2": holes},
        "splits_into_pieces_mm": if many.is_empty() { Value::Null } else { json!([many[0], many[many.len() - 1]]) },
        "looks_like_wing": long >= 2.0 * short,
        "solid_fraction_mid_span": if fa > 0.0 { (mid.area() / fa * 100.0).round() / 100.0 } else { 0.0 },
    }))
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// The part stood on end, sliced for planning.
pub struct Stood {
    pub up: String,
    pub why: String,
    pub mesh: Mesh,
    pub matrix: M4,
    pub lh: f64,
    pub zs: Vec<f64>,
    pub sections: Vec<Geom>,
}

pub fn stand_and_slice(m: &Mesh, up: &str, why: &str, lh: f64) -> Result<Stood, String> {
    let (mut s, mat) = stand(m, up);
    // centre it on the origin: parts exported far from it would put the planner's long boxes out of reach
    let (lo, hi) = s.bounds();
    let mut shift = eye();
    shift[0][3] = -(lo[0] + hi[0]) / 2.0;
    shift[1][3] = -(lo[1] + hi[1]) / 2.0;
    s.transform(&shift);
    let mat = mul(&shift, &mat);
    let h = s.extents()[2];
    let n = (h / lh).round() as usize;
    let zs: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) * lh).filter(|&z| z < h).collect();
    let sections = slice_mesh(&s, &zs)?;
    Ok(Stood { up: up.into(), why: why.into(), mesh: s, matrix: mat, lh, zs, sections })
}

/// Advice for a refusal, as vase_convert.py gives it.
pub fn advice(text: &str) -> String {
    let t = text.to_lowercase();
    let a = if t.contains("seam_side") && t.contains("symmetric") {
        "Use seam side nearest: this section has no camber, so it has no top or bottom."
    } else if t.contains("seam_side nearest") {
        "Try seam side nearest, which lets the seams move to the other skin. Otherwise try a rib spacing of 40 or 50, or a smaller line width."
    } else if t.contains("bridge_islands") {
        "Turn on tying the pieces together."
    } else if t.contains("rib_start_z") {
        "Use rib start and end heights within the print, with the end above the start. 0 means the bed and the top."
    } else if t.contains("rib_angle") {
        "Use rib angles from -89 to 89."
    } else if t.contains("no room to lean") {
        "Raise the rib overhang limit, use smaller rib angles, or turn off the stringer zigzag."
    } else if t.contains("stringer") {
        "Use 0 to 10 stringers per bay with ribs turned on, fewer of them or a larger rib spacing if they are too close, a stringer height from 0.5 to 20, and a stringer zigzag width from 0.6 mm up to the gap between stringers."
    } else if t.contains("rib_spacing") {
        "Use rib spacings of 5 or more."
    } else if t.contains("contact_length") {
        "Use a contact length from 0 to 50."
    } else if t.contains("rib_return_coefficient") {
        "Use a rib return coefficient from 0 to 1, where 0.5 is 45 degrees."
    } else if t.contains("rib_overhang_limit") {
        "Use a rib overhang limit above 0 and up to 90, where 90 means no limit."
    } else if t.contains("other end") {
        "Convert again with Up pointing the opposite way."
    } else if t.contains("cannot be drawn as one line") {
        "Try a rib spacing of 40 or 50, or a smaller line width. If the same heights fail, a wall there needs to be thicker in the CAD model."
    } else if t.contains("does not look like a wing") {
        "Set Up to the span direction, or the part is not a wing or tail panel."
    } else if t.contains("splits") || t.contains("overlap") {
        "Split the panel at that height in CAD and convert the pieces separately."
    } else {
        "Correct the setting named in the reason."
    };
    a.into()
}

pub fn refusal(e: &PlanError) -> Value {
    let m = e.message();
    let reason = m.split(" Set bridge_islands").next().unwrap_or(m);
    json!({"ok": false, "reason": reason, "try": advice(m)})
}

pub fn plan_stood(st: &Stood, opts: &Options) -> Result<(Record, Vec<String>, Vec<Geom>), PlanError> {
    let mut rec = Record::default();
    let (layers, notes) = plan(&st.sections, &st.zs, opts.line_width, &opts.cfg, Some(&mut rec))?;
    Ok((rec, notes, layers))
}

// ------------------------------------------------------------------ building the solid
/// Drop rows that a straight line between their neighbours already describes.
fn thin(c: &[[f64; 4]], tol: f64) -> Vec<[f64; 4]> {
    let mut keep = vec![false; c.len()];
    keep[0] = true;
    keep[c.len() - 1] = true;
    let mut todo = vec![(0usize, c.len() - 1)];
    while let Some((i, j)) = todo.pop() {
        if j < i + 2 {
            continue;
        }
        let (mut worst, mut at) = (-1.0, 0);
        for k in i + 1..j {
            let f = (c[k][0] - c[i][0]) / (c[j][0] - c[i][0]);
            let e = (1..4).map(|q| (c[k][q] - c[i][q] - f * (c[j][q] - c[i][q])).abs()).fold(0.0, f64::max);
            if e > worst {
                worst = e;
                at = k;
            }
        }
        if worst > tol {
            keep[at] = true;
            todo.push((i, at));
            todo.push((at, j));
        }
    }
    c.iter().zip(keep).filter(|(_, k)| *k).map(|(r, _)| *r).collect()
}

/// Thin solid through rows of (z, x, y from, y to).
fn ribbon(rows: &[[f64; 4]], slit: f64) -> Mesh {
    let mut v = Vec::with_capacity(rows.len() * 4);
    let mut t = Vec::new();
    for r in rows {
        let (z, x, a, b) = (r[0], r[1], r[2], r[3]);
        v.push([x - slit / 2.0, a, z]);
        v.push([x + slit / 2.0, a, z]);
        v.push([x + slit / 2.0, b, z]);
        v.push([x - slit / 2.0, b, z]);
    }
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..4 {
            let k = (j + 1) % 4;
            let (p, q, r, s) = (4 * i + j, 4 * i + k, 4 * i + 4 + k, 4 * i + 4 + j);
            t.push([p, q, r]);
            t.push([p, r, s]);
        }
    }
    let e = v.len() as u32 - 4;
    t.extend([[0, 2, 1], [0, 3, 2], [e, e + 1, e + 2], [e, e + 2, e + 3]]);
    Mesh { v, t }
}

#[derive(Serialize)]
pub struct Slab {
    pub z0: f64,
    pub z1: f64,
    /// Polygons, each a list of rings: the outline counter-clockwise, then its holes.
    pub polys: Vec<Vec<Vec<[f64; 2]>>>,
}

#[derive(Serialize)]
pub struct Ribbon {
    pub v: Vec<f64>,
    pub t: Vec<u32>,
}

/// What manifold must do: union the ties with the base, then subtract the cuts.
#[derive(Serialize)]
pub struct CutList {
    pub add: Vec<Slab>,
    pub slabs: Vec<Slab>,
    pub ribbons: Vec<Ribbon>,
}

fn slab_of(g: &Geom, z0: f64, z1: f64) -> Slab {
    let polys = g
        .0
        .iter()
        .filter_map(|p| {
            let ext = clean_ring(&p.ext, 1e-6);
            if ext.len() < 3 {
                return None; // its outline was nothing but a spike
            }
            let mut rings = vec![ext];
            rings.extend(p.holes.iter().map(|h| clean_ring(h, 1e-6)).filter(|h| h.len() >= 3));
            Some(rings)
        })
        .collect();
    Slab { z0, z1, polys }
}

/// The base mesh turned into the planner's frame, the rotation used, and the cuts to subtract from it.
pub fn cut_list(st: &Stood, rec: &Record, slit: f64) -> (Mesh, M4, CutList) {
    let zs = &st.zs[..rec.dz.len()];
    let (s, c) = (-rec.turn).to_radians().sin_cos();
    let mut rot = eye();
    rot[0][0] = c;
    rot[0][1] = -s;
    rot[1][0] = s;
    rot[1][1] = c;
    let mut base = Mesh { v: st.mesh.v.clone(), t: st.mesh.t.clone() };
    base.transform(&rot);
    let dz = &rec.dz;
    let top = zs[zs.len() - 1] + dz[dz.len() - 1] / 2.0;
    let mut ribbons = Vec::new();
    for rows in rec.slits.values() {
        let mut rows = rows.clone();
        rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut i = 0;
        while i < rows.len() {
            let mut j = i;
            while j + 1 < rows.len() && rows[j + 1].0 == rows[j].0 + 1 {
                j += 1;
            }
            let a: Vec<[f64; 4]> = rows[i..=j].iter().map(|&(k, x, y0, y1)| [zs[k], x, y0, y1]).collect();
            let (mut first, mut last) = (a[0], a[a.len() - 1]);
            first[0] -= dz[rows[i].0] / 2.0 + if rows[i].0 == 0 { 1.0 } else { 0.0 };
            last[0] += dz[rows[j].0] / 2.0 + if rows[j].0 == zs.len() - 1 { 1.0 } else { 0.0 };
            if a.len() > 1 {
                first[1] += (a[1][1] - a[0][1]) / (a[1][0] - a[0][0]) * (first[0] - a[0][0]);
                let m = a.len();
                last[1] += (a[m - 1][1] - a[m - 2][1]) / (a[m - 1][0] - a[m - 2][0]) * (last[0] - a[m - 1][0]);
            }
            let mut all = vec![first];
            all.extend(if a.len() > 2 { thin(&a, 0.004) } else { a.clone() });
            all.push(last);
            let m = ribbon(&all, slit);
            ribbons.push(Ribbon { v: m.v.iter().flat_map(|p| p.iter().cloned()).collect(), t: m.t.iter().flat_map(|f| f.iter().cloned()).collect() });
            i = j + 1;
        }
    }
    let e = 0.002;
    let mut slabs = Vec::new();
    for i in 0..zs.len() {
        let mut all = vec![rec.seats[i].clone()];
        all.extend(rec.sides[i].iter().cloned());
        let g = union_all(all.iter());
        let ps = g.parts(0.005);
        if !ps.is_empty() {
            slabs.push(slab_of(&Geom::from_polys(ps), zs[i] - dz[i] / 2.0 - e, zs[i] + dz[i] / 2.0 + e));
        }
    }
    for (&i, combs) in &rec.combs {
        let z1 = zs[i] + dz[i] / 2.0 + if i == zs.len() - 1 { 1.0 } else { e };
        for p in combs {
            slabs.push(slab_of(p, zs[i] - dz[i] / 2.0 - e, z1));
        }
    }
    let mut add = Vec::new();
    for (i, t) in rec.ties.iter().enumerate() {
        for p in t.parts(0.005) {
            add.push(slab_of(&p.to_geom().buf(0.01), zs[i] - dz[i] / 2.0 - e, (zs[i] + dz[i] / 2.0 + e).min(top)));
        }
    }
    for (i, t) in rec.fills.iter().enumerate() {
        for p in t.parts(0.0) {
            add.push(slab_of(&p.to_geom().mitre(0.01), zs[i] - dz[i] / 2.0 - e, zs[i] + dz[i] / 2.0 + e));
        }
    }
    (base, rot, CutList { add, slabs, ribbons })
}

// ------------------------------------------------------------------ checking the finished file
fn path_of(g: &Geom, lw: f64) -> Geom {
    union_polys(&g.parts(0.0)).mitre(-lw / 2.0 - 0.005)
}

/// Slice the finished mesh again and confirm every layer is one line, after the slicer has closed small gaps.
pub fn check(m: &Mesh, lh: f64, lw: f64, closing: f64, loose: Option<usize>) -> Result<(Vec<Geom>, Vec<f64>, Vec<f64>), String> {
    let n = (m.extents()[2] / lh).round() as usize;
    let (lo, _) = m.bounds();
    let zs: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) * lh).collect();
    let shifted: Vec<f64> = zs.iter().map(|z| z + lo[2]).collect();
    let mut s = slice_mesh(m, &shifted)?;
    let mut bad = Vec::new();
    for (i, g) in s.iter_mut().enumerate() {
        // closing only ever adds material, as the slicer's does: keep all of the original under it
        let closed = g.mitre(closing).mitre(-closing).union(g);
        let path = path_of(&closed, lw);
        let ps = path.parts(1e-3);
        let mut e: Vec<f64> = ps.iter().map(|p| p.area()).collect();
        e.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let holes = ps.iter().any(|p| p.holes.iter().any(|r| ring_area_signed(r).abs() > 0.02));
        let rest: f64 = e.iter().skip(1).sum();
        if e.is_empty() || holes || (rest > 1.5 && !(Some(i) == loose && e.iter().filter(|a| **a > 0.5).count() == 2)) {
            bad.push((zs[i] * 100.0).round() / 100.0);
        }
        *g = closed;
    }
    Ok((s, zs, bad))
}

pub fn weight(s: &[Geom], zs: &[f64], lw: f64, density: f64) -> f64 {
    if zs.len() < 2 {
        return 0.0;
    }
    let lh = zs[1] - zs[0];
    let bead = lh * (lw - lh * (1.0 - std::f64::consts::PI / 4.0));
    let walls: f64 = s.iter().map(|g| union_polys(&g.parts(0.0)).mitre(-lw / 2.0).length()).sum::<f64>() * bead;
    walls * density / 1000.0
}

// ------------------------------------------------------------------ pictures for the page
/// Side view: for each layer and each 0.6 mm along the chord, how much of the thickness is slit open.
/// Returns (columns, rows, x from, x to, values); NaN where there is no wing.
pub fn side_view(layers: &[Geom], sections: &[Geom]) -> (usize, usize, f64, f64, Vec<f32>) {
    let rows = layers.len().min(sections.len());
    let step = (rows / 600).max(1);
    let pick: Vec<usize> = (0..rows).step_by(step).collect();
    let mut b = [f64::INFINITY, f64::NEG_INFINITY];
    let fills: Vec<Geom> = pick.iter().map(|&i| sections[i].fill()).collect();
    for f in &fills {
        if !f.is_empty() {
            let bb = f.bounds();
            b[0] = b[0].min(bb[0]);
            b[1] = b[1].max(bb[2]);
        }
    }
    if !b[0].is_finite() {
        return (0, 0, 0.0, 0.0, vec![]);
    }
    let w = 0.6;
    let cols = ((b[1] - b[0]) / w).ceil().max(1.0) as usize;
    let mut img = vec![f32::NAN; cols * pick.len()];
    for (r, &i) in pick.iter().enumerate() {
        let f = &fills[r];
        if f.is_empty() {
            continue;
        }
        let o = f.difference(&layers[i]);
        let mut area = vec![0.0f64; cols];
        strip_areas(&o, b[0], w, &mut area);
        for c in 0..cols {
            let x = b[0] + (c as f64 + 0.5) * w;
            let t: f64 = f.column(x).iter().map(|(a, b)| b - a).sum();
            if t > 0.0 {
                img[r * cols + c] = (area[c] / w / t) as f32;
            }
        }
    }
    (cols, pick.len(), b[0], b[1], img)
}

/// Area of a shape in each vertical strip [x0 + k w, x0 + (k+1) w]: the integral of y dx along its rings.
fn strip_areas(g: &Geom, x0: f64, w: f64, out: &mut [f64]) {
    let n = out.len();
    for p in &g.0 {
        for r in p.rings() {
            let m = r.len();
            for k in 0..m {
                let (a, b) = (r[k], r[(k + 1) % m]);
                if a[0] == b[0] {
                    continue;
                }
                let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
                let sign = if b[0] > a[0] { -1.0 } else { 1.0 };
                let y = |x: f64| a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]);
                let c0 = (((lo - x0) / w).floor().max(0.0)) as usize;
                let c1 = ((((hi - x0) / w).ceil()) as usize).min(n);
                for c in c0..c1 {
                    let (s0, s1) = ((x0 + c as f64 * w).max(lo), (x0 + (c + 1) as f64 * w).min(hi));
                    if s1 > s0 {
                        out[c] += sign * (y(s0) + y(s1)) / 2.0 * (s1 - s0);
                    }
                }
            }
        }
    }
}

/// Nozzle paths of every layer, for drawing: flat xyz positions, and for each loop its first point and layer.
pub fn nozzle_paths(layers: &[Geom], zs: &[f64], lw: f64, shift: [f64; 2]) -> (Vec<f32>, Vec<u32>) {
    let mut pos = Vec::new();
    let mut info = Vec::new();
    for (i, g) in layers.iter().enumerate().take(zs.len()) {
        for p in g.mitre(-lw / 2.0).0 {
            for r in p.rings() {
                let r = simplify_ring(r, 0.02);
                info.push((pos.len() / 3) as u32);
                info.push(i as u32);
                for q in &r {
                    pos.push((q[0] + shift[0]) as f32);
                    pos.push((q[1] + shift[1]) as f32);
                    pos.push(zs[i] as f32);
                }
            }
        }
    }
    (pos, info)
}

/// Run everything but the boolean cut natively, for tests: plan and cut list.
pub fn convert_plan(m: &Mesh, opts: &Options) -> Result<(Stood, Record, Vec<String>), Value> {
    opts.validate().map_err(|e| json!({"ok": false, "reason": e, "try": "Correct the input."}))?;
    let (up, why) = if opts.up == "auto" { find_up(m).map_err(|e| json!({"ok": false, "reason": e}))? } else { (opts.up.clone(), "chosen by the caller".into()) };
    let st = stand_and_slice(m, &up, &why, opts.layer_height).map_err(|e| json!({"ok": false, "reason": e}))?;
    let (rec, notes, _) = plan_stood(&st, opts).map_err(|e| refusal(&e))?;
    Ok((st, rec, notes))
}

/// After the cut: check the solid, estimate the weight, move it into place and write the file.
pub fn finish(st: &Stood, rec: &Record, notes: &[String], rot: &M4, mut solid: Mesh, opts: &Options) -> (Value, Option<Vec<u8>>, Vec<Geom>, Vec<f64>) {
    let closing = opts.closing();
    if solid.t.is_empty() || !solid.is_watertight() {
        return (json!({"ok": false, "reason": "The boolean cut did not give a closed solid.", "try": "Report this. The part was not converted."}), None, vec![], vec![]);
    }
    let (s, z2, bad) = match check(&solid, opts.layer_height, opts.line_width, closing, rec.loose) {
        Ok(r) => r,
        Err(e) => return (json!({"ok": false, "reason": e, "try": "Report this. The part was not converted."}), None, vec![], vec![]),
    };
    let slit = opts.cfg.slit_width;
    let mut res_notes: Vec<String> = notes.iter().skip(1).cloned().collect();
    let threemf = opts.format != "stl";
    let mut slicer = json!({"spiral_vase": true, "layer_height": opts.layer_height, "line_width": opts.line_width,
        "bottom_layers": if opts.cfg.bottom_layers != 0.0 { opts.cfg.bottom_layers } else { 3.0 }});
    if slit < 0.1 {
        slicer["slice_gap_closing_radius"] = json!(closing);
        res_notes.insert(
            0,
            if threemf {
                format!("The 3MF stores a slice gap closing radius of {closing} mm. Bambu Studio and OrcaSlicer use it only if the file is OPENED AS A PROJECT. If it is imported as geometry, set it by hand, or the ribs disappear.")
            } else {
                format!("SET THE SLICE GAP CLOSING RADIUS TO {closing} mm. At the usual 0.049 the slicer seals these slits, and the ribs disappear.")
            },
        );
    }
    let mut res = json!({
        "ok": bad.is_empty(), "up": st.up, "why_up": st.why, "layers": z2.len(),
        "print_height_mm": r1(st.mesh.extents()[2]),
        "estimated_weight_g": r1(weight(&s, &z2, opts.line_width, opts.density)),
        "triangles": solid.t.len(), "layers_not_one_line": bad.len(), "notes": res_notes, "slicer": slicer,
    });
    if !bad.is_empty() {
        res["reason"] = json!(format!(
            "The finished solid has {} layers that are not one line, from {} to {} mm. No file was written.",
            bad.len(),
            bad[0],
            bad[bad.len() - 1]
        ));
        res["try"] = json!("Try a rib spacing of 40 or 50.");
        res["bad_heights_mm"] = json!(bad.iter().take(40).cloned().collect::<Vec<_>>());
        return (res, None, s, z2);
    }
    if opts.original_coords {
        solid.transform(&inv_rigid(&mul(rot, &st.matrix)));
        res["pose"] = json!(format!("original CAD position. Turn {} upward before printing", st.up));
    } else {
        let (lo, hi) = solid.bounds();
        solid.translate([-(lo[0] + hi[0]) / 2.0, -(lo[1] + hi[1]) / 2.0, 0.0]);
        res["pose"] = json!("ready to print, standing on the bed");
    }
    let bytes = if threemf {
        let bed = if opts.original_coords { (0.0, 0.0) } else { (128.0, 128.0) };
        match save_3mf(&solid, &opts.name, if slit < 0.1 { Some(closing) } else { None }, bed, opts.cfg.bottom_layers as i64) {
            Ok(b) => b,
            Err(e) => return (json!({"ok": false, "reason": e}), None, s, z2),
        }
    } else {
        save_stl(&solid)
    };
    (res, Some(bytes), s, z2)
}
