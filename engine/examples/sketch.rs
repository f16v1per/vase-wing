//! cargo run --release --example sketch -- wing.stl : time the live-preview sketch.
use vase_wing_engine::convert::{stand_and_slice, Options};
use vase_wing_engine::mesh::{find_up, load};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = load(&std::fs::read(&a[1]).unwrap(), &a[1]).unwrap();
    let (up, why) = find_up(&m).unwrap();
    let o = Options::default();
    let t = std::time::Instant::now();
    let st = stand_and_slice(&m, &up, &why, o.layer_height).unwrap();
    println!("stand and slice {:.2} s", t.elapsed().as_secs_f64());
    for every in [5, 1] {
        let t = std::time::Instant::now();
        let s = vase_wing_engine::plan::sketch(&st.sections, &st.zs, &o.cfg, every).map_err(|_| "refused").unwrap();
        println!("sketch every {every}: {} outline and {} rib segments in {:.3} s", s.0.len(), s.1.len(), t.elapsed().as_secs_f64());
    }
    let t = std::time::Instant::now();
    let rl = vase_wing_engine::plan::relief(&st.sections, &st.zs, &o.cfg, 0.5).map_err(|_| "refused").unwrap();
    let peak = rl.a.iter().chain(rl.b.iter()).filter(|v| v.is_finite()).fold(0f32, |m, v| m.max(*v));
    let dump: Vec<u8> = rl.a.iter().chain(rl.b.iter()).flat_map(|v| v.to_le_bytes()).collect();
    std::fs::write(std::env::var("RELIEF_OUT").unwrap_or("relief.bin".into()), [&(rl.cols as u32).to_le_bytes()[..], &(rl.rows as u32).to_le_bytes()[..], &dump[..]].concat()).unwrap();
    println!("relief {} x {} cells in {:.3} s, thickest {:.1} mm, highest {:.1} mm, b is top {}", rl.cols, rl.rows, t.elapsed().as_secs_f64(), rl.thickest, peak, rl.b_is_top);
}
