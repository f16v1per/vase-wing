//! cargo run --release --example plan -- wing.stl [key=value ...]
//! Plans a wing and prints the notes and counts as JSON, for comparing with vase_wing.py.
use std::time::Instant;
use vase_wing_engine::convert::{cut_list, convert_plan, Options};
use vase_wing_engine::mesh::load;
use vase_wing_engine::plan::Kind;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let mut o = serde_json::to_value(Options::default()).unwrap();
    for kv in &args[2..] {
        let (k, v) = kv.split_once('=').unwrap();
        let val: serde_json::Value = serde_json::from_str(v).unwrap_or(serde_json::Value::String(v.into()));
        if o.get(k).is_some() { o[k] = val; } else { o["cfg"][k] = val; }
    }
    let opts: Options = serde_json::from_value(o).unwrap();
    let t0 = Instant::now();
    let data = std::fs::read(path).unwrap();
    let m = load(&data, path).unwrap();
    match convert_plan(&m, &opts) {
        Err(e) => println!("{}", e),
        Ok((st, rec, notes)) => {
            let t1 = t0.elapsed().as_secs_f64();
            let (_, _, cuts) = cut_list(&st, &rec, opts.cfg.slit_width);
            let count = |k: Kind| rec.slits.iter().filter(|((kk, _), _)| *kk == k).map(|(_, v)| v.len()).sum::<usize>();
            println!("{}", serde_json::json!({"up": st.up, "why": st.why, "seconds": t1, "notes": notes, "turn": rec.turn,
                "rows": {"join": count(Kind::Join), "web": count(Kind::Web), "rib": count(Kind::Rib), "stringer": count(Kind::Stringer)},
                "combs": rec.combs.values().map(|v| v.len()).sum::<usize>(), "ribbons": cuts.ribbons.len(), "slabs": cuts.slabs.len(), "add": cuts.add.len()}));
        }
    }
}
