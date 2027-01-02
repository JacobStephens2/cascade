use cascade_sound::*;

const CORNERS: [[f32; 3]; 9] = [
    [0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0],
    [0.0, 1.0, 1.0],
    [1.0, 0.0, 0.0],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 0.0],
    [1.0, 1.0, 1.0],
    [0.5, 0.5, 0.5],
];

fn scene([height, distance, rain]: [f32; 3]) -> Scene {
    Scene {
        height,
        distance,
        rain,
    }
}

fn play(w: &mut Waterfall, samples: usize) -> [Vec<f32>; 2] {
    let (mut l, mut r) = (vec![0.0; samples], vec![0.0; samples]);
    w.render(&mut l, &mut r);
    [l, r]
}

/// Average power per hertz at evenly spaced frequencies, `n` points at a time.
fn spectrum(x: &[f32], rate: f32, n: usize) -> Vec<f64> {
    let window: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let scale = 2.0 / (rate as f64 * window.iter().map(|w| w * w).sum::<f64>());
    let mut sum = vec![0.0; n / 2];
    let mut frames = 0;
    for start in (0..x.len() - n).step_by(n / 2) {
        let mut re: Vec<f64> = (0..n).map(|i| x[start + i] as f64 * window[i]).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        for (k, s) in sum.iter_mut().enumerate() {
            *s += re[k] * re[k] + im[k] * im[k];
        }
        frames += 1;
    }
    sum.iter().map(|s| s * scale / frames as f64).collect()
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    if n == 1 {
        return;
    }
    let half = |x: &[f64], odd: usize| x.iter().skip(odd).step_by(2).copied().collect::<Vec<_>>();
    let (mut ar, mut ai, mut br, mut bi) = (half(re, 0), half(im, 0), half(re, 1), half(im, 1));
    fft(&mut ar, &mut ai);
    fft(&mut br, &mut bi);
    for k in 0..n / 2 {
        let (s, c) = (-std::f64::consts::TAU * k as f64 / n as f64).sin_cos();
        let (tr, ti) = (br[k] * c - bi[k] * s, br[k] * s + bi[k] * c);
        (re[k], im[k]) = (ar[k] + tr, ai[k] + ti);
        (re[k + n / 2], im[k + n / 2]) = (ar[k] - tr, ai[k] - ti);
    }
}

fn a_weight(hz: f64) -> f64 {
    let f = hz * hz;
    let a = 12194f64.powi(2) * f * f
        / ((f + 20.6f64.powi(2))
            * ((f + 107.7f64.powi(2)) * (f + 737.9f64.powi(2))).sqrt()
            * (f + 12194f64.powi(2)));
    a * a * 1.5849
}

/// Loudness in decibels, weighted as hearing is.
fn heard(x: &[f32], rate: f32) -> f64 {
    let n = 4096;
    let step = rate as f64 / n as f64;
    let sum: f64 = spectrum(x, rate, n)
        .iter()
        .enumerate()
        .skip(1)
        .map(|(k, p)| p * step * a_weight(k as f64 * step))
        .sum();
    10.0 * sum.log10()
}

#[test]
fn every_corner_is_finite_and_never_clips() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for c in CORNERS {
            let mut w = Waterfall::new(rate, 11);
            w.set_scene(scene(c));
            for x in play(&mut w, 3 * rate as usize).iter().flatten() {
                assert!(x.is_finite() && x.abs() <= 1.0, "{c:?} at {rate}: {x}");
            }
        }
    }
}

#[test]
fn corners_keep_a_sensible_loudness() {
    let loud = |c| {
        let mut w = Waterfall::new(48_000.0, 3);
        w.set_scene(scene(c));
        play(&mut w, 48_000 / 4);
        heard(&play(&mut w, 48_000 * 6)[0], 48_000.0)
    };
    let usual = loud([0.5, 0.5, 0.0]);
    for c in CORNERS {
        let off = loud(c) - usual;
        assert!(off.abs() < 3.0, "{c:?} is {off:.1} dB from the usual");
    }
}

#[test]
fn slices_do_not_change_the_sound() {
    for rate in [48_000.0, 96_000.0] {
        let whole = {
            let mut w = Waterfall::new(rate, 5);
            w.set_scene(scene([0.5, 0.5, 0.7]));
            play(&mut w, 20_000)
        };
        let mut w = Waterfall::new(rate, 5);
        w.set_scene(scene([0.5, 0.5, 0.7]));
        let (mut at, mut size) = (0, 1);
        while at < 20_000 {
            let n = size.min(20_000 - at);
            let part = play(&mut w, n);
            assert_eq!(part[0], whole[0][at..at + n]);
            assert_eq!(part[1], whole[1][at..at + n]);
            at += n;
            size = (size * 7 + 3) % 1009 + 1;
        }
        let mut w = Waterfall::new(rate, 5);
        w.set_scene(scene([0.5, 0.5, 0.7]));
        let mut mixed = vec![0.0; 40_000];
        for part in mixed.chunks_mut(1_234) {
            w.render_interleaved(part);
        }
        assert!((0..20_000).all(|i| mixed[2 * i] == whole[0][i] && mixed[2 * i + 1] == whole[1][i]));
    }
}

#[test]
fn a_seed_repeats_and_another_differs() {
    let sound = |seed| play(&mut Waterfall::new(48_000.0, seed), 9_600);
    assert_eq!(sound(1), sound(1));
    let (a, b) = (sound(1), sound(2));
    let same = a[0].iter().zip(&b[0]).filter(|(a, b)| a == b).count();
    assert!(same < 100, "{same} samples alike");
}

#[test]
fn tone_follows_the_model_at_every_rate() {
    for (rate, model) in [
        (44_100.0, FALLS),
        (48_000.0, FALLS),
        (48_000.0, WATER),
        (96_000.0, FALLS),
    ] {
        let n = 32_768;
        let mut w = Waterfall::with_model(rate, 21, model);
        let sound = play(&mut w, 60 * rate as usize);
        let sides = sound.map(|x| spectrum(&x, rate, n));
        for third in 0..=26 {
            let mid = 31.5 * 2f32.powf(third as f32 / 3.0);
            let step = rate / n as f32;
            // The far model ends here, as the recording does.
            if model.tone(mid).left_db < -120.0 {
                continue;
            }
            let bins = (mid * 0.891 / step).ceil() as usize..(mid * 1.122 / step) as usize;
            let (mut made, mut wanted) = (0.0, 0.0);
            for k in bins {
                let tone = model.tone(k as f32 * step);
                wanted += 10f64.powf(0.1 * tone.left_db as f64);
                wanted += 10f64.powf(0.1 * tone.right_db as f64);
                made += sides[0][k] + sides[1][k];
            }
            let off = 10.0 * (made / wanted).log10();
            // The narrow bass bands are still settling after a minute.
            let allowed = match mid {
                hz if hz < 60.0 => 1.3,
                hz if hz < 200.0 => 0.9,
                _ => 0.5,
            };
            assert!(off.abs() < allowed, "{mid} Hz at {rate}: {off:.2} dB");
        }
    }
}

#[test]
fn distance_runs_from_open_water_to_the_soft_falls() {
    // Share of the energy between 88 and 177 Hz, and between 0.7 and 2.8 kHz.
    let shares = |distance| {
        let mut w = Waterfall::new(48_000.0, 4);
        w.set_scene(scene([0.5, distance, 0.0]));
        let power = spectrum(&play(&mut w, 48_000 * 20)[0], 48_000.0, 4096);
        let sum = |from: f64, to: f64| {
            let bin = |hz: f64| (hz / 48_000.0 * 4096.0) as usize;
            power[bin(from)..bin(to)].iter().sum::<f64>()
        };
        let all = sum(88.0, 10_500.0);
        [(88.0, 177.0), (707.0, 2828.0)].map(|(a, b)| 10.0 * (sum(a, b) / all).log10())
    };
    let (near, usual, far) = (shares(0.2), shares(0.5), shares(1.0));
    assert!(near[0] < -4.0 && near[1] > -5.5, "{near:?}");
    assert!(usual[0] < -4.0 && usual[1] > -5.5, "{usual:?}");
    assert!(far[0] > -7.0 && far[1] < -5.0, "{far:?}");
}

#[test]
fn the_default_sounds_like_the_recording() {
    let mut w = Waterfall::new(48_000.0, 6);
    let [l, r] = play(&mut w, 48_000 * 60);
    let power = spectrum(&l, 48_000.0, 4096);
    let sum = |from: f64, to: f64| {
        let bin = |hz: f64| (hz / 48_000.0 * 4096.0) as usize;
        power[bin(from)..bin(to)].iter().sum::<f64>()
    };
    // The recording's bass, middle and top against its octave around 1 kHz.
    let level = |from, to| 10.0 * (sum(from, to) / sum(707.0, 1414.0)).log10();
    for (from, to, recorded) in [
        (35.0, 88.0, 11.94),
        (177.0, 354.0, 0.37),
        (5657.0, 11_314.0, -7.59),
    ] {
        let made = level(from, to);
        assert!((made - recorded).abs() < 0.6, "{from} Hz: {made:.2} dB");
    }
    let empty = level(11_500.0, 20_000.0);
    assert!(empty < -24.0, "past the recording's end: {empty:.1} dB");

    // Nearly the same in both ears at the top, which three differences single
    // out: 0 is the same, 2 has nothing in common.
    let top = |x: &[f32]| -> f64 {
        x.windows(4)
            .map(|x| (x[3] - 3.0 * x[2] + 3.0 * x[1] - x[0]) as f64)
            .map(|d| d * d)
            .sum()
    };
    let between: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
    let apart = top(&between) / top(&l);
    assert!(apart < 0.5, "{apart:.2} apart");
}

/// Power in a range of FFT bins in each short moment, quietest first. The two
/// ears are added together, or with a `sign` of -1 the one is taken from the
/// other.
fn moments(ears: &[Vec<f32>; 2], sign: f32, bins: std::ops::Range<usize>) -> Vec<f64> {
    let n = 256;
    let window: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
        .collect();
    let mut all: Vec<f64> = ears[0]
        .chunks_exact(n)
        .zip(ears[1].chunks_exact(n))
        .map(|(l, r)| {
            let both = l.iter().zip(r).zip(&window);
            let mut re: Vec<f64> = both.map(|((l, r), w)| (l + sign * r) as f64 * w).collect();
            let mut im = vec![0.0; n];
            fft(&mut re, &mut im);
            bins.clone().map(|k| re[k] * re[k] + im[k] * im[k]).sum()
        })
        .collect();
    all.sort_by(f64::total_cmp);
    all
}

/// Two ways the treble has crackled, both plain to hear.
#[test]
fn the_treble_does_not_crackle() {
    let ears = play(&mut Waterfall::new(48_000.0, 5), 60 * 48_000);
    let treble = moments(&ears, 1.0, 35..49); // 6.5 to 9 kHz
    let usual = treble[treble.len() / 2];
    let under = |all: Vec<f64>| 10.0 * (usual / all[all.len() * 999 / 1000]).log10();
    // The treble is nearly the same in both ears, so anything that isn't stands
    // out. The recording stays 7.7 dB under.
    let apart = under(moments(&ears, -1.0, 35..49));
    assert!(apart > 7.0, "the ears differ by {apart:.1} dB under it");
    // From 12 to 18 kHz the recording is silent, so a droplet that starts
    // suddenly or ends too soon is heard there as a click.
    let clicks = under(moments(&ears, 1.0, 64..97));
    assert!(clicks > 25.0, "clicks are {clicks:.1} dB under it");
}

#[test]
fn height_brings_the_boom() {
    // Energy between 30 and 90 Hz against the middle, in decibels.
    let boom = |height, distance| {
        let mut w = Waterfall::new(48_000.0, 4);
        w.set_scene(scene([height, distance, 0.0]));
        let power = spectrum(&play(&mut w, 48_000 * 20)[0], 48_000.0, 4096);
        let sum = |from: f64, to: f64| {
            let bin = |hz: f64| (hz / 48_000.0 * 4096.0) as usize;
            power[bin(from)..bin(to)].iter().sum::<f64>()
        };
        10.0 * (sum(30.0, 90.0) / sum(707.0, 2828.0)).log10()
    };
    for distance in [0.0, 0.5] {
        let [low, usual, tall] = [0.0, 0.5, 1.0].map(|h| boom(h, distance));
        assert!(low < -12.0, "a brook hardly booms: {low:.1} dB");
        assert!((0.0..10.0).contains(&usual), "{usual:.1} dB");
        assert!(tall > usual + 6.0, "{usual:.1} to {tall:.1} dB");
    }
}

#[test]
fn moving_a_slider_does_not_click() {
    // Jump between five stops, always the same number of samples apart and a
    // whole number of the engine's steps, so that a click would fall on the
    // same sample every time. Then add up the sharpness of the sound, sample
    // by sample after the jump: a click stands out from the rest.
    const APART: usize = 512;
    let mut w = Waterfall::new(48_000.0, 8);
    let mut sharp = [0.0f64; APART];
    for i in 0..1000 {
        let v = (i % 5) as f32 / 4.0;
        w.set_scene(scene([v, 1.0 - v, 0.0]));
        let [l, _] = play(&mut w, APART);
        for (sum, x) in sharp.iter_mut().zip(l.windows(4)) {
            *sum += ((x[3] - 3.0 * x[2] + 3.0 * x[1] - x[0]) as f64).powi(2);
        }
    }
    let sharp = &mut sharp[..APART - 3];
    let loudest = sharp.iter().copied().fold(0.0, f64::max);
    sharp.sort_by(f64::total_cmp);
    let usual = sharp[sharp.len() / 2];
    assert!(loudest < 2.0 * usual, "{:.2} times", loudest / usual);
}

#[test]
fn fits_a_small_machine() {
    assert!(std::mem::size_of::<Waterfall>() < 200_000);
}
