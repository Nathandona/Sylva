//! Sounds cannot be checked by eye, so they are measured: how loud, how long, how bright, and
//! whether they start and end without a click. With `SYLVA_WAV=<folder>`, the ignored test also
//! writes them, a few scenes and a minute of each music, as WAV files to listen to.

use crate::mixer::{Cmd, Mixer, Play};
use crate::music::{self, Mode};
use crate::synth::{BEDS, Bank, RATE, Snd, bed, make};
use std::f32::consts::TAU;
use std::{fs, io, path::Path, sync::{Arc, OnceLock}};

/// Where the energy of a sound is, on average, in hertz.
fn brightness(samples: &[f32]) -> f32 {
    const N: usize = 2048;
    let (mut weighted, mut total) = (0.0f64, 0.0f64);
    for chunk in samples.chunks(N) {
        let mut re = [0.0f32; N];
        let mut im = [0.0f32; N];
        for (i, s) in chunk.iter().enumerate() {
            re[i] = s * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos());
        }
        // A plain fast Fourier transform, in place.
        let mut j = 0;
        for i in 1..N {
            let mut bit = N / 2;
            while j & bit != 0 {
                j ^= bit;
                bit /= 2;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= N {
            for start in (0..N).step_by(len) {
                for k in 0..len / 2 {
                    let (sin, cos) = (-TAU * k as f32 / len as f32).sin_cos();
                    let (a, b) = (start + k, start + k + len / 2);
                    let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                    (re[b], im[b]) = (re[a] - x, im[a] - y);
                    (re[a], im[a]) = (re[a] + x, im[a] + y);
                }
            }
            len *= 2;
        }
        for i in 1..N / 2 {
            let power = (re[i] * re[i] + im[i] * im[i]) as f64;
            weighted += power * (i as f64 * RATE as f64 / N as f64);
            total += power;
        }
    }
    (weighted / total.max(1e-12)) as f32
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, s| most.max(s.abs()))
}

/// Loudness as the mean power, in decibels below full scale.
fn level(samples: &[f32]) -> f32 {
    10.0 * (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).log10()
}

#[test]
fn every_sound_is_clean() {
    for &snd in Snd::ALL {
        for take in 0..snd.takes() {
            let samples = make(snd, take);
            let name = format!("{snd:?} {take}");
            let seconds = samples.len() as f32 / RATE;
            assert!((0.05..=3.7).contains(&seconds), "{name} lasts {seconds}");
            assert!(samples.iter().all(|s| s.is_finite()), "{name}");
            let loudest = peak(&samples);
            assert!((0.7..0.9).contains(&loudest), "{name} peaks at {loudest}");
            let mean = samples.iter().sum::<f32>() / samples.len() as f32;
            assert!(mean.abs() < 0.006, "{name} leans by {mean}");
            // No click: it starts and ends at rest, and ends in silence.
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.01, "{name}");
            assert!(peak(&samples[samples.len() - 32..]) < 0.08, "{name} is cut off");
            let bright = brightness(&samples);
            assert!((50.0..8000.0).contains(&bright), "{name} at {bright} Hz");
            println!("{name:<16} {seconds:4.2} s  peak {loudest:.2}  {:6.1} dB  {bright:5.0} Hz", level(&samples));
        }
    }
}

#[test]
fn each_is_where_it_should_be() {
    let at = |snd: Snd| brightness(&make(snd, 0));
    for low in [Snd::HitHeavy, Snd::HitKill, Snd::Hurt, Snd::Drum, Snd::Boom, Snd::Rumble, Snd::Slam] {
        assert!(at(low) < 900.0, "{low:?} is not deep: {}", at(low));
    }
    for high in [Snd::Frost, Snd::Shatter, Snd::Dodge, Snd::BladeFrost, Snd::Rattle] {
        assert!(at(high) > 1200.0, "{high:?} is not bright: {}", at(high));
    }
    // The ice prison has a deep ring under its cracks.
    assert!(at(Snd::StaffFrost) > 700.0, "{}", at(Snd::StaffFrost));
    // The warning is in the middle of what is heard best, apart from the thuds and the ice.
    assert!((300.0..2000.0).contains(&at(Snd::Warn)), "{}", at(Snd::Warn));
}

#[test]
fn loops_go_round_without_a_seam() {
    for which in BEDS {
        let samples = bed(which);
        assert!((6.5..7.5).contains(&(samples.len() as f32 / RATE)));
        assert!(peak(&samples) < 0.9);
        let jumps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
        let seam = (samples[0] - samples[samples.len() - 1]).abs();
        assert!(seam <= jumps, "{which:?}: {seam} over {jumps}");
    }
}

/// Two channels of sixteen bits, or one.
fn wav(file: &Path, channels: u16, samples: &[f32]) -> io::Result<()> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * channels as u32 * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    fs::write(file, out)
}

/// What the mixer gives over some seconds, with things asked of it on the way.
fn scene(bank: &Arc<OnceLock<Bank>>, seconds: f32, start: &[Cmd], mut then: Vec<(f32, Cmd)>) -> Vec<f32> {
    let mut mixer = Mixer::new(bank.clone(), 3);
    mixer.apply(Cmd::Volumes(0.8, 0.9, 0.7));
    start.iter().for_each(|cmd| mixer.apply(*cmd));
    then.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut then = then.into_iter().peekable();
    let mut out = Vec::new();
    for i in 0..(seconds * RATE) as usize {
        while let Some((_, cmd)) = then.next_if(|(at, _)| *at * RATE <= i as f32) {
            mixer.apply(cmd);
        }
        out.extend(mixer.frame());
    }
    out
}

fn play(snd: Snd, gain: f32, pan: f32) -> Cmd {
    Cmd::Play(Play { snd, take: 0, gain, pan, cutoff: 20_000.0, rate: 1.0, rank: 2 })
}

/// The loops of the land alone.
fn beds6(land: [f32; 6]) -> [f32; BEDS.len()] {
    std::array::from_fn(|i| land.get(i).copied().unwrap_or(0.0))
}

/// One loop of what is at stake or of an arena, by its place in `BEDS`.
fn only(which: usize, gain: f32) -> Cmd {
    let mut beds = [0.0; BEDS.len()];
    beds[which] = gain;
    Cmd::Beds(beds)
}

fn row(every: f32, gain: f32, sounds: &[Snd]) -> Vec<(f32, Cmd)> {
    sounds.iter().enumerate().map(|(i, snd)| (0.3 + i as f32 * every, play(*snd, gain, 0.0))).collect()
}

fn tune(mode: Mode, fight: bool, guardian: bool, title: bool) -> Cmd {
    Cmd::Music { mode, fight, guardian, title, boss: None }
}

#[test]
#[ignore = "writes files: SYLVA_WAV=<folder> cargo test -p sylva_client write_wavs -- --ignored"]
fn write_wavs() {
    use Snd::*;
    let Some(folder) = std::env::var_os("SYLVA_WAV").map(std::path::PathBuf::from) else { return };
    fs::create_dir_all(folder.join("each")).unwrap();
    for &snd in Snd::ALL {
        wav(&folder.join(format!("each/{snd:?}.wav")), 1, &make(snd, 0)).unwrap();
    }
    let bank = Arc::new(OnceLock::from(Bank::build()));
    let written = |name: &str, samples: Vec<f32>| {
        wav(&folder.join(name), 2, &samples).unwrap();
        let loudest = peak(&samples);
        assert!(loudest < 0.95, "{name} peaks at {loudest}");
        println!("{name:<22} {:5.1} s  peak {loudest:.2}  {:6.1} dB", samples.len() as f32 / 2.0 / RATE, level(&samples));
    };
    written("blows.wav", scene(&bank, 9.0, &[], row(0.8, 0.9, &[HitLight, HitLight, HitLight, HitHeavy, HitKill, Stone, Bronze, Hurt, Frost, Thorn, Bloom])));
    written("spells.wav", scene(&bank, 38.0, &[], row(3.4, 0.9, &[StaffFrost, BladeFrost, StaffThorn, BladeThorn, StaffBloom, BladeBloom, StaffEmber, BladeEmber, StaffGale, BladeGale, DiveLand])));
    written("reactions.wav", scene(&bank, 16.0, &[], row(2.0, 0.9, &[Dodge, Return, Shatter, Ignite, Firestorm, Slam, Boom, Planted])));
    // A warning from the left, then from the right, then each omen of the canyon.
    let mut warnings = vec![(0.5, play(Warn, 0.8, -1.0)), (2.0, play(Warn, 0.8, 1.0))];
    warnings.extend(row(1.6, 0.6, &[Telegraph, Rattle, Rumble, Whirl, Clack, Fuse]).into_iter().map(|(at, cmd)| (at + 3.5, cmd)));
    // Then the signs: sweep, held until its blow, two and the second, ring. Then an arena.
    warnings.extend([(14.0, play(Sweep, 0.75, 0.0)), (17.4, play(Delayed, 0.85, 0.0)), (19.0, play(Combo, 0.75, 0.0)), (19.75, play(ComboNext, 0.75, 0.0)), (21.5, play(Ring, 0.75, 0.0))]);
    let grains = (0..6).map(|i| 16.0 + i as f32 * 0.22);
    warnings.extend(grains.map(|at| (at, Cmd::Play(Play { snd: Hold, take: 0, gain: 0.6, pan: 0.0, cutoff: 20_000.0, rate: 1.0 + 0.3 * (at - 16.0) / 1.4, rank: 3 }))));
    warnings.extend([(23.5, play(Turned, 0.9, 0.0)), (27.0, play(RootsRise, 0.9, 0.0)), (30.0, only(7, 0.9)), (33.5, only(7, 0.0)), (34.0, play(TideComes, 0.8, 0.0)), (36.5, only(8, 1.0)), (39.5, only(8, 0.0))]);
    written("warnings.wav", scene(&bank, 41.0, &[], warnings));
    let mut risk: Vec<(f32, Cmd)> = (0..4).map(|i| (0.3 + i as f32 * 0.3, play(Gulp, 0.6, 0.0))).collect();
    risk.push((1.5, play(Healed, 0.7, 0.0)));
    risk.extend((0..2).map(|i| (4.0 + i as f32 * 0.3, play(Gulp, 0.6, 0.0))));
    risk.extend([(4.55, play(Hurt, 0.9, 0.0)), (4.6, play(Spill, 0.7, 0.0)), (6.0, play(Empty, 0.6, 0.0)), (7.5, play(Rested, 0.8, 0.0)), (12.0, play(Death, 0.8, 0.0)), (15.0, only(6, 0.4)), (18.0, only(6, 1.0)), (22.0, play(Taken, 0.8, 0.0)), (22.0, only(6, 0.0)), (25.0, play(Revived, 0.8, 0.0))]);
    written("risk.wav", scene(&bank, 28.0, &[], risk));
    written("moving.wav", scene(&bank, 12.0, &[], row(0.45, 0.4, &[Grass, Grass, Grass, Grass, Gravel, Gravel, Gravel, Sand, Sand, Sand, Splash, Splash, Jump, Land, Roll, Swing, Bolt, Heave, Tick, Tick, Tok, Page, Refused])));
    written("places.wav", scene(&bank, 22.0, &[], row(2.4, 0.8, &[Chest, Lantern, Pick, Reached, Solved, Travel, Death, Arrive, Wipe])));
    // The loops, in the order of `BEDS`: wind, heights, leaves, water, rain, crickets.
    for (name, beds) in [("forest-day", beds6([0.35, 0.0, 0.75, 0.6, 0.0, 0.0])), ("forest-night", beds6([0.35, 0.0, 0.5, 0.0, 0.0, 1.0])), ("forest-rain", beds6([0.65, 0.0, 0.7, 0.0, 1.0, 0.0])), ("cloud-sea", beds6([0.3, 0.85, 0.0, 0.0, 0.0, 0.0])), ("canyon", beds6([0.8, 0.2, 0.0, 0.0, 0.0, 0.0])), ("hollow", std::array::from_fn(|i| [0.18, 0.0, 0.2].get(i).copied().unwrap_or(if i == 10 { 1.0 } else { 0.0 })))] {
        written(&format!("land-{name}.wav"), scene(&bank, 16.0, &[Cmd::Beds(beds)], Vec::new()));
    }
    for (name, mode) in [("forest", music::YU), ("cloud-sea", music::ZHI), ("canyon", music::SHANG), ("hollow", music::JUE), ("other", music::GONG)] {
        written(&format!("music-{name}.wav"), scene(&bank, 60.0, &[tune(mode, false, false, false)], Vec::new()));
    }
    written("music-title.wav", scene(&bank, 60.0, &[tune(music::YU, false, false, true)], Vec::new()));
    let fight = [vec![(20.0, tune(music::YU, true, true, false)), (45.0, tune(music::YU, false, false, false))], row(1.3, 0.8, &[Swing, HitLight, Warn, HitHeavy, Swing, HitKill, Dodge, HitLight]).into_iter().map(|(at, cmd)| (at + 10.0, cmd)).collect()].concat();
    written("music-fight.wav", scene(&bank, 60.0, &[tune(music::YU, true, false, false), Cmd::Beds(beds6([0.35, 0.0, 0.75, 0.0, 0.0, 0.0]))], fight));
    let garden = |layer: u8| Cmd::Music { mode: music::YU, fight: true, guardian: true, title: false, boss: Some(layer) };
    written("music-garden.wav", scene(&bank, 60.0, &[garden(1)], vec![(20.0, garden(2)), (40.0, garden(3))]));
}
