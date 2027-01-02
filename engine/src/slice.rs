//! Cross-sections of a closed triangle mesh, following shared edges so loops always close.

use crate::geom::{even_odd, Geom, Pt};
use std::collections::HashMap;

pub struct Mesh {
    pub v: Vec<[f64; 3]>,
    pub t: Vec<[u32; 3]>,
}

/// Cross-sections at the heights zs. Vertices closer than 1e-5 mm are joined first.
pub fn slice_mesh(m: &Mesh, zs: &[f64]) -> Result<Vec<Geom>, String> {
    // join vertices that round to the same point, and drop collapsed triangles
    let mut map: HashMap<[i64; 3], u32> = HashMap::with_capacity(m.v.len());
    let mut v: Vec<[f64; 3]> = Vec::with_capacity(m.v.len());
    let mut remap = vec![0u32; m.v.len()];
    for (i, p) in m.v.iter().enumerate() {
        let k = [(p[0] * 1e5).round() as i64, (p[1] * 1e5).round() as i64, (p[2] * 1e5).round() as i64];
        remap[i] = *map.entry(k).or_insert_with(|| {
            v.push(*p);
            (v.len() - 1) as u32
        });
    }
    let t: Vec<[u32; 3]> = m
        .t
        .iter()
        .map(|f| [remap[f[0] as usize], remap[f[1] as usize], remap[f[2] as usize]])
        .filter(|f| f[0] != f[1] && f[1] != f[2] && f[0] != f[2])
        .collect();
    let n = v.len() as u64;

    // triangles by the layers they cross
    let sorted = zs.windows(2).all(|w| w[0] <= w[1]);
    let mut by_layer: Vec<Vec<u32>> = vec![Vec::new(); zs.len()];
    for (ti, f) in t.iter().enumerate() {
        let zz = [v[f[0] as usize][2], v[f[1] as usize][2], v[f[2] as usize][2]];
        let lo = zz[0].min(zz[1]).min(zz[2]);
        let hi = zz[0].max(zz[1]).max(zz[2]);
        if sorted {
            let a = zs.partition_point(|&z| z + 1.3e-6 <= lo);
            let b = zs.partition_point(|&z| z + 1.3e-6 < hi);
            for l in a..b {
                by_layer[l].push(ti as u32);
            }
        } else {
            for (l, &z) in zs.iter().enumerate() {
                let z = z + 1.3e-6;
                if lo < z && hi > z {
                    by_layer[l].push(ti as u32);
                }
            }
        }
    }

    let mut out = Vec::with_capacity(zs.len());
    for (l, &z0) in zs.iter().enumerate() {
        let z = z0 + 1.3e-6;
        let tris = &by_layer[l];
        if tris.is_empty() {
            out.push(Geom::empty());
            continue;
        }
        // each triangle gives one segment between the crossings of two of its edges
        let mut link: HashMap<u64, Vec<(u64, usize)>> = HashMap::with_capacity(tris.len() * 2);
        let mut order: Vec<u64> = Vec::with_capacity(tris.len() * 2);
        let mut pt: HashMap<u64, Pt> = HashMap::with_capacity(tris.len() * 2);
        for (i, &ti) in tris.iter().enumerate() {
            let f = t[ti as usize];
            let up = [v[f[0] as usize][2] > z, v[f[1] as usize][2] > z, v[f[2] as usize][2] > z];
            let ups = up.iter().filter(|u| **u).count();
            let lone = if ups == 1 { up.iter().position(|u| *u).unwrap() } else { up.iter().position(|u| !*u).unwrap() };
            let a = f[lone] as usize;
            let b = f[(lone + 1) % 3] as usize;
            let c = f[(lone + 2) % 3] as usize;
            let cross = |p: usize, q: usize| -> (Pt, u64) {
                let fr = (z - v[p][2]) / (v[q][2] - v[p][2]);
                let pp = [v[p][0] + fr * (v[q][0] - v[p][0]), v[p][1] + fr * (v[q][1] - v[p][1])];
                let (lo, hi) = (p.min(q) as u64, p.max(q) as u64);
                (pp, lo * n + hi)
            };
            let (p1, k1) = cross(a, b);
            let (p2, k2) = cross(a, c);
            for (k, o) in [(k1, k2), (k2, k1)] {
                link.entry(k)
                    .or_insert_with(|| {
                        order.push(k);
                        Vec::new()
                    })
                    .push((o, i));
            }
            pt.insert(k1, p1);
            pt.insert(k2, p2);
        }
        let mut used = vec![false; tris.len()];
        let mut loops: Vec<Vec<Pt>> = Vec::new();
        for &start in &order {
            let mut lp: Vec<Pt> = Vec::new();
            let mut k = start;
            loop {
                let nxt = link[&k].iter().find(|(_, i)| !used[*i]).cloned();
                match nxt {
                    None => break,
                    Some((j, i)) => {
                        used[i] = true;
                        lp.push(pt[&k]);
                        k = j;
                    }
                }
            }
            if lp.len() > 2 {
                if k != start {
                    return Err(format!("The wing's mesh is not closed near {:.1} mm. Repair the model first.", z));
                }
                loops.push(lp);
            }
        }
        out.push(even_odd(loops));
    }
    Ok(out)
}
