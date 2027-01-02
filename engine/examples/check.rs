//! cargo run --release --example check -- solid.bin z [z...] : detail of the final one-line check at these heights.
//! solid.bin: u32 vertex count, u32 triangle count, f64 xyz per vertex, u32 triple per triangle.
use vase_wing_engine::geom::*;
use vase_wing_engine::slice::{slice_mesh, Mesh};
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let nv = u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
    let nt = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let f = |i: usize| f64::from_le_bytes(b[8 + 8 * i..16 + 8 * i].try_into().unwrap());
    let v: Vec<[f64; 3]> = (0..nv).map(|i| [f(3 * i), f(3 * i + 1), f(3 * i + 2)]).collect();
    let o = 8 + 24 * nv;
    let u = |i: usize| u32::from_le_bytes(b[o + 4 * i..o + 4 * i + 4].try_into().unwrap());
    let t: Vec<[u32; 3]> = (0..nt).map(|i| [u(3 * i), u(3 * i + 1), u(3 * i + 2)]).collect();
    let m = Mesh { v, t };
    let zs: Vec<f64> = std::env::args().skip(2).map(|s| s.parse().unwrap()).collect();
    let bb = |r: &Ring| {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for q in r {
            for k in 0..2 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
        [lo[0], lo[1], hi[0], hi[1]]
    };
    for (z, g) in zs.iter().zip(slice_mesh(&m, &zs).unwrap()) {
        println!("z {z}");
        for p in g.parts(0.0) {
            println!("  raw part area {:.3}, holes {:?}", p.area(), p.holes.iter().map(|h| (ring_area_signed(h), bb(h))).collect::<Vec<_>>());
        }
        let closed = g.mitre(0.049).mitre(-0.049).union(&g);
        let path = union_polys(&closed.parts(0.0)).mitre(-0.45 / 2.0 - 0.005);
        for p in path.parts(1e-3) {
            println!("  path part area {:.3} bb {:?}, holes {:?}", p.area(), p.bb, p.holes.iter().map(|h| (ring_area_signed(h), bb(h))).collect::<Vec<_>>());
        }
    }
}
