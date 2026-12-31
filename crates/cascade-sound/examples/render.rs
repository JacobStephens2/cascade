//! Render to raw interleaved f32 on stdout.
//! `render SECONDS SEED [height distance rain] [--model model.json]`
use cascade_sound::*;
use std::io::Write;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut model = FALLS;
    if let Some(i) = args.iter().position(|a| a == "--model") {
        let j: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&args[i + 1]).unwrap()).unwrap();
        load(&mut model, &j);
        args.drain(i..i + 2);
    }
    let num = |i: usize, d: f32| args.get(i).map_or(d, |v| v.parse().unwrap());
    let (seconds, seed) = (num(0, 10.0), num(1, 1.0) as u64);
    let mut w = Waterfall::with_model(48_000.0, seed, model);
    let s = Scene::DEFAULT;
    w.set_scene(Scene {
        height: num(2, s.height),
        distance: num(3, s.distance),
        rain: num(4, s.rain),
    });
    let mut left = (seconds * 48_000.0) as usize;
    let mut buf = vec![0f32; 48_000];
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    while left > 0 {
        let n = left.min(buf.len() / 2);
        w.render_interleaved(&mut buf[..2 * n]);
        let bytes: Vec<u8> = buf[..2 * n].iter().flat_map(|v| v.to_le_bytes()).collect();
        if out.write_all(&bytes).is_err() {
            return;
        }
        left -= n;
    }
}

fn fill(to: &mut [f32], j: &serde_json::Value) {
    if let Some(a) = j.as_array() {
        for (t, v) in to.iter_mut().zip(a) {
            *t = v.as_f64().unwrap() as f32;
        }
    }
}

fn load(m: &mut Model, j: &serde_json::Value) {
    fill(&mut m.body_db, &j["body_db"]);
    fill(&mut m.alike, &j["alike"]);
    fill(&mut m.together, &j["together"]);
    for s in 0..SPEEDS {
        fill(&mut m.sway_db[s], &j["sway_db"][s]);
    }
    if let Some(v) = j["tilt_db"].as_f64() {
        m.tilt_db = v as f32;
    }
    for (i, s) in m.splashes.iter_mut().enumerate() {
        let mut v = [s.hz, s.width, s.rate, s.decay_ms, s.spread, s.level_db];
        fill(&mut v, &j["splashes"][i]);
        *s = Splash {
            hz: v[0],
            width: v[1],
            rate: v[2],
            decay_ms: v[3],
            spread: v[4],
            level_db: v[5],
        };
    }
}
