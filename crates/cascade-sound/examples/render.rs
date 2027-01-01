//! Render to raw interleaved f32 on stdout.
//! `render SECONDS SEED [height distance rain] [--model far.json] [--near near.json] [--rate HZ]`
use cascade_sound::*;
use std::io::Write;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let (mut far, mut near) = (FALLS, WATER);
    let mut rate = 48_000.0f32;
    let mut shipped = true;
    for (flag, model) in [("--model", &mut far), ("--near", &mut near)] {
        if let Some(i) = args.iter().position(|a| a == flag) {
            let text = std::fs::read_to_string(&args[i + 1]).unwrap();
            load(model, &serde_json::from_str(&text).unwrap());
            shipped = false;
            args.drain(i..i + 2);
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--rate") {
        rate = args[i + 1].parse().unwrap();
        args.drain(i..i + 2);
    }
    let num = |i: usize, d: f32| args.get(i).map_or(d, |v| v.parse().unwrap());
    let (seconds, seed) = (num(0, 10.0), num(1, 1.0) as u64);
    let mut w = match shipped {
        true => Waterfall::new(rate, seed),
        false => Waterfall::with_models(rate, seed, far, near),
    };
    let s = Scene::DEFAULT;
    w.set_scene(Scene {
        height: num(2, s.height),
        distance: num(3, s.distance),
        rain: num(4, s.rain),
    });
    let mut left = (seconds * rate) as usize;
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

/// Fill a table from one flat list, row after row.
fn rows<'a>(rows: impl Iterator<Item = &'a mut [f32]>, j: &serde_json::Value) {
    let mut from = j
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32);
    rows.for_each(|r| r.fill_with(|| from.next().unwrap()));
}

fn load(m: &mut Model, j: &serde_json::Value) {
    for (tones, name) in [(&mut m.low[..], "low"), (&mut m.high[..], "high")] {
        for (t, v) in tones.iter_mut().zip(j[name].as_array().unwrap().chunks(4)) {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap() as f32);
            *t = Tone {
                left_db: a,
                right_db: b,
                alike: [c, d],
            };
        }
    }
    rows(
        m.surge.iter_mut().flatten().map(|r| &mut r[..]),
        &j["surge"],
    );
    rows(m.sway.iter_mut().flatten().map(|r| &mut r[..]), &j["sway"]);
    for (s, v) in m
        .splashes
        .iter_mut()
        .zip(j["splashes"].as_array().unwrap().chunks(4))
    {
        let [rate, decay_ms, spread, share] = [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap() as f32);
        *s = Splash {
            rate,
            decay_ms,
            spread,
            share,
        };
    }
    for (d, v) in m
        .droplets
        .iter_mut()
        .zip(j["droplets"].as_array().unwrap().chunks(5))
    {
        let [hz, rate, cycles, level_db, steep] =
            [0, 1, 2, 3, 4].map(|i| v[i].as_f64().unwrap() as f32);
        *d = Droplet {
            hz,
            rate,
            cycles,
            level_db,
            steep,
        };
    }
}
