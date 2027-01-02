//! cargo run --release --example weld -- file.3mf : where welding to 5 decimals opens the mesh.
use std::collections::HashMap;
use vase_wing_engine::mesh::read_3mf;
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let m = read_3mf(&std::fs::read(&p).unwrap()).unwrap().remove(0);
    println!("raw watertight {} verts {} tris {}", m.is_watertight(), m.v.len(), m.t.len());
    for d in [8, 6, 5, 4] {
        let w = m.merged(d);
        let mut c: HashMap<(u32, u32), u32> = HashMap::new();
        for f in &w.t { for k in 0..3 { let (a, b) = (f[k], f[(k + 1) % 3]); *c.entry((a.min(b), a.max(b))).or_default() += 1; } }
        let bad: Vec<_> = c.iter().filter(|(_, n)| **n != 2).collect();
        println!("digits {d}: verts {} tris {} bad edges {}", w.v.len(), w.t.len(), bad.len());
        for ((a, b), n) in bad.iter().take(4) { println!("   x{n}: {:?} - {:?}", w.v[*a as usize], w.v[*b as usize]); }
    }
}
