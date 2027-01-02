//! cargo run --release --example layer -- wing.stl i : the planner's layer i, its slits near a given x.
use vase_wing_engine::convert::{convert_plan, Options};
use vase_wing_engine::mesh::load;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = load(&std::fs::read(&a[1]).unwrap(), &a[1]).unwrap();
    let (st, rec, _) = convert_plan(&m, &Options::default()).unwrap();
    let i: usize = a[2].parse().unwrap();
    let (x0, x1): (f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let g = &rec.layers[i];
    let p = g.mitre(-0.45 / 2.0 - 0.005).parts(1e-3);
    println!("layer {i} z {}: area {} path parts {:?}", st.zs[i], g.area(), p.iter().map(|q| q.area()).collect::<Vec<_>>());
    for ((k, id), rows) in &rec.slits {
        for r in rows.iter().filter(|r| r.0 == i && r.1 > x0 && r.1 < x1) {
            println!("  {:?} {id}: x {:.3} y {:.3}..{:.3}", k, r.1, r.2, r.3);
        }
    }
    for (j, s) in rec.sides[i].iter().chain(std::iter::once(&rec.seats[i])).enumerate() {
        if !s.is_empty() { println!("  side/seat {j}: {:?}", s.bounds()); }
    }
    println!("  fill: {:?}  tie: {:?}", rec.fills[i].bounds(), rec.ties[i].bounds());
    let c = g.column((x0 + x1) / 2.0);
    println!("  column at mid: {:?}", c);
}
