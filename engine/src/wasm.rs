//! Bindings for the web worker. A Session holds one wing; planning keeps what it needs for the export.

use crate::convert::*;
use crate::geom::Geom;
use crate::mesh::{find_up, load, M4};
use crate::plan::Record;
use crate::slice::Mesh;
use js_sys::{Float32Array, Float64Array, Uint32Array, Uint8Array};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

struct Planned {
    opts: Options,
    rec: Record,
    notes: Vec<String>,
    layers: Vec<Geom>,
    rot: Option<M4>,
}

#[wasm_bindgen]
pub struct Session {
    mesh: Mesh,
    auto_up: Option<(String, String)>,
    stood: Option<Stood>,
    planned: Option<Planned>,
    output: Option<Vec<u8>>,
    result_sections: Vec<Geom>,
    result_zs: Vec<f64>,
}

fn err(v: Value) -> String {
    v.to_string()
}

#[wasm_bindgen]
impl Session {
    /// Read a wing from a file. Throws a JSON string {ok: false, reason} if it is not a closed solid.
    #[wasm_bindgen(constructor)]
    pub fn new(data: &[u8], name: &str) -> Result<Session, JsValue> {
        let mesh = load(data, name).map_err(|e| JsValue::from_str(&err(json!({"ok": false, "reason": e, "try": "Correct the input."}))))?;
        Ok(Session { mesh, auto_up: None, stood: None, planned: None, output: None, result_sections: vec![], result_zs: vec![] })
    }

    pub fn inspect(&self) -> String {
        match inspect(&self.mesh) {
            Ok(v) => v.to_string(),
            Err(e) => err(json!({"ok": false, "reason": e})),
        }
    }

    fn up_for(&mut self, up: &str) -> Result<(String, String), String> {
        if up != "auto" {
            return Ok((up.to_string(), "chosen by the caller".into()));
        }
        if self.auto_up.is_none() {
            self.auto_up = Some(find_up(&self.mesh)?);
        }
        Ok(self.auto_up.clone().unwrap())
    }

    /// Plan with these options (JSON). Returns JSON: notes, or a refusal with a reason and what to try.
    pub fn plan(&mut self, options: &str) -> String {
        self.planned = None;
        self.output = None;
        let opts: Options = match serde_json::from_str(options) {
            Ok(o) => o,
            Err(e) => return err(json!({"ok": false, "reason": format!("Bad options: {e}")})),
        };
        if let Err(e) = opts.validate() {
            return err(json!({"ok": false, "reason": e, "try": "Correct the input."}));
        }
        let (up, why) = match self.up_for(&opts.up) {
            Ok(u) => u,
            Err(e) => return err(json!({"ok": false, "reason": e})),
        };
        let fresh = self.stood.as_ref().map_or(true, |s| s.up != up || (s.lh - opts.layer_height).abs() > 1e-9);
        if fresh {
            match stand_and_slice(&self.mesh, &up, &why, opts.layer_height) {
                Ok(s) => self.stood = Some(s),
                Err(e) => return err(json!({"ok": false, "reason": e})),
            }
        }
        let st = self.stood.as_mut().unwrap();
        st.why = why;
        match plan_stood(st, &opts) {
            Err(e) => {
                let mut v = refusal(&e);
                v["up"] = json!(st.up);
                v["why_up"] = json!(st.why);
                err(v)
            }
            Ok((rec, notes, layers)) => {
                let res = json!({"ok": true, "up": st.up, "why_up": st.why, "layers": rec.dz.len(),
                    "print_height_mm": (st.mesh.extents()[2] * 10.0).round() / 10.0, "notes": notes[1..].to_vec(), "summary": notes[0]});
                self.planned = Some(Planned { opts, rec, notes, layers, rot: None });
                res.to_string()
            }
        }
    }

    /// A quick sketch of the ribs for the live preview, without planning: line segments (flat xyz pairs) of every
    /// `every`-th layer's outline and its ribs, centred like stood_mesh. The first value is how many values of
    /// outline follow; the ribs come after them. Empty if the options or the part do not allow one; plan() gives the
    /// reason.
    pub fn sketch(&mut self, options: &str, every: u32) -> Float32Array {
        let empty = || Float32Array::new_with_length(0);
        let Ok(opts) = serde_json::from_str::<Options>(options) else { return empty() };
        if opts.validate().is_err() {
            return empty();
        }
        let Ok((up, why)) = self.up_for(&opts.up) else { return empty() };
        let fresh = self.stood.as_ref().map_or(true, |s| s.up != up || (s.lh - opts.layer_height).abs() > 1e-9);
        if fresh {
            match stand_and_slice(&self.mesh, &up, &why, opts.layer_height) {
                Ok(s) => self.stood = Some(s),
                Err(_) => return empty(),
            }
        }
        let st = self.stood.as_ref().unwrap();
        let Ok((outline, ribs)) = crate::plan::sketch(&st.sections, &st.zs, &opts.cfg, every as usize) else { return empty() };
        let (lo, hi) = st.mesh.bounds();
        let (cx, cy) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        let mut out = Vec::with_capacity(1 + (outline.len() + ribs.len()) * 6);
        out.push((outline.len() * 6) as f32);
        for q in outline.iter().chain(ribs.iter()) {
            out.extend_from_slice(&[(q[0] - cx) as f32, (q[1] - cy) as f32, q[2] as f32, (q[3] - cx) as f32, (q[4] - cy) as f32, q[5] as f32]);
        }
        Float32Array::from(&out[..])
    }

    /// The skins' relief (see plan::relief) on a grid of `cell` mm: [cols, rows, x0, dx, z0, dz, 1 if the second skin is
    /// the top else 0, thickest (mm)], then the first skin's rows, then the second's. Empty if there is none.
    pub fn relief(&mut self, options: &str, cell: f64) -> Float32Array {
        let empty = || Float32Array::new_with_length(0);
        let Ok(opts) = serde_json::from_str::<Options>(options) else { return empty() };
        if opts.validate().is_err() {
            return empty();
        }
        let Ok((up, why)) = self.up_for(&opts.up) else { return empty() };
        let fresh = self.stood.as_ref().map_or(true, |s| s.up != up || (s.lh - opts.layer_height).abs() > 1e-9);
        if fresh {
            match stand_and_slice(&self.mesh, &up, &why, opts.layer_height) {
                Ok(s) => self.stood = Some(s),
                Err(_) => return empty(),
            }
        }
        let st = self.stood.as_ref().unwrap();
        let Ok(r) = crate::plan::relief(&st.sections, &st.zs, &opts.cfg, cell) else { return empty() };
        let mut out = vec![r.cols as f32, r.rows as f32, r.x0 as f32, r.dx as f32, r.z0 as f32, r.dz as f32, if r.b_is_top { 1.0 } else { 0.0 }, r.thickest as f32];
        out.extend_from_slice(&r.a);
        out.extend_from_slice(&r.b);
        Float32Array::from(&out[..])
    }

    /// The wing as it stands for printing, centred on the bed: flat xyz per triangle corner.
    pub fn stood_mesh(&self) -> Float32Array {
        let Some(st) = &self.stood else { return Float32Array::new_with_length(0) };
        let (lo, hi) = st.mesh.bounds();
        let (cx, cy) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
        let mut out = Vec::with_capacity(st.mesh.t.len() * 9);
        for f in &st.mesh.t {
            for &k in f {
                let p = st.mesh.v[k as usize];
                out.extend_from_slice(&[(p[0] - cx) as f32, (p[1] - cy) as f32, p[2] as f32]);
            }
        }
        Float32Array::from(&out[..])
    }

    /// Nozzle path of every planned layer, centred like stood_mesh: flat xyz.
    pub fn path_positions(&self) -> Float32Array {
        Float32Array::from(&self.paths().0[..])
    }

    /// For each loop of path_positions: index of its first point, then its layer.
    pub fn path_loops(&self) -> Uint32Array {
        Uint32Array::from(&self.paths().1[..])
    }

    fn paths(&self) -> (Vec<f32>, Vec<u32>) {
        let (Some(st), Some(p)) = (&self.stood, &self.planned) else { return (vec![], vec![]) };
        let (lo, hi) = st.mesh.bounds();
        nozzle_paths(&p.layers, &st.zs, p.opts.line_width, [-(lo[0] + hi[0]) / 2.0, -(lo[1] + hi[1]) / 2.0])
    }

    /// Side view of the plan: JSON {cols, rows, x0, x1, z0, z1} and then the values, see side_view_values.
    pub fn side_view_info(&self) -> String {
        let (Some(st), Some(p)) = (&self.stood, &self.planned) else { return "{}".into() };
        let n = p.rec.dz.len();
        let (c, r, x0, x1, _) = side_view(&p.rec.layers, &p.rec.section);
        json!({"cols": c, "rows": r, "x0": x0, "x1": x1, "z0": st.zs[0], "z1": st.zs[n - 1], "slit": p.opts.cfg.slit_width}).to_string()
    }

    pub fn side_view_values(&self) -> Float32Array {
        let Some(p) = &self.planned else { return Float32Array::new_with_length(0) };
        Float32Array::from(&side_view(&p.rec.layers, &p.rec.section).4[..])
    }

    /// The base mesh, turned into the planner's frame, as xyz doubles. Call before cut_list.
    pub fn base_positions(&mut self) -> Float64Array {
        let (Some(st), Some(p)) = (&self.stood, &mut self.planned) else { return Float64Array::new_with_length(0) };
        let (base, rot, _) = cut_list(st, &p.rec, p.opts.cfg.slit_width);
        p.rot = Some(rot);
        let flat: Vec<f64> = base.v.iter().flat_map(|q| q.iter().cloned()).collect();
        Float64Array::from(&flat[..])
    }

    pub fn base_triangles(&self) -> Uint32Array {
        let Some(st) = &self.stood else { return Uint32Array::new_with_length(0) };
        let flat: Vec<u32> = st.mesh.t.iter().flat_map(|f| f.iter().cloned()).collect();
        Uint32Array::from(&flat[..])
    }

    /// The cuts as JSON: {add: [slab], slabs: [slab], ribbons: [{v, t}]}, slab = {z0, z1, polys}.
    pub fn cut_list(&self) -> String {
        let (Some(st), Some(p)) = (&self.stood, &self.planned) else { return "{}".into() };
        let (_, _, cuts) = cut_list(st, &p.rec, p.opts.cfg.slit_width);
        serde_json::to_string(&cuts).unwrap_or_else(|_| "{}".into())
    }

    /// After manifold's cut: check the solid and write the file. Returns the result as JSON; the file is in output().
    pub fn finish(&mut self, positions: &[f64], triangles: &[u32], format: &str, name: &str, original_coords: bool, density: f64) -> String {
        let (Some(st), Some(p)) = (&self.stood, &mut self.planned) else {
            return err(json!({"ok": false, "reason": "Plan the wing first."}));
        };
        let Some(rot) = p.rot else { return err(json!({"ok": false, "reason": "Fetch the base mesh first."})) };
        let v: Vec<[f64; 3]> = positions.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        let t: Vec<[u32; 3]> = triangles.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        // manifold gives a closed mesh, but it can keep vertices a micron apart across a fold of zero thickness. Readers
        // weld those together, tearing the mesh, so weld them here, drop what folds back on itself, and keep the result
        // only if it is still closed
        let raw = Mesh { v, t };
        let welded = raw.weld_close(5e-5);
        let solid = if welded.is_watertight() { welded } else { raw };
        let mut opts = p.opts.clone();
        opts.format = format.into();
        opts.name = name.into();
        opts.original_coords = original_coords;
        opts.density = density;
        let (res, bytes, s, zs) = finish(st, &p.rec, &p.notes, &rot, solid, &opts);
        self.output = bytes;
        self.result_sections = s;
        self.result_zs = zs;
        res.to_string()
    }

    pub fn output(&self) -> Uint8Array {
        match &self.output {
            Some(b) => Uint8Array::from(&b[..]),
            None => Uint8Array::new_with_length(0),
        }
    }

    /// Nozzle paths of the finished solid, sliced again, centred like stood_mesh.
    pub fn result_path_positions(&self) -> Float32Array {
        Float32Array::from(&self.result_paths().0[..])
    }

    pub fn result_path_loops(&self) -> Uint32Array {
        Uint32Array::from(&self.result_paths().1[..])
    }

    fn result_paths(&self) -> (Vec<f32>, Vec<u32>) {
        let (Some(st), Some(p)) = (&self.stood, &self.planned) else { return (vec![], vec![]) };
        let Some(rot) = p.rot else { return (vec![], vec![]) };
        // the check slices in the planner's frame: turn back, then centre like stood_mesh
        let back = -p.rec.turn;
        let layers: Vec<Geom> = self.result_sections.iter().map(|g| g.rotate(-back)).collect();
        let _ = rot;
        let (lo, hi) = st.mesh.bounds();
        nozzle_paths(&layers, &self.result_zs, p.opts.line_width, [-(lo[0] + hi[0]) / 2.0, -(lo[1] + hi[1]) / 2.0])
    }
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
