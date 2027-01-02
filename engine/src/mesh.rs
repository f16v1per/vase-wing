//! Reading, cleaning, standing up and writing meshes: the file side of vase_convert.py.

use crate::slice::{slice_mesh, Mesh};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

const NS: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";

pub type M4 = [[f64; 4]; 4];

pub fn eye() -> M4 {
    let mut m = [[0.0; 4]; 4];
    for (i, r) in m.iter_mut().enumerate() {
        r[i] = 1.0;
    }
    m
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut m = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            m[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// Inverse of a rigid transform (rotation and translation).
pub fn inv_rigid(m: &M4) -> M4 {
    let mut r = eye();
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = m[j][i];
        }
    }
    for i in 0..3 {
        r[i][3] = -(0..3).map(|k| r[i][k] * m[k][3]).sum::<f64>();
    }
    r
}

impl Mesh {
    pub fn transform(&mut self, m: &M4) {
        for p in self.v.iter_mut() {
            let q = *p;
            for (r, out) in p.iter_mut().enumerate() {
                *out = m[r][0] * q[0] + m[r][1] * q[1] + m[r][2] * q[2] + m[r][3];
            }
        }
    }
    pub fn translate(&mut self, d: [f64; 3]) {
        for p in self.v.iter_mut() {
            for k in 0..3 {
                p[k] += d[k];
            }
        }
    }
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in &self.v {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }
    pub fn extents(&self) -> [f64; 3] {
        let (lo, hi) = self.bounds();
        [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
    }
    pub fn volume(&self) -> f64 {
        let mut s = 0.0;
        for f in &self.t {
            let (a, b, c) = (self.v[f[0] as usize], self.v[f[1] as usize], self.v[f[2] as usize]);
            s += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
        s / 6.0
    }
    pub fn invert(&mut self) {
        for f in self.t.iter_mut() {
            f.swap(1, 2);
        }
    }
    /// Every edge shared by exactly two triangles.
    pub fn is_watertight(&self) -> bool {
        let mut count: HashMap<(u32, u32), u32> = HashMap::with_capacity(self.t.len() * 2);
        for f in &self.t {
            for k in 0..3 {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        !count.is_empty() && count.values().all(|&c| c == 2)
    }
    /// Join every vertex within `tol` of another (in chains), then drop collapsed triangles and pairs of triangles
    /// that lie back to back on the same three vertices. Afterwards no two vertices are closer than `tol`, so a reader
    /// that welds at a finer grid leaves the mesh as it is.
    pub fn weld_close(&self, tol: f64) -> Mesh {
        let n = self.v.len();
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn root(p: &mut [u32], mut i: u32) -> u32 {
            while p[i as usize] != i {
                p[i as usize] = p[p[i as usize] as usize];
                i = p[i as usize];
            }
            i
        }
        let cell = |p: &[f64; 3]| [(p[0] / tol).floor() as i64, (p[1] / tol).floor() as i64, (p[2] / tol).floor() as i64];
        let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::with_capacity(n);
        for (i, p) in self.v.iter().enumerate() {
            grid.entry(cell(p)).or_default().push(i as u32);
        }
        for (i, p) in self.v.iter().enumerate() {
            let c = cell(p);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let Some(list) = grid.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) else { continue };
                        for &j in list {
                            if (j as usize) <= i {
                                continue;
                            }
                            let q = &self.v[j as usize];
                            if (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2) <= tol * tol {
                                let (a, b) = (root(&mut parent, i as u32), root(&mut parent, j));
                                if a != b {
                                    parent[a.max(b) as usize] = a.min(b);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut id = vec![u32::MAX; n];
        let mut v = Vec::new();
        for i in 0..n {
            let r = root(&mut parent, i as u32) as usize;
            if id[r] == u32::MAX {
                id[r] = v.len() as u32;
                v.push(self.v[r]);
            }
            id[i] = id[r];
        }
        let t: Vec<[u32; 3]> = self
            .t
            .iter()
            .map(|f| [id[f[0] as usize], id[f[1] as usize], id[f[2] as usize]])
            .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2])
            .collect();
        // a triangle and its mirror on the same vertices enclose nothing: drop both
        let key = |f: &[u32; 3]| {
            let mut k = *f;
            k.sort_unstable();
            k
        };
        let even = |f: &[u32; 3]| {
            let m = (0..3).min_by_key(|&k| f[k]).unwrap();
            f[(m + 1) % 3] < f[(m + 2) % 3]
        };
        let mut seen: HashMap<[u32; 3], (u32, u32)> = HashMap::with_capacity(t.len());
        for f in &t {
            let e = seen.entry(key(f)).or_insert((0, 0));
            if even(f) { e.0 += 1 } else { e.1 += 1 }
        }
        let t = t
            .into_iter()
            .filter(|f| {
                let (a, b) = seen[&key(f)];
                a != b
            })
            .collect();
        Mesh { v, t }
    }
    /// Join vertices that round to the same point at this many decimals, drop collapsed triangles and unused vertices.
    pub fn merged(&self, digits: i32) -> Mesh {
        let s = 10f64.powi(digits);
        let mut map: HashMap<[i64; 3], u32> = HashMap::with_capacity(self.v.len());
        let mut v: Vec<[f64; 3]> = Vec::new();
        let remap: Vec<u32> = self
            .v
            .iter()
            .map(|p| {
                let k = [(p[0] * s).round() as i64, (p[1] * s).round() as i64, (p[2] * s).round() as i64];
                *map.entry(k).or_insert_with(|| {
                    v.push(*p);
                    (v.len() - 1) as u32
                })
            })
            .collect();
        let t = self
            .t
            .iter()
            .map(|f| [remap[f[0] as usize], remap[f[1] as usize], remap[f[2] as usize]])
            .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2])
            .collect();
        Mesh { v, t }
    }
}

// ------------------------------------------------------------------ reading
pub fn parse_stl(data: &[u8]) -> Result<Mesh, String> {
    let ascii = data.len() >= 5 && data[..5].eq_ignore_ascii_case(b"solid") && {
        let expect = if data.len() >= 84 { 84 + 50 * u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize } else { 0 };
        expect != data.len()
    };
    let mut v: Vec<[f64; 3]> = Vec::new();
    if ascii {
        let text = String::from_utf8_lossy(data);
        let mut cur: Vec<[f64; 3]> = Vec::new();
        for line in text.lines() {
            let mut w = line.split_whitespace();
            if w.next() == Some("vertex") {
                let c: Vec<f64> = w.take(3).filter_map(|s| s.parse().ok()).collect();
                if c.len() == 3 {
                    cur.push([c[0], c[1], c[2]]);
                }
                if cur.len() == 3 {
                    v.append(&mut cur);
                }
            }
        }
    } else {
        if data.len() < 84 {
            return Err("The STL file is too short to hold any triangles.".into());
        }
        let n = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
        if data.len() < 84 + 50 * n {
            return Err("The STL file is cut short.".into());
        }
        v.reserve(n * 3);
        for i in 0..n {
            let o = 84 + 50 * i + 12;
            for k in 0..3 {
                let f = |j: usize| f32::from_le_bytes(data[o + 12 * k + 4 * j..o + 12 * k + 4 * j + 4].try_into().unwrap()) as f64;
                v.push([f(0), f(1), f(2)]);
            }
        }
    }
    let t = (0..v.len() as u32 / 3).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    Ok(Mesh { v, t }.merged(8))
}

fn matrix(text: Option<&str>) -> M4 {
    let mut m = eye();
    if let Some(t) = text {
        let v: Vec<f64> = t.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        if v.len() == 12 {
            for c in 0..4 {
                for r in 0..3 {
                    m[r][c] = v[c * 3 + r];
                }
            }
        }
    }
    m
}

/// All solid parts of a 3MF, including files that keep each object in its own model part.
pub fn read_3mf(data: &[u8]) -> Result<Vec<Mesh>, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| format!("This is not a readable 3MF file: {e}"))?;
    let mut files: HashMap<String, String> = HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.name().to_lowercase().ends_with(".model") {
            let mut s = String::new();
            f.read_to_string(&mut s).map_err(|e| e.to_string())?;
            files.insert(f.name().trim_start_matches('/').to_string(), s);
        }
    }
    let main = files.keys().find(|n| n.to_lowercase().ends_with("3dmodel.model")).cloned().ok_or("The 3MF has no 3D model in it.")?;
    let mut docs: HashMap<String, roxmltree::Document> = HashMap::new();
    for (k, s) in &files {
        let d = roxmltree::Document::parse(s).map_err(|e| format!("The 3MF's model is not valid XML: {e}"))?;
        docs.insert(k.clone(), d);
    }
    let unit = match docs[&main].root_element().attribute("unit").unwrap_or("millimeter") {
        "micron" => 0.001,
        "centimeter" => 10.0,
        "inch" => 25.4,
        "foot" => 304.8,
        "meter" => 1000.0,
        _ => 1.0,
    };
    let mut meshes = Vec::new();
    fn path_attr<'a>(n: &roxmltree::Node<'a, 'a>) -> Option<&'a str> {
        n.attributes().find(|a| a.name() == "path").map(|a| a.value())
    }
    fn add(docs: &HashMap<String, roxmltree::Document>, name: &str, oid: &str, m: M4, depth: u32, out: &mut Vec<Mesh>) -> Result<(), String> {
        if depth > 20 {
            return Err("The 3MF's objects refer to each other in a loop.".into());
        }
        let name = name.trim_start_matches('/');
        let doc = docs.get(name).ok_or_else(|| format!("The 3MF refers to a missing part, {name}."))?;
        let Some(o) = doc.descendants().find(|n| n.has_tag_name((NS, "object")) && n.attribute("id") == Some(oid)) else {
            return Err(format!("The 3MF refers to a missing object, {oid}."));
        };
        if o.attribute("type").unwrap_or("model") != "model" {
            return Ok(());
        }
        if let Some(mesh) = o.children().find(|n| n.has_tag_name((NS, "mesh"))) {
            let mut v = Vec::new();
            let mut t = Vec::new();
            for n in mesh.descendants() {
                if n.has_tag_name((NS, "vertex")) {
                    let g = |k: &str| n.attribute(k).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                    let p = [g("x"), g("y"), g("z")];
                    v.push([
                        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
                        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
                        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
                    ]);
                } else if n.has_tag_name((NS, "triangle")) {
                    let g = |k: &str| n.attribute(k).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
                    t.push([g("v1"), g("v2"), g("v3")]);
                }
            }
            if t.iter().any(|f| f.iter().any(|&i| i as usize >= v.len())) {
                return Err("The 3MF has a triangle that refers to a missing vertex.".into());
            }
            out.push(Mesh { v, t });
        }
        for c in o.descendants().filter(|n| n.has_tag_name((NS, "component"))) {
            let part = path_attr(&c).unwrap_or(name).to_string();
            add(docs, &part, c.attribute("objectid").unwrap_or(""), mul(&m, &matrix(c.attribute("transform"))), depth + 1, out)?;
        }
        Ok(())
    }
    let items: Vec<(String, String, M4)> = docs[&main]
        .descendants()
        .filter(|n| n.has_tag_name((NS, "item")))
        .map(|n| (path_attr(&n).unwrap_or(&main).to_string(), n.attribute("objectid").unwrap_or("").to_string(), matrix(n.attribute("transform"))))
        .collect();
    for (part, oid, m) in items {
        add(&docs, &part, &oid, m, 0, &mut meshes)?;
    }
    for m in meshes.iter_mut() {
        for p in m.v.iter_mut() {
            for k in 0..3 {
                p[k] *= unit;
            }
        }
    }
    Ok(meshes)
}

/// Read a wing from a file's bytes and check that it is one closed solid in millimetres.
pub fn load(data: &[u8], name: &str) -> Result<Mesh, String> {
    let kind = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let meshes = match kind.as_str() {
        "3mf" => read_3mf(data)?,
        "stl" => vec![parse_stl(data)?],
        _ => return Err(format!(".{kind} is not supported. Export the part as STL or 3MF in millimetres.")),
    };
    if meshes.len() != 1 {
        return Err(format!("Expected one part, found {}. Export the wing panel on its own.", meshes.len()));
    }
    let whole = &meshes[0];
    let mut m = whole.merged(5);
    for digits in [5, 4, 3] {
        m = whole.merged(digits);
        if m.is_watertight() {
            break;
        }
    }
    if m.t.is_empty() {
        return Err("The file has no solid geometry.".into());
    }
    if !m.is_watertight() {
        return Err("The mesh has open edges, so it is not a closed solid. A slicer may still accept it. Repair it there and export it again, or export it from CAD as one solid body.".into());
    }
    if m.volume() < 0.0 {
        m.invert();
    }
    let e = m.extents();
    let longest = e[0].max(e[1]).max(e[2]);
    if longest < 10.0 {
        return Err(format!("The part is only {longest:.2} units long. Export it in millimetres."));
    }
    Ok(m)
}

// ------------------------------------------------------------------ orientation
pub fn dir(up: &str) -> Option<(usize, f64)> {
    Some(match up {
        "x" => (0, 1.0),
        "-x" => (0, -1.0),
        "y" => (1, 1.0),
        "-y" => (1, -1.0),
        "z" => (2, 1.0),
        "-z" => (2, -1.0),
        _ => return None,
    })
}

/// Copy of the part with direction `up` pointing to +Z and its lowest point at 0, and the matrix used.
pub fn stand(m: &Mesh, up: &str) -> (Mesh, M4) {
    let (axis, sign) = dir(up).unwrap_or((2, 1.0));
    let mut r = [[0.0; 3]; 3];
    r[2][axis] = sign;
    let others: Vec<usize> = (0..3).filter(|&i| i != axis).collect();
    let (a, b) = (others[0], others[1]);
    r[0][a] = 1.0;
    r[1][b] = 1.0;
    let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1]) - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0]) + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
    if det < 0.0 {
        r[1][b] = -1.0;
    }
    let mut mm = eye();
    for i in 0..3 {
        for j in 0..3 {
            mm[i][j] = r[i][j];
        }
    }
    let mut out = Mesh { v: m.v.clone(), t: m.t.clone() };
    out.transform(&mm);
    let (lo, _) = out.bounds();
    let mut m2 = eye();
    m2[2][3] = -lo[2];
    out.transform(&m2);
    (out, mul(&m2, &mm))
}

/// Best direction to point up, with the reason.
pub fn find_up(m: &Mesh) -> Result<(String, String), String> {
    let e = m.extents();
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| e[a].partial_cmp(&e[b]).unwrap());
    let names = ["x", "y", "z"];
    let mut ends: Vec<(&str, f64)> = Vec::new();
    for &a in &order[1..] {
        let (s, _) = stand(m, names[a]);
        let h = s.extents()[2];
        let sec = slice_mesh(&s, &[0.03 * h, 0.5 * h, 0.97 * h])?;
        let a_: Vec<f64> = sec.iter().map(|g| g.area()).collect();
        let big = a_.iter().cloned().fold(f64::NEG_INFINITY, f64::max).max(1e-9);
        ends.push((names[a], a_[0].min(a_[2]) / big));
    }
    let mut up = ends[0];
    for &x in &ends[1..] {
        if x.1 > up.1 {
            up = x;
        }
    }
    let up = up.0;
    if up == "z" {
        return Ok(("z".into(), "standing on end as it came in, so kept that way up. --up=-z turns it over".into()));
    }
    let (s, _) = stand(m, up);
    let h = s.extents()[2];
    let zs: Vec<f64> = (0..160).map(|i| 0.1 + (h - 0.2) * i as f64 / 159.0).collect();
    let sec = slice_mesh(&s, &zs)?;
    let many: Vec<bool> = sec.iter().map(|g| g.parts_ref(1.0).len() > 1).collect();
    let low = many[..80].iter().filter(|b| **b).count();
    let high = many[80..].iter().filter(|b| **b).count();
    let split = "the other end is split into pieces, so it goes on top";
    if low > high {
        return Ok((format!("-{up}"), split.into()));
    }
    if high > low {
        return Ok((up.into(), split.into()));
    }
    if sec[158].fill().area() > 1.02 * sec[1].fill().area() {
        return Ok((format!("-{up}"), "larger end on the bed".into()));
    }
    Ok((up.into(), "larger end on the bed".into()))
}

// ------------------------------------------------------------------ writing
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// closing: gap closing radius to store with the part. Bambu Studio and OrcaSlicer read it when the 3MF is opened as a project.
pub fn save_3mf(m: &Mesh, name: &str, closing: Option<f64>, bed: (f64, f64), bottom: i64) -> Result<Vec<u8>, String> {
    let mut v = String::with_capacity(m.v.len() * 50);
    for p in &m.v {
        v += &format!("<vertex x=\"{:.5}\" y=\"{:.5}\" z=\"{:.5}\"/>", p[0], p[1], p[2]);
    }
    let mut t = String::with_capacity(m.t.len() * 40);
    for f in &m.t {
        t += &format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", f[0], f[1], f[2]);
    }
    let name = xml_escape(name);
    let settings = closing.is_some() || bottom != 0;
    let (top, item) = if settings {
        (
            "<object id=\"2\" type=\"model\"><components><component objectid=\"1\"/></components></object>".to_string(),
            format!("<item objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 {} {} 0\"/>", bed.0, bed.1),
        )
    } else {
        (String::new(), "<item objectid=\"1\"/>".to_string())
    };
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |path: &str, body: &str| -> Result<(), String> {
            z.start_file(path, opt).map_err(|e| e.to_string())?;
            z.write_all(body.as_bytes()).map_err(|e| e.to_string())
        };
        put("[Content_Types].xml", "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>")?;
        put("_rels/.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>")?;
        put(
            "3D/3dmodel.model",
            &format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"{NS}\"><resources><object id=\"1\" type=\"model\"><mesh><vertices>{v}</vertices><triangles>{t}</triangles></mesh></object>{top}</resources><build>{item}</build></model>"),
        )?;
        if settings {
            let mut extra = String::new();
            if let Some(c) = closing {
                extra += &format!("    <metadata key=\"slice_closing_radius\" value=\"{c}\"/>\n");
            }
            if bottom != 0 {
                extra += &format!("    <metadata key=\"bottom_shell_layers\" value=\"{bottom}\"/>\n");
            }
            put("Metadata/model_settings.config", &format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n  <object id=\"2\">\n    <metadata key=\"name\" value=\"{name}\"/>\n    <metadata key=\"extruder\" value=\"1\"/>\n{extra}    <part id=\"1\" subtype=\"normal_part\">\n      <metadata key=\"name\" value=\"{name}\"/>\n      <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n    </part>\n  </object>\n</config>\n"))?;
        }
        z.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf.into_inner())
}

pub fn save_stl(m: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(84 + 50 * m.t.len());
    let mut head = [0u8; 80];
    head[..15].copy_from_slice(b"vase-wing-web  ");
    out.extend_from_slice(&head);
    out.extend_from_slice(&(m.t.len() as u32).to_le_bytes());
    for f in &m.t {
        let (a, b, c) = (m.v[f[0] as usize], m.v[f[1] as usize], m.v[f[2] as usize]);
        let (u, w) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let mut nrm = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let l = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
        if l > 0.0 {
            nrm = [nrm[0] / l, nrm[1] / l, nrm[2] / l];
        }
        for p in [nrm, a, b, c] {
            for k in 0..3 {
                out.extend_from_slice(&(p[k] as f32).to_le_bytes());
            }
        }
        out.extend_from_slice(&[0, 0]);
    }
    out
}
