//! Every sound of the game, made in code at start-up: no file is loaded. Plucked strings, wood,
//! metal, skin and filtered noise, in small mono buffers that `mixer.rs` plays. No Bevy here.

use std::f32::consts::{PI, TAU};

/// Samples per second of every buffer. Enough for bells and ice, at two thirds of the memory.
pub const RATE: f32 = 32_000.0;
/// Loudest sample of a finished buffer.
const PEAK: f32 = 0.8;
/// Seconds over which the end of a buffer goes to silence, and the start comes out of it.
const FADE_OUT: f32 = 0.02;
const FADE_IN: f32 = 0.0015;
/// Seconds over which the end of a loop flows into its start.
const SEAM: f32 = 0.6;
/// Looped sounds of the place are this long, in seconds.
const BED: f32 = 7.0;

macro_rules! sounds {
    ($($name:ident: $takes:expr,)*) => {
        /// One thing that can be heard. Those that come often have several takes.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Snd { $($name,)* }

        impl Snd {
            pub const ALL: &[Snd] = &[$(Snd::$name,)*];

            pub fn takes(self) -> u32 {
                match self { $(Snd::$name => $takes,)* }
            }
        }
    };
}

sounds! {
    // Blows: on wood, on stone or bronze, and on a hero.
    HitLight: 3, HitHeavy: 3, HitKill: 2, Stone: 2, Bronze: 1, Hurt: 2,
    // One for each seed, told apart by ear.
    Frost: 2, Thorn: 2, Bloom: 1, Ember: 2, Gale: 2,
    // The ten spells: each seed with the staff, then with daggers, and the wind of a dive.
    StaffFrost: 1, StaffThorn: 1, StaffBloom: 1, StaffEmber: 1, StaffGale: 1,
    BladeFrost: 1, BladeThorn: 1, BladeBloom: 1, BladeEmber: 1, BladeGale: 1, DiveLand: 1,
    // The knight: the five spells of the shield, a blow that meets it, one turned back at the
    // last moment, and a guard that gives way.
    // The spells that are learnt: petals that take wing, a flower that lulls, ground that catches
    // and a rock on its way down.
    Petals: 1, Lull: 1, Cinders: 1, Meteor: 1, Hail: 1, Double: 1, Bark: 1, Grasp: 1,
    // Gale's two, the blade of the Storm, and a combination found.
    Step: 1, Spout: 1, Blade: 1, Found: 1,
    KnightFrost: 1, KnightThorn: 1, KnightBloom: 1, KnightEmber: 1, KnightGale: 1, Block: 2, Parry: 1, GuardBreak: 1,
    // Those of the red canyon: the late sting, the ground that breaks, the whirl, pincers and jaws.
    Rattle: 1, Rumble: 1, Whirl: 1, Clack: 1,
    // The title screen, the way in and out of a world, and a hero who falls and comes back.
    Wipe: 1, Enter: 1, Death: 1, Arrive: 1,
    // What an enemy's blow asks, one sound for each sign. The held one is made of grains that go
    // on until the blow, then lands.
    Sweep: 1, Hold: 1, Delayed: 1, Combo: 1, ComboNext: 1, Ring: 1,
    // A guardian that changes, the walls it raises, and the clouds that close in.
    Turned: 1, RootsRise: 1, TideComes: 1,
    // The great shears of the Gardener, closing; its raked gravel thrown up, its mask cracking,
    // and the old wood of it giving as it moves.
    Shears: 1, Scree: 2, Crack: 1, Groan: 2,
    // What is at stake: the flask, rest, help, and the light where one fell.
    Gulp: 3, Healed: 1, Empty: 1, Spill: 1, Rested: 1, Revived: 1, Taken: 1,
    // The hands of fighters.
    Swing: 3, Bolt: 2, Heave: 1, Fizzle: 1,
    // What matters most to hear.
    Dodge: 1, Return: 1, Warn: 1, Telegraph: 2, Fuse: 1,
    // Reactions and blasts.
    Shatter: 1, Ignite: 1, Firestorm: 1, Slam: 1, Boom: 2,
    // Moving about.
    Grass: 4, Gravel: 4, Sand: 4, Splash: 3, Jump: 1, Land: 2, Roll: 2,
    // Crossing the world: the leaf that opens, rising air, a hand on rock.
    Unfurl: 1, Updraft: 1, Grip: 3,
    // Finds and places.
    Chest: 1, Lantern: 1, Pick: 1, Planted: 1, Reached: 1, Solved: 1, Fell: 1, Travel: 1,
    // The named items of the great places: a sting, a shell that shuts, a light left and its
    // burst, a heavy landing, a lily pad and the lamp finding something.
    Sting: 1, Shell: 1, Wisp: 1, WispOut: 1, Ram: 1, Lily: 3, Glint: 1,
    // Boards.
    Tick: 1, Tok: 1, Page: 1, Refused: 1,
    // Instruments of the music. See `music.rs`.
    Qin0: 1, Qin1: 1, Qin2: 1, Xiao0: 1, Xiao1: 1, Drum: 2, Rim: 2,
    // Those of the mushroom hollow: a sac that swells and one that bursts, a cap that creaks open,
    // the glassy notes of the lure, and great soft wings.
    Swell: 1, Puff: 2, Creak: 1, Lure: 1, Flutter: 1,
    // A temple: a stone wheel that grinds round, and the water that follows it.
    Wheel: 1, Tide: 1,
    // A soft cap of the giant mushroom that gives way and throws.
    Spring: 2,
    // The beast of the tracks: its slow breath, the grunt before it looks, the heave as it gets
    // up, its heavy feet and a long sigh.
    BeastBreath: 2, BeastStirs: 1, BeastRises: 1, BeastStep: 3, BeastSigh: 1,
    // The cursed shrine: a bowl that takes its curse, ground that splits, a round won, the shrine
    // that goes dark and the one that wakes.
    Cursed: 1, Split: 2, Hushed: 1, Snuffed: 1, Wakes: 1,
}

/// Loops of the place, which are always playing, more or less loudly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bed {
    Wind,
    /// High wind above the clouds, and in gusts where a gale grows.
    Heights,
    Leaves,
    Water,
    Rain,
    Crickets,
    /// The light where a hero fell, when it is near.
    Light,
    /// Walls of roots that go round.
    Roots,
    /// The clouds, while they hurt.
    Storm,
    /// The air past one who glides, louder the faster.
    Glide,
    /// Water that falls drop by drop in the mushroom hollow, and rings.
    Drips,
}

pub const BEDS: [Bed; 11] = [Bed::Wind, Bed::Heights, Bed::Leaves, Bed::Water, Bed::Rain, Bed::Crickets, Bed::Light, Bed::Roots, Bed::Storm, Bed::Glide, Bed::Drips];

/// Note, as a MIDI number, of each plucked and blown buffer.
pub const QIN: [(Snd, f32); 3] = [(Snd::Qin0, 38.0), (Snd::Qin1, 50.0), (Snd::Qin2, 62.0)];
pub const XIAO: [(Snd, f32); 2] = [(Snd::Xiao0, 62.0), (Snd::Xiao1, 74.0)];

pub fn hertz(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// Random numbers that are the same every time.
#[derive(Clone, Copy)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// A sound being built, of a set length.
struct Wave {
    samples: Vec<f32>,
    dice: Dice,
}

/// How loud a layer is over its life: a soft rise, then an exponential fall.
#[derive(Clone, Copy)]
struct Env {
    /// Seconds before the layer starts.
    at: f32,
    attack: f32,
    /// Seconds in which the level falls to a third.
    decay: f32,
}

impl Env {
    fn level(self, t: f32) -> f32 {
        let t = t - self.at;
        if t <= 0.0 {
            0.0
        } else if t < self.attack {
            0.5 - 0.5 * (PI * t / self.attack).cos()
        } else {
            (-(t - self.attack) / self.decay).exp()
        }
    }
}

fn env(at: f32, attack: f32, decay: f32) -> Env {
    Env { at, attack, decay }
}

/// The three outputs of a filter that can be swept while it runs, up to high pitches without
/// running away (the trapezoidal state variable filter).
#[derive(Default, Clone, Copy)]
struct Svf {
    one: f32,
    two: f32,
}

impl Svf {
    /// Low, band and high. `ring` goes from 0, very sharp, to 1, hardly at all.
    fn step(&mut self, input: f32, cutoff: f32, ring: f32) -> (f32, f32, f32) {
        let g = (PI * (cutoff / RATE).min(0.45)).tan();
        let damps = ring * 2.0;
        let a = 1.0 / (1.0 + g * (g + damps));
        let rest = input - self.two;
        let band = a * self.one + g * a * rest;
        let low = self.two + g * band;
        (self.one, self.two) = (2.0 * band - self.one, 2.0 * low - self.two);
        (low, band, input - damps * band - low)
    }
}

#[derive(Clone, Copy)]
enum Pass {
    Low,
    Band,
    High,
}

impl Wave {
    fn new(seconds: f32, seed: u32) -> Self {
        Self { samples: vec![0.0; (seconds * RATE) as usize], dice: Dice::new(seed) }
    }

    fn noise(&mut self) -> f32 {
        self.dice.next() * 2.0 - 1.0
    }

    /// Noise through a filter that slides from one cutoff to another over the sound.
    fn hiss(&mut self, pass: Pass, from: f32, to: f32, ring: f32, shape: Env, gain: f32) {
        let mut filter = Svf::default();
        let long = self.samples.len() as f32;
        for i in 0..self.samples.len() {
            let cutoff = from * (to / from).powf(i as f32 / long);
            let noise = self.noise();
            let (low, band, high) = filter.step(noise, cutoff, ring);
            let out = match pass {
                Pass::Low => low,
                Pass::Band => band * ring.max(0.15) * 2.0,
                Pass::High => high,
            };
            self.samples[i] += out * gain * shape.level(i as f32 / RATE);
        }
    }

    /// A sine that slides from one pitch to another, in `glides` seconds.
    fn tone(&mut self, from: f32, to: f32, glides: f32, shape: Env, gain: f32) {
        let mut phase = 0.0;
        for i in 0..self.samples.len() {
            let t = i as f32 / RATE;
            let pitch = to + (from - to) * (-(t - shape.at).max(0.0) / glides.max(0.001)).exp();
            phase = (phase + pitch / RATE).fract();
            self.samples[i] += (TAU * phase).sin() * gain * shape.level(t);
        }
    }

    /// Something struck: it rings at several pitches of its own, the high ones dying first.
    fn modes(&mut self, pitch: f32, parts: &[(f32, f32, f32)], shape: Env) {
        for &(ratio, gain, decay) in parts {
            if pitch * ratio < RATE * 0.45 {
                let pitch = pitch * ratio * self.dice.between(0.997, 1.003);
                self.tone(pitch, pitch, 0.01, Env { decay: shape.decay * decay, ..shape }, gain);
            }
        }
    }

    /// A plucked string (Karplus and Strong): a burst of noise that goes round a delay, a little
    /// duller and softer each time.
    fn pluck(&mut self, pitch: f32, at: f32, bright: f32, lasts: f32, gain: f32) {
        // The average of two samples delays by half of one, and the rest is made up exactly.
        let delay = RATE / pitch - 0.5;
        let whole = delay as usize;
        let part = delay - whole as f32;
        let mut string = vec![0.0f32; whole + 2];
        let mut soft = 0.0;
        for sample in string.iter_mut() {
            soft += (self.noise() - soft) * bright;
            *sample = soft;
        }
        let mean = string.iter().sum::<f32>() / string.len() as f32;
        string.iter_mut().for_each(|sample| *sample -= mean);
        // What is left of the loudness after each turn, for it to fall to a third in `lasts`.
        let keeps = (-1.0 / (pitch * lasts)).exp();
        let n = string.len();
        let start = (at * RATE) as usize;
        let mut write = 0;
        let mut last = 0.0;
        for i in start..self.samples.len() {
            let read = (write + n - whole) % n;
            let before = (read + n - 1) % n;
            let now = string[read] * (1.0 - part) + string[before] * part;
            let out = (now + last) * 0.5 * keeps;
            last = now;
            string[write] = out;
            write = (write + 1) % n;
            let ramp = ((i - start) as f32 / (0.004 * RATE)).min(1.0);
            self.samples[i] += out * gain * ramp;
        }
    }

    /// Small dry clicks scattered in time: fire, leaves, gravel.
    fn crackle(&mut self, often: f32, low: f32, high: f32, shape: Env, gain: f32) {
        let mut at = shape.at;
        let long = self.samples.len() as f32 / RATE;
        loop {
            at += -(1.0 - self.dice.next()).ln() / often;
            let level = shape.level(at);
            if at >= long || at > shape.at + shape.attack && level < 0.02 {
                break;
            }
            let pitch = self.dice.between(low, high);
            let loud = self.dice.between(0.2, 1.0).powi(2);
            let start = (at * RATE) as usize;
            let mut filter = Svf::default();
            for i in 0..(0.012 * RATE) as usize {
                let Some(sample) = self.samples.get_mut(start + i) else { break };
                let hit = if i < 24 { self.dice.next() * 2.0 - 1.0 } else { 0.0 };
                let (_, band, _) = filter.step(hit, pitch, 0.18);
                *sample += band * loud * level * gain;
            }
        }
    }

    /// Takes out what is below hearing, which would push the speaker to one side.
    fn steady(&mut self) {
        let keeps = 1.0 - TAU * 30.0 / RATE;
        // Twice through: the slow tail of a strong blow needs it.
        for _ in 0..2 {
            let (mut before, mut out) = (0.0, 0.0);
            for sample in &mut self.samples {
                out = *sample - before + keeps * out;
                before = *sample;
                *sample = out;
            }
        }
    }

    fn level(&mut self, peak: f32) {
        let loudest = self.samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
        if loudest > 0.0 {
            self.samples.iter_mut().for_each(|s| *s *= peak / loudest);
        }
    }

    /// Ready to be played once.
    fn done(mut self) -> Vec<f32> {
        self.steady();
        let n = self.samples.len();
        let (rise, fall) = ((FADE_IN * RATE) as usize, (FADE_OUT * RATE) as usize);
        for i in 0..rise.min(n) {
            self.samples[i] *= i as f32 / rise as f32;
        }
        for i in 0..fall.min(n) {
            self.samples[n - 1 - i] *= i as f32 / fall as f32;
        }
        self.level(PEAK);
        self.samples
    }

    /// Ready to go round and round: the end flows into the start.
    fn looped(mut self) -> Vec<f32> {
        self.steady();
        let seam = (SEAM * RATE) as usize;
        let n = self.samples.len() - seam;
        for i in 0..seam {
            // Equal power, as the two are unrelated noises.
            let (rise, fall) = (PI / 2.0 * i as f32 / seam as f32).sin_cos();
            self.samples[i] = self.samples[i] * rise + self.samples[n + i] * fall;
        }
        self.samples.truncate(n);
        self.level(PEAK);
        self.samples
    }
}

/// Ratios of the partials of what is struck: ratio, loudness, share of the decay.
const WOOD: [(f32, f32, f32); 3] = [(1.0, 1.0, 1.0), (2.57, 0.45, 0.55), (4.2, 0.2, 0.35)];
const BELL: [(f32, f32, f32); 6] = [(0.5, 0.35, 1.3), (1.0, 1.0, 1.0), (1.19, 0.5, 0.8), (1.5, 0.3, 0.7), (2.0, 0.45, 0.6), (2.67, 0.2, 0.4)];
const CHIME: [(f32, f32, f32); 3] = [(1.0, 1.0, 1.0), (2.76, 0.35, 0.45), (5.4, 0.12, 0.2)];
const STRUCK_STONE: [(f32, f32, f32); 4] = [(1.0, 1.0, 1.0), (1.47, 0.7, 0.8), (2.09, 0.5, 0.6), (3.3, 0.3, 0.4)];

/// A blow: the thud of the weight, the knock of what was hit, and the slap of the edge.
fn blow(w: &mut Wave, thud: f32, knock: f32, weight: f32) {
    w.tone(thud * 2.2, thud, 0.018, env(0.0, 0.003, 0.03 + weight * 0.06), 0.7 + weight * 0.5);
    w.modes(knock, &WOOD, env(0.0, 0.002, 0.018 + weight * 0.022));
    w.hiss(Pass::Band, 2200.0, 700.0, 0.6, env(0.0, 0.002, 0.014 + weight * 0.018), 0.55);
    w.hiss(Pass::Low, 900.0, 250.0, 0.8, env(0.004, 0.006, 0.04 + weight * 0.08), 0.5 * weight + 0.1);
}

/// Builds one take of one sound.
pub fn make(snd: Snd, take: u32) -> Vec<f32> {
    let seed = snd as u32 * 31 + take + 1;
    let wave = |seconds: f32| Wave::new(seconds, seed);
    let mut dice = Dice::new(seed + 977);
    let mut vary = |v: f32| v * dice.between(0.9, 1.1);
    let w = match snd {
        Snd::HitLight => {
            let mut w = wave(0.22);
            blow(&mut w, vary(120.0), vary(420.0), 0.15);
            w
        }
        Snd::HitHeavy => {
            let mut w = wave(0.45);
            blow(&mut w, vary(72.0), vary(230.0), 0.8);
            w.crackle(160.0, 600.0, 2200.0, env(0.01, 0.005, 0.06), 0.35);
            w
        }
        Snd::HitKill => {
            let mut w = wave(0.9);
            blow(&mut w, vary(56.0), vary(170.0), 1.0);
            // It comes apart: splinters, and a last low breath.
            w.crackle(120.0, 350.0, 2600.0, env(0.05, 0.02, 0.2), 0.6);
            w.tone(150.0, 62.0, 0.2, env(0.04, 0.05, 0.22), 0.45);
            w.modes(vary(130.0), &WOOD, env(0.09, 0.004, 0.09));
            w
        }
        Snd::Stone => {
            let mut w = wave(0.3);
            w.modes(vary(520.0), &STRUCK_STONE, env(0.0, 0.002, 0.03));
            w.hiss(Pass::Band, 1600.0, 900.0, 0.5, env(0.0, 0.002, 0.03), 0.6);
            w
        }
        Snd::Bronze => {
            let mut w = wave(1.4);
            w.modes(311.0, &BELL, env(0.0, 0.004, 0.3));
            w
        }
        Snd::Hurt => {
            let mut w = wave(0.55);
            w.tone(vary(170.0), 55.0, 0.04, env(0.0, 0.004, 0.11), 1.0);
            w.hiss(Pass::Low, 700.0, 180.0, 0.7, env(0.0, 0.005, 0.1), 1.2);
            w.hiss(Pass::Band, vary(1300.0), 500.0, 0.5, env(0.008, 0.006, 0.05), 0.35);
            w
        }
        Snd::Frost => {
            let mut w = wave(0.8);
            for i in 0..5 {
                let at = i as f32 * vary(0.035);
                w.modes(vary(1900.0 + i as f32 * 420.0), &CHIME, env(at, 0.002, 0.09));
            }
            w.crackle(90.0, 3500.0, 7000.0, env(0.0, 0.01, 0.12), 0.4);
            w.hiss(Pass::High, 5200.0, 7000.0, 0.8, env(0.0, 0.03, 0.14), 0.12);
            w
        }
        Snd::Thorn => {
            let mut w = wave(0.45);
            for i in 0..3 {
                let at = i as f32 * vary(0.055);
                w.modes(vary(640.0 - i as f32 * 90.0), &WOOD, env(at, 0.001, 0.014));
                w.hiss(Pass::Band, vary(2600.0), 1800.0, 0.35, env(at, 0.001, 0.008), 0.6);
            }
            w.crackle(70.0, 900.0, 2400.0, env(0.1, 0.02, 0.07), 0.3);
            w
        }
        Snd::Bloom => {
            let mut w = wave(1.6);
            // A fifth that rises, round and warm.
            for (at, note) in [(0.0, 69.0), (0.11, 76.0), (0.22, 81.0)] {
                w.modes(hertz(note), &[(1.0, 1.0, 1.0), (2.0, 0.18, 0.6), (3.0, 0.06, 0.3)], env(at, 0.035, 0.32));
            }
            w.hiss(Pass::Band, 1400.0, 2600.0, 0.5, env(0.0, 0.2, 0.2), 0.08);
            w
        }
        Snd::Ember => {
            let mut w = wave(0.8);
            w.hiss(Pass::Low, vary(350.0), 1400.0, 0.7, env(0.0, 0.04, 0.14), 1.3);
            w.tone(vary(130.0), 60.0, 0.1, env(0.0, 0.02, 0.12), 0.5);
            w.crackle(130.0, 900.0, 4200.0, env(0.02, 0.05, 0.22), 0.9);
            w
        }
        Snd::Gale => {
            let mut w = wave(0.8);
            w.hiss(Pass::Band, vary(420.0), 2600.0, 0.22, env(0.0, 0.18, 0.13), 1.0);
            w.hiss(Pass::Band, vary(900.0), 3400.0, 0.12, env(0.06, 0.15, 0.1), 0.45);
            w
        }
        Snd::Swing => {
            let mut w = wave(0.26);
            w.hiss(Pass::Band, vary(500.0), vary(1900.0), 0.45, env(0.0, 0.07, 0.04), 1.0);
            w
        }
        Snd::Bolt => {
            let mut w = wave(0.5);
            w.pluck(vary(392.0), 0.0, 0.35, 0.12, 0.7);
            w.tone(vary(520.0), 880.0, 0.08, env(0.0, 0.02, 0.1), 0.25);
            w.hiss(Pass::Band, 900.0, 2800.0, 0.4, env(0.0, 0.03, 0.06), 0.35);
            w
        }
        Snd::Heave => {
            let mut w = wave(0.6);
            w.hiss(Pass::Low, 200.0, 900.0, 0.6, env(0.0, 0.2, 0.1), 1.0);
            w.tone(70.0, 110.0, 0.2, env(0.0, 0.18, 0.12), 0.5);
            w
        }
        Snd::Fizzle => {
            let mut w = wave(0.25);
            w.hiss(Pass::Band, 1800.0, 500.0, 0.6, env(0.0, 0.008, 0.045), 1.0);
            w
        }
        Snd::Dodge => {
            // A breath drawn in, then a clear bell: time was beaten.
            let mut w = wave(1.3);
            w.hiss(Pass::Band, 700.0, 5200.0, 0.25, env(0.0, 0.09, 0.05), 0.7);
            w.modes(hertz(93.0), &CHIME, env(0.07, 0.004, 0.28));
            w.modes(hertz(100.0), &CHIME, env(0.12, 0.004, 0.22));
            w.tone(196.0, 98.0, 0.1, env(0.05, 0.01, 0.12), 0.6);
            w
        }
        Snd::Return => {
            let mut w = wave(0.7);
            w.modes(hertz(81.0), &STRUCK_STONE, env(0.0, 0.002, 0.14));
            w.hiss(Pass::Band, 2400.0, 5000.0, 0.2, env(0.0, 0.01, 0.07), 0.4);
            w.tone(880.0, 1760.0, 0.12, env(0.02, 0.02, 0.1), 0.25);
            w
        }
        Snd::Warn => {
            // Two knocks on a wood block, the second higher, as before a stroke at the opera,
            // over a low swell that says something is coming.
            let mut w = wave(0.55);
            for (at, pitch) in [(0.0, 640.0), (0.13, 860.0)] {
                w.modes(pitch, &WOOD, env(at, 0.002, 0.038));
                w.hiss(Pass::Band, pitch * 2.0, pitch * 2.0, 0.2, env(at, 0.001, 0.008), 0.3);
            }
            w.tone(92.0, 138.0, 0.2, env(0.0, 0.14, 0.11), 0.4);
            w
        }
        Snd::Telegraph => {
            // Wood that bends before it strikes.
            let mut w = wave(0.45);
            w.hiss(Pass::Band, vary(240.0), vary(520.0), 0.12, env(0.0, 0.16, 0.08), 0.8);
            w.crackle(55.0, 380.0, 900.0, env(0.0, 0.15, 0.1), 0.55);
            w
        }
        Snd::Fuse => {
            let mut w = wave(0.9);
            w.hiss(Pass::Band, 1500.0, 4200.0, 0.3, env(0.0, 0.5, 0.12), 0.7);
            w.crackle(70.0, 1800.0, 5000.0, env(0.0, 0.4, 0.2), 0.6);
            w
        }
        Snd::Shatter => {
            let mut w = wave(1.1);
            w.hiss(Pass::High, 3000.0, 4500.0, 0.8, env(0.0, 0.002, 0.05), 0.6);
            for i in 0..11 {
                let at = i as f32 * 0.014 + vary(0.012);
                w.modes(vary(2600.0 + (i * 4 % 11) as f32 * 330.0), &CHIME, env(at, 0.001, 0.06));
            }
            w.tone(160.0, 70.0, 0.05, env(0.0, 0.003, 0.08), 0.9);
            w
        }
        Snd::Ignite => {
            let mut w = wave(1.0);
            w.hiss(Pass::Low, 300.0, 2600.0, 0.6, env(0.0, 0.09, 0.2), 1.3);
            w.tone(110.0, 52.0, 0.15, env(0.0, 0.03, 0.18), 0.7);
            w.crackle(150.0, 800.0, 3800.0, env(0.05, 0.05, 0.28), 0.8);
            w
        }
        Snd::Firestorm => {
            let mut w = wave(2.2);
            w.hiss(Pass::Low, 250.0, 1700.0, 0.5, env(0.0, 0.3, 0.55), 1.3);
            w.hiss(Pass::Band, 500.0, 2200.0, 0.2, env(0.1, 0.4, 0.45), 0.5);
            w.crackle(110.0, 700.0, 3600.0, env(0.05, 0.2, 0.7), 0.8);
            w
        }
        Snd::Slam => {
            let mut w = wave(0.9);
            w.tone(150.0, 42.0, 0.05, env(0.0, 0.004, 0.2), 1.3);
            w.hiss(Pass::Low, 600.0, 150.0, 0.7, env(0.0, 0.006, 0.17), 1.0);
            w.modes(190.0, &STRUCK_STONE, env(0.0, 0.002, 0.07));
            w.crackle(120.0, 400.0, 1600.0, env(0.04, 0.02, 0.18), 0.5);
            w
        }
        Snd::Boom => {
            let mut w = wave(1.0);
            w.tone(vary(120.0), 40.0, 0.08, env(0.0, 0.008, 0.2), 1.2);
            w.hiss(Pass::Low, vary(1500.0), 160.0, 0.7, env(0.0, 0.008, 0.2), 1.3);
            w.crackle(90.0, 600.0, 2800.0, env(0.03, 0.02, 0.22), 0.5);
            w
        }
        Snd::Grass => {
            let mut w = wave(0.16);
            w.hiss(Pass::Band, vary(2100.0), 1200.0, 0.8, env(0.0, 0.02, 0.028), 0.6);
            w.crackle(220.0, 1500.0, 4200.0, env(0.0, 0.015, 0.03), 0.6);
            w.tone(vary(110.0), 60.0, 0.02, env(0.0, 0.006, 0.02), 0.5);
            w
        }
        Snd::Gravel => {
            let mut w = wave(0.14);
            w.modes(vary(320.0), &STRUCK_STONE, env(0.0, 0.003, 0.012));
            w.hiss(Pass::Band, vary(1500.0), 900.0, 0.7, env(0.0, 0.004, 0.018), 0.7);
            w.crackle(120.0, 1200.0, 3000.0, env(0.01, 0.01, 0.025), 0.35);
            w
        }
        Snd::Sand => {
            let mut w = wave(0.18);
            w.hiss(Pass::Low, vary(2600.0), 1100.0, 0.9, env(0.0, 0.03, 0.035), 0.9);
            w.crackle(260.0, 2000.0, 5000.0, env(0.0, 0.02, 0.03), 0.3);
            w
        }
        Snd::Splash => {
            let mut w = wave(0.35);
            w.hiss(Pass::Band, vary(900.0), 2600.0, 0.7, env(0.0, 0.015, 0.07), 1.0);
            w.tone(vary(300.0), vary(720.0), 0.06, env(0.02, 0.01, 0.035), 0.35);
            w
        }
        Snd::Jump => {
            let mut w = wave(0.25);
            w.hiss(Pass::Band, 500.0, 1300.0, 0.7, env(0.0, 0.05, 0.04), 1.0);
            w
        }
        Snd::Land => {
            let mut w = wave(0.3);
            w.tone(vary(105.0), 52.0, 0.03, env(0.0, 0.005, 0.05), 1.0);
            w.hiss(Pass::Low, vary(1100.0), 300.0, 0.8, env(0.0, 0.008, 0.05), 0.9);
            w
        }
        Snd::Roll => {
            let mut w = wave(0.5);
            w.hiss(Pass::Band, vary(350.0), 1100.0, 0.6, env(0.0, 0.13, 0.08), 0.9);
            w.hiss(Pass::Low, 500.0, 300.0, 0.8, env(0.18, 0.05, 0.06), 0.8);
            w
        }
        // Two broad leaves that snap taut.
        Snd::Unfurl => {
            let mut w = wave(0.5);
            w.hiss(Pass::Band, 600.0, 2200.0, 0.7, env(0.0, 0.07, 0.07), 0.9);
            w.hiss(Pass::Low, 900.0, 250.0, 0.8, env(0.13, 0.006, 0.05), 0.9);
            w.crackle(90.0, 1500.0, 3800.0, env(0.05, 0.05, 0.08), 0.3);
            w
        }
        // A long swell that climbs.
        Snd::Updraft => {
            let mut w = wave(1.5);
            w.hiss(Pass::Band, 300.0, 1500.0, 0.3, env(0.0, 0.5, 0.3), 1.0);
            w.modes(hertz(81.0), &CHIME, env(0.25, 0.1, 0.3));
            w
        }
        // Grit under fingers.
        Snd::Grip => {
            let mut w = wave(0.22);
            w.tone(vary(170.0), 90.0, 0.02, env(0.0, 0.003, 0.025), 0.6);
            w.crackle(260.0, 700.0, 2600.0, env(0.0, 0.004, 0.04), 0.8);
            w
        }
        Snd::Chest => {
            let mut w = wave(1.6);
            w.modes(180.0, &WOOD, env(0.0, 0.003, 0.06));
            w.crackle(45.0, 500.0, 1100.0, env(0.05, 0.1, 0.12), 0.35);
            for (i, note) in [74.0, 79.0, 81.0, 86.0].into_iter().enumerate() {
                w.pluck(hertz(note), 0.22 + i as f32 * 0.085, 0.5, 0.35, 0.3);
            }
            w
        }
        // In through a great nose, and out again, lower: heard before it is seen.
        Snd::BeastBreath => {
            let mut w = wave(3.6);
            w.hiss(Pass::Band, 190.0, 420.0, 0.6, env(0.0, 0.9, 0.3), 0.5);
            w.hiss(Pass::Band, 330.0, 130.0, 0.6, env(1.75, 0.25, 0.55), 0.9);
            w.tone(vary(62.0), vary(46.0), 1.0, env(1.75, 0.3, 0.55), 0.45);
            w
        }
        // Two notes that rise, as a question: it is about to look.
        Snd::BeastStirs => {
            let mut w = wave(1.4);
            w.tone(78.0, 112.0, 0.12, env(0.0, 0.03, 0.14), 0.9);
            w.tone(156.0, 224.0, 0.12, env(0.0, 0.03, 0.12), 0.35);
            w.tone(110.0, 196.0, 0.22, env(0.42, 0.05, 0.28), 1.0);
            w.tone(220.0, 392.0, 0.22, env(0.42, 0.05, 0.24), 0.45);
            w.pluck(hertz(74.0), 0.42, 0.45, 0.5, 0.3);
            w.pluck(hertz(81.0), 0.55, 0.45, 0.5, 0.3);
            w
        }
        Snd::BeastRises => {
            let mut w = wave(1.3);
            w.tone(130.0, 62.0, 0.4, env(0.0, 0.05, 0.3), 1.0);
            w.tone(262.0, 124.0, 0.4, env(0.0, 0.05, 0.24), 0.4);
            w.crackle(70.0, 300.0, 1500.0, env(0.15, 0.1, 0.25), 0.4);
            w.hiss(Pass::Low, 500.0, 180.0, 0.8, env(0.3, 0.15, 0.3), 0.5);
            w
        }
        Snd::BeastStep => {
            let mut w = wave(0.5);
            w.tone(vary(68.0), 40.0, 0.04, env(0.0, 0.004, 0.1), 1.0);
            w.hiss(Pass::Low, vary(700.0), 180.0, 0.8, env(0.0, 0.004, 0.07), 0.6);
            w.crackle(90.0, 700.0, 2400.0, env(0.01, 0.005, 0.07), 0.2);
            w
        }
        Snd::BeastSigh => {
            let mut w = wave(2.0);
            w.hiss(Pass::Band, 520.0, 150.0, 0.6, env(0.0, 0.2, 0.45), 0.9);
            w.tone(104.0, 58.0, 0.8, env(0.0, 0.15, 0.45), 0.6);
            w
        }
        // A skin stretched tight that gives way and comes back: a rising twang and a soft puff.
        Snd::Spring => {
            let mut w = wave(0.75);
            w.tone(vary(75.0), vary(300.0), 0.1, env(0.0, 0.006, 0.13), 1.0);
            w.tone(vary(160.0), vary(620.0), 0.14, env(0.03, 0.012, 0.11), 0.35);
            w.hiss(Pass::Band, 400.0, 1700.0, 0.7, env(0.0, 0.06, 0.09), 0.45);
            w.modes(vary(210.0), &WOOD, env(0.0, 0.002, 0.025));
            w
        }
        Snd::Wheel => {
            let mut w = wave(1.1);
            w.crackle(90.0, 180.0, 900.0, env(0.1, 0.15, 0.3), 0.7);
            w.hiss(Pass::Low, 260.0, 140.0, 0.8, env(0.0, 0.2, 0.35), 0.6);
            for i in 0..3 {
                blow(&mut w, vary(64.0), vary(190.0), 0.2);
                w.modes(vary(150.0), &WOOD, env(0.12 + i as f32 * 0.28, 0.004, 0.06));
            }
            w
        }
        Snd::Tide => {
            // Nearly as long as the water takes.
            let mut w = wave(3.6);
            w.hiss(Pass::Low, 350.0, 1100.0, 0.7, env(0.0, 0.7, 2.0), 0.5);
            w.hiss(Pass::Band, 900.0, 500.0, 0.5, env(0.3, 0.9, 1.7), 0.3);
            w.crackle(60.0, 400.0, 1600.0, env(0.2, 0.6, 1.8), 0.35);
            w
        }
        Snd::Sting => {
            let mut w = wave(0.5);
            w.hiss(Pass::High, 2400.0, 5200.0, 0.4, env(0.0, 0.003, 0.03), 0.6);
            w.tone(1150.0, 240.0, 0.07, env(0.0, 0.004, 0.09), 0.6);
            blow(&mut w, 105.0, 380.0, 0.3);
            w
        }
        Snd::Shell => {
            let mut w = wave(1.6);
            w.crackle(260.0, 1800.0, 5200.0, env(0.0, 0.002, 0.04), 0.7);
            for (i, note) in [64.0, 71.0, 76.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(0.02 + i as f32 * 0.02, 0.01, 0.4));
            }
            w.hiss(Pass::Low, 900.0, 500.0, 0.6, env(0.0, 0.05, 0.3), 0.25);
            w
        }
        Snd::Wisp => {
            let mut w = wave(1.3);
            w.tone(hertz(81.0), hertz(88.0), 0.25, env(0.0, 0.08, 0.3), 0.4);
            w.modes(hertz(93.0), &CHIME, env(0.12, 0.01, 0.25));
            w.hiss(Pass::Band, 1800.0, 3600.0, 0.3, env(0.0, 0.2, 0.25), 0.2);
            w
        }
        Snd::WispOut => {
            let mut w = wave(0.9);
            w.hiss(Pass::Band, 3800.0, 600.0, 0.6, env(0.0, 0.006, 0.14), 1.0);
            w.tone(620.0, 140.0, 0.12, env(0.0, 0.005, 0.14), 0.5);
            w.modes(hertz(76.0), &CHIME, env(0.01, 0.004, 0.2));
            w
        }
        Snd::Ram => {
            let mut w = wave(1.3);
            blow(&mut w, 46.0, 130.0, 1.0);
            w.modes(92.0, &WOOD, env(0.0, 0.004, 0.14));
            w.hiss(Pass::Low, 800.0, 140.0, 0.8, env(0.02, 0.02, 0.3), 0.9);
            w.crackle(140.0, 300.0, 2200.0, env(0.04, 0.02, 0.22), 0.7);
            w
        }
        Snd::Lily => {
            let mut w = wave(0.3);
            w.tone(vary(240.0), vary(640.0), 0.05, env(0.0, 0.008, 0.04), 0.8);
            w.hiss(Pass::Band, vary(1100.0), 1900.0, 0.6, env(0.0, 0.012, 0.035), 0.5);
            w
        }
        Snd::Glint => {
            let mut w = wave(1.4);
            for (i, note) in [88.0, 95.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(i as f32 * 0.11, 0.005, 0.22));
            }
            w
        }
        Snd::Lantern => {
            let mut w = wave(1.2);
            w.hiss(Pass::Low, 500.0, 1800.0, 0.6, env(0.0, 0.05, 0.08), 0.5);
            w.modes(hertz(86.0), &CHIME, env(0.04, 0.006, 0.28));
            w
        }
        Snd::Pick => {
            let mut w = wave(0.9);
            w.pluck(hertz(81.0), 0.0, 0.45, 0.2, 0.6);
            w.pluck(hertz(88.0), 0.08, 0.45, 0.25, 0.6);
            w
        }
        Snd::Cursed => {
            // A cracked bell, low, and two notes that do not agree, as the flame catches.
            let mut w = wave(2.6);
            w.modes(98.0, &BELL, env(0.0, 0.006, 0.7));
            w.tone(207.0, 196.0, 0.8, env(0.05, 0.3, 0.6), 0.25);
            w.tone(293.0, 277.0, 0.8, env(0.05, 0.3, 0.6), 0.18);
            w.hiss(Pass::Low, 300.0, 1500.0, 0.6, env(0.0, 0.08, 0.25), 0.9);
            w.crackle(90.0, 800.0, 3000.0, env(0.05, 0.1, 0.4), 0.5);
            w
        }
        Snd::Split => {
            let mut w = wave(0.9);
            w.crackle(220.0, 150.0, 1100.0, env(0.0, 0.05, 0.22), 1.0);
            w.hiss(Pass::Low, vary(320.0), 110.0, 0.8, env(0.0, 0.03, 0.2), 0.9);
            blow(&mut w, vary(58.0), vary(160.0), 0.5);
            w
        }
        Snd::Hushed => {
            // Everything lets go at once: a breath out and one clear stroke.
            let mut w = wave(2.8);
            w.hiss(Pass::Band, 2400.0, 300.0, 0.4, env(0.0, 0.1, 0.5), 0.5);
            w.modes(hertz(62.0), &BELL, env(0.25, 0.01, 0.7));
            w.modes(hertz(69.0), &CHIME, env(0.4, 0.02, 0.5));
            w
        }
        Snd::Snuffed => {
            let mut w = wave(2.4);
            w.tone(220.0, 46.0, 0.9, env(0.0, 0.1, 0.7), 0.6);
            w.hiss(Pass::Low, 1400.0, 120.0, 0.7, env(0.0, 0.05, 0.6), 0.9);
            w.modes(73.0, &BELL, env(0.3, 0.02, 0.5));
            w
        }
        Snd::Wakes => {
            let mut w = wave(2.2);
            w.tone(55.0, 82.0, 0.7, env(0.0, 0.5, 0.6), 0.5);
            w.crackle(80.0, 200.0, 900.0, env(0.1, 0.3, 0.4), 0.6);
            w.modes(hertz(74.0), &CHIME, env(0.9, 0.05, 0.5));
            w
        }
        Snd::Planted => {
            let mut w = wave(3.0);
            w.tone(73.4, 73.4, 0.1, env(0.0, 0.6, 0.8), 0.5);
            for (i, note) in [50.0, 57.0, 62.0, 66.0, 69.0, 74.0, 81.0].into_iter().enumerate() {
                w.pluck(hertz(note), i as f32 * 0.13, 0.4, 0.7, 0.3);
            }
            w.hiss(Pass::Band, 600.0, 3000.0, 0.3, env(0.0, 0.9, 0.5), 0.15);
            w
        }
        Snd::Reached => {
            let mut w = wave(3.2);
            w.modes(196.0, &BELL, env(0.0, 0.012, 0.85));
            w
        }
        Snd::Solved => {
            let mut w = wave(2.2);
            for (i, note) in [67.0, 74.0, 79.0].into_iter().enumerate() {
                w.modes(hertz(note), &BELL, env(i as f32 * 0.16, 0.006, 0.4));
            }
            w
        }
        Snd::Fell => {
            let mut w = wave(1.3);
            w.hiss(Pass::Band, 2400.0, 220.0, 0.25, env(0.0, 0.2, 0.35), 1.0);
            w.tone(440.0, 110.0, 0.6, env(0.0, 0.15, 0.3), 0.2);
            w
        }
        Snd::Travel => {
            let mut w = wave(1.8);
            w.hiss(Pass::Band, 250.0, 3200.0, 0.2, env(0.0, 0.7, 0.25), 0.9);
            for (i, note) in [69.0, 76.0, 81.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(0.55 + i as f32 * 0.09, 0.02, 0.3));
            }
            w
        }
        Snd::Tick => {
            let mut w = wave(0.06);
            w.modes(1250.0, &WOOD, env(0.0, 0.002, 0.007));
            w
        }
        Snd::Tok => {
            let mut w = wave(0.14);
            w.modes(560.0, &WOOD, env(0.0, 0.002, 0.022));
            w
        }
        Snd::Page => {
            let mut w = wave(0.3);
            w.hiss(Pass::Band, 900.0, 2200.0, 0.8, env(0.0, 0.07, 0.04), 0.7);
            w.modes(260.0, &WOOD, env(0.1, 0.003, 0.025));
            w
        }
        Snd::Petals => {
            let mut w = wave(1.1);
            for (i, note) in [74.0, 78.0, 81.0, 86.0, 90.0].into_iter().enumerate() {
                w.pluck(hertz(note), i as f32 * 0.07, 0.25, 0.8, 0.35);
            }
            w.hiss(Pass::Band, 1800.0, 5200.0, 0.5, env(0.0, 0.25, 0.2), 0.25);
            w
        }
        // Three falling notes, soft, as of one nodding off.
        Snd::Lull => {
            let mut w = wave(2.0);
            for (i, note) in [76.0, 72.0, 67.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(i as f32 * 0.28, 0.08, 0.45));
            }
            w.hiss(Pass::Band, 900.0, 300.0, 0.3, env(0.1, 0.6, 0.4), 0.2);
            w
        }
        Snd::Cinders => {
            let mut w = wave(1.4);
            w.hiss(Pass::Band, 300.0, 1900.0, 0.4, env(0.0, 0.3, 0.45), 0.9);
            for i in 0..18 {
                let at = 0.05 + i as f32 * 0.06 + (i % 5) as f32 * 0.011;
                w.modes(900.0 + (i * 137 % 700) as f32, &WOOD, env(at, 0.001, 0.008));
            }
            w
        }
        // A whistle that comes down for as long as the rock falls.
        Snd::Meteor => {
            let mut w = wave(2.1);
            w.tone(1500.0, 220.0, 0.9, env(0.0, 1.7, 0.12), 0.22);
            w.hiss(Pass::Band, 2600.0, 180.0, 0.25, env(0.2, 1.7, 0.15), 0.8);
            w
        }
        // Stones that patter down for as long as they fall, each a small glassy knock.
        Snd::Hail => {
            let mut w = wave(3.4);
            for i in 0..30 {
                let at = 0.1 + i as f32 * 0.105 + (i % 7) as f32 * 0.009;
                w.modes(1500.0 + (i * 211 % 900) as f32, &CHIME, env(at, 0.001, 0.022));
                w.modes(300.0 + (i * 53 % 120) as f32, &WOOD, env(at, 0.001, 0.014));
            }
            w.hiss(Pass::Band, 3200.0, 1800.0, 0.3, env(0.0, 2.4, 0.5), 0.3);
            w
        }
        // Ice that grows at once into a shape: a climbing creak and a clear note.
        Snd::Double => {
            let mut w = wave(1.2);
            w.crackle(90.0, 1800.0, 5200.0, env(0.0, 0.16, 0.08), 0.6);
            w.modes(466.0, &CHIME, env(0.14, 0.004, 0.3));
            w.modes(698.0, &CHIME, env(0.2, 0.004, 0.22));
            w
        }
        // Bark that closes: knocks of wood, low to high.
        Snd::Bark => {
            let mut w = wave(0.9);
            for i in 0..6 {
                w.modes(150.0 + i as f32 * 36.0, &WOOD, env(i as f32 * 0.055, 0.002, 0.05));
            }
            w.hiss(Pass::Band, 700.0, 1600.0, 0.5, env(0.0, 0.2, 0.12), 0.4);
            w
        }
        // Roots that drag over the ground and pull tight.
        Snd::Grasp => {
            let mut w = wave(1.3);
            w.hiss(Pass::Band, 220.0, 900.0, 0.5, env(0.0, 0.26, 0.1), 0.9);
            w.crackle(70.0, 300.0, 1400.0, env(0.0, 0.3, 0.1), 0.8);
            w.tone(110.0, 60.0, 0.1, env(0.3, 0.004, 0.16), 0.8);
            w.modes(130.0, &WOOD, env(0.3, 0.003, 0.09));
            w
        }
        // Gone and there: a short rush that climbs and is cut off.
        Snd::Step => {
            let mut w = wave(0.6);
            w.hiss(Pass::Band, 500.0, 3600.0, 0.5, env(0.0, 0.14, 0.06), 0.9);
            w.hiss(Pass::Band, 2400.0, 700.0, 0.4, env(0.16, 0.02, 0.1), 0.5);
            w
        }
        // A wind that starts low and keeps rising.
        Snd::Spout => {
            let mut w = wave(2.4);
            w.hiss(Pass::Band, 180.0, 1400.0, 0.6, env(0.0, 0.7, 0.9), 0.9);
            w.tone(130.0, 390.0, 1.4, env(0.1, 0.8, 0.5), 0.12);
            w
        }
        // A blade through the air.
        Snd::Blade => {
            let mut w = wave(0.7);
            w.hiss(Pass::Band, 4200.0, 900.0, 0.6, env(0.0, 0.03, 0.18), 1.0);
            w.modes(880.0, &CHIME, env(0.0, 0.002, 0.1));
            w
        }
        // Four notes that climb and stay: something to remember.
        Snd::Found => {
            let mut w = wave(2.6);
            for (i, note) in [69.0, 73.0, 76.0, 81.0].into_iter().enumerate() {
                w.pluck(hertz(note), i as f32 * 0.13, 0.9, 0.7, 0.3);
                w.modes(hertz(note + 12.0), &CHIME, env(i as f32 * 0.13 + 0.01, 0.004, 0.25));
            }
            w
        }
        Snd::Refused => {
            let mut w = wave(0.3);
            for at in [0.0, 0.09] {
                w.modes(190.0, &WOOD, env(at, 0.004, 0.025));
            }
            w
        }
        // Ice closing: cracks that climb, then a deep glassy ring as it shuts.
        Snd::StaffFrost => {
            let mut w = wave(1.6);
            for i in 0..9 {
                let at = i as f32 * 0.028;
                w.modes(1100.0 + i as f32 * 260.0, &CHIME, env(at, 0.001, 0.05));
            }
            w.crackle(160.0, 2800.0, 6500.0, env(0.0, 0.18, 0.12), 0.7);
            w.modes(233.0, &CHIME, env(0.27, 0.006, 0.45));
            w.modes(349.0, &CHIME, env(0.27, 0.006, 0.35));
            w.tone(130.0, 65.0, 0.08, env(0.26, 0.004, 0.14), 0.9);
            w
        }
        // A wall of brambles that bursts out of the ground: wood that creaks, snaps and grows.
        Snd::StaffThorn => {
            let mut w = wave(1.4);
            w.hiss(Pass::Band, 180.0, 700.0, 0.12, env(0.0, 0.3, 0.3), 0.9);
            w.crackle(75.0, 300.0, 1300.0, env(0.0, 0.2, 0.4), 1.2);
            for i in 0..7 {
                w.modes(vary(260.0 + (i * 3 % 7) as f32 * 85.0), &WOOD, env(0.06 + i as f32 * 0.07, 0.001, 0.025));
            }
            w.tone(95.0, 58.0, 0.2, env(0.0, 0.05, 0.25), 0.6);
            w
        }
        // A lotus opens: a round chord that unfolds slowly, with breath in it.
        Snd::StaffBloom => {
            let mut w = wave(2.6);
            for (i, note) in [57.0, 64.0, 69.0, 73.0, 76.0].into_iter().enumerate() {
                w.modes(hertz(note), &[(1.0, 1.0, 1.0), (2.0, 0.14, 0.6)], env(i as f32 * 0.14, 0.2, 0.55));
            }
            w.hiss(Pass::Band, 900.0, 2200.0, 0.4, env(0.0, 0.7, 0.4), 0.1);
            w
        }
        // A seed of fire let fly: a whistle that falls for as long as it does.
        Snd::StaffEmber => {
            let mut w = wave(0.8);
            w.tone(1500.0, 420.0, 0.45, env(0.0, 0.35, 0.3), 0.35);
            w.hiss(Pass::Band, 2600.0, 600.0, 0.15, env(0.0, 0.5, 0.12), 0.9);
            w.crackle(90.0, 1500.0, 4500.0, env(0.0, 0.3, 0.35), 0.5);
            w
        }
        // A whirlwind, for the three seconds it turns: a wind whose pitch goes round.
        Snd::StaffGale => {
            let mut w = wave(3.2);
            let (mut low, mut high) = (Svf::default(), Svf::default());
            for i in 0..w.samples.len() {
                let t = i as f32 / RATE;
                // Turns faster as it grows, and dies at its end.
                let turn = (TAU * (2.2 * t + 0.25 * t * t)).sin();
                let noise = w.noise();
                let swell = (t / 0.4).min(1.0) * (1.0 - ((t - 2.3) / 0.9).clamp(0.0, 1.0));
                let (_, band, _) = low.step(noise, 520.0 + 260.0 * turn, 0.25);
                let (_, thin, _) = high.step(noise, 1700.0 + 700.0 * turn, 0.1);
                w.samples[i] = (band + thin * 0.3) * swell * (0.8 + 0.2 * turn);
            }
            w
        }
        // Daggers: a leap back and the ice left behind.
        Snd::BladeFrost => {
            let mut w = wave(1.0);
            w.hiss(Pass::Band, 2600.0, 500.0, 0.35, env(0.0, 0.03, 0.08), 1.0);
            for i in 0..6 {
                w.modes(3400.0 - i as f32 * 330.0, &CHIME, env(0.1 + i as f32 * 0.02, 0.001, 0.07));
            }
            w.crackle(120.0, 3000.0, 6500.0, env(0.1, 0.02, 0.15), 0.5);
            w
        }
        // A dash that leaves thorns: a swift cut through, then snaps one after another.
        Snd::BladeThorn => {
            let mut w = wave(0.9);
            w.hiss(Pass::Band, 500.0, 3200.0, 0.3, env(0.0, 0.08, 0.05), 1.0);
            for i in 0..8 {
                let at = 0.08 + i as f32 * 0.032;
                w.modes(vary(880.0 - i as f32 * 60.0), &WOOD, env(at, 0.001, 0.012));
                w.hiss(Pass::Band, 2400.0, 2400.0, 0.3, env(at, 0.001, 0.006), 0.5);
            }
            w
        }
        // The mark that feeds: two soft notes that beat against each other.
        Snd::BladeBloom => {
            let mut w = wave(1.4);
            for (at, pitch) in [(0.0, hertz(64.0)), (0.16, hertz(71.0))] {
                w.tone(pitch, pitch, 0.01, env(at, 0.05, 0.35), 0.5);
                w.tone(pitch * 1.008, pitch * 1.008, 0.01, env(at, 0.05, 0.35), 0.5);
            }
            w.hiss(Pass::Band, 2000.0, 1200.0, 0.4, env(0.0, 0.01, 0.03), 0.2);
            w
        }
        // A seed stuck on someone: a click, and a fuse that hums low.
        Snd::BladeEmber => {
            let mut w = wave(0.9);
            w.modes(780.0, &STRUCK_STONE, env(0.0, 0.001, 0.02));
            w.tone(150.0, 190.0, 0.3, env(0.04, 0.08, 0.22), 0.6);
            w.crackle(110.0, 1400.0, 4200.0, env(0.03, 0.03, 0.25), 0.55);
            w
        }
        // Thrown up by the wind: a whoosh that climbs.
        Snd::BladeGale => {
            let mut w = wave(0.9);
            w.hiss(Pass::Band, 300.0, 3800.0, 0.2, env(0.0, 0.4, 0.14), 1.0);
            w.tone(180.0, 620.0, 0.35, env(0.0, 0.3, 0.12), 0.2);
            w
        }
        Snd::DiveLand => {
            let mut w = wave(1.0);
            w.tone(140.0, 48.0, 0.05, env(0.0, 0.004, 0.14), 1.1);
            w.hiss(Pass::Band, 2800.0, 350.0, 0.3, env(0.0, 0.02, 0.22), 1.2);
            w
        }
        // The rim of the shield struck on the ground, and ice running out from it.
        Snd::KnightFrost => {
            let mut w = wave(1.2);
            w.modes(175.0, &BELL, env(0.0, 0.003, 0.12));
            w.tone(120.0, 50.0, 0.05, env(0.0, 0.003, 0.1), 1.0);
            for i in 0..12 {
                w.modes(1500.0 + i as f32 * 210.0, &CHIME, env(0.05 + i as f32 * 0.022, 0.001, 0.04));
            }
            w.crackle(150.0, 3000.0, 6500.0, env(0.05, 0.1, 0.15), 0.5);
            w
        }
        // Brambles that spring up all round: snaps on every side at once.
        Snd::KnightThorn => {
            let mut w = wave(1.0);
            w.tone(100.0, 55.0, 0.08, env(0.0, 0.004, 0.14), 0.9);
            for i in 0..10 {
                w.modes(vary(240.0 + (i * 3 % 10) as f32 * 95.0), &WOOD, env(i as f32 * 0.018, 0.001, 0.028));
            }
            w.crackle(120.0, 350.0, 1500.0, env(0.02, 0.05, 0.25), 1.0);
            w
        }
        // A lotus on bronze: the shield rings and the ring opens into a chord.
        Snd::KnightBloom => {
            let mut w = wave(2.2);
            w.modes(hertz(57.0), &BELL, env(0.0, 0.004, 0.4));
            for (i, note) in [69.0, 73.0, 76.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(0.1 + i as f32 * 0.12, 0.06, 0.4));
            }
            w
        }
        // The charge: a roar that grows, with the tramp of feet under it.
        Snd::KnightEmber => {
            let mut w = wave(1.0);
            w.hiss(Pass::Low, 250.0, 1600.0, 0.6, env(0.0, 0.25, 0.2), 1.3);
            w.crackle(160.0, 900.0, 4000.0, env(0.02, 0.2, 0.25), 0.8);
            for i in 0..4 {
                w.tone(110.0, 55.0, 0.03, env(i as f32 * 0.1, 0.003, 0.04), 0.7);
            }
            w
        }
        // One long blade of wind that goes all the way round.
        Snd::KnightGale => {
            let mut w = wave(1.1);
            w.hiss(Pass::Band, 350.0, 3000.0, 0.18, env(0.0, 0.14, 0.14), 1.2);
            w.hiss(Pass::Band, 2600.0, 600.0, 0.2, env(0.18, 0.08, 0.2), 0.7);
            w.tone(90.0, 60.0, 0.1, env(0.1, 0.02, 0.15), 0.6);
            w
        }
        // A blow on lacquer and wood: dull and short.
        Snd::Block => {
            let mut w = wave(0.35);
            w.tone(vary(150.0), 70.0, 0.02, env(0.0, 0.002, 0.05), 0.9);
            w.modes(vary(300.0), &WOOD, env(0.0, 0.001, 0.035));
            w.modes(vary(620.0), &STRUCK_STONE, env(0.0, 0.001, 0.02));
            w.hiss(Pass::Band, 1400.0, 600.0, 0.5, env(0.0, 0.001, 0.015), 0.6);
            w
        }
        // Turned back: the boss of the shield rings high and clear.
        Snd::Parry => {
            let mut w = wave(1.2);
            w.modes(hertz(81.0), &BELL, env(0.0, 0.001, 0.22));
            w.modes(hertz(93.0), &CHIME, env(0.01, 0.001, 0.25));
            w.tone(180.0, 80.0, 0.03, env(0.0, 0.002, 0.07), 0.8);
            w.hiss(Pass::High, 4000.0, 6500.0, 0.6, env(0.0, 0.002, 0.04), 0.4);
            w
        }
        // The arm gives: a knock that sags and splinters.
        Snd::GuardBreak => {
            let mut w = wave(0.7);
            w.modes(210.0, &WOOD, env(0.0, 0.001, 0.08));
            w.tone(260.0, 60.0, 0.15, env(0.02, 0.004, 0.16), 0.9);
            w.crackle(150.0, 500.0, 2500.0, env(0.01, 0.01, 0.12), 0.8);
            w
        }
        // A dry rattle that quickens: the sting is coming, and comes late.
        Snd::Rattle => {
            let mut w = wave(1.1);
            let mut at = 0.0;
            let mut gap = 0.1;
            while at < 0.95 {
                w.modes(vary(1700.0), &STRUCK_STONE, env(at, 0.001, 0.009));
                w.hiss(Pass::Band, 3200.0, 3200.0, 0.2, env(at, 0.001, 0.005), 0.5);
                at += gap;
                gap = (gap * 0.87).max(0.028);
            }
            w
        }
        // The ground about to break.
        Snd::Rumble => {
            let mut w = wave(1.3);
            w.hiss(Pass::Low, 120.0, 320.0, 0.5, env(0.0, 0.6, 0.25), 1.4);
            w.tone(48.0, 72.0, 0.5, env(0.0, 0.5, 0.25), 0.5);
            w.crackle(55.0, 250.0, 800.0, env(0.1, 0.5, 0.3), 0.7);
            w
        }
        Snd::Whirl => {
            let mut w = wave(1.0);
            let mut filter = Svf::default();
            for i in 0..w.samples.len() {
                let t = i as f32 / RATE;
                let turn = (TAU * (3.0 * t + 3.0 * t * t)).sin();
                let noise = w.noise();
                w.samples[i] = filter.step(noise, 900.0 + 400.0 * turn, 0.15).1 * (t / 0.6).min(1.0) * (1.0 - ((t - 0.75) / 0.25).clamp(0.0, 1.0));
            }
            w.crackle(70.0, 1500.0, 4000.0, env(0.1, 0.4, 0.3), 0.3);
            w
        }
        Snd::Clack => {
            let mut w = wave(0.3);
            for at in [0.0, 0.07] {
                w.modes(vary(980.0), &STRUCK_STONE, env(at, 0.001, 0.014));
                w.hiss(Pass::Band, 2100.0, 1500.0, 0.35, env(at, 0.001, 0.008), 0.7);
            }
            w
        }
        // Air drawn in through something soft, tighter and tighter.
        Snd::Swell => {
            let mut w = wave(1.0);
            w.hiss(Pass::Band, 260.0, 1500.0, 0.3, env(0.0, 0.7, 0.07), 1.3);
            w.tone(70.0, 210.0, 0.7, env(0.05, 0.6, 0.06), 0.35);
            w.crackle(35.0, 700.0, 1800.0, env(0.3, 0.4, 0.08), 0.4);
            w
        }
        // And let out all at once, dry and fine as dust.
        Snd::Puff => {
            let mut w = wave(0.7);
            w.tone(vary(150.0), 55.0, 0.08, env(0.0, 0.004, 0.07), 0.8);
            w.hiss(Pass::Low, vary(1800.0), 350.0, 0.8, env(0.0, 0.006, 0.12), 1.0);
            w.crackle(220.0, 2500.0, 6000.0, env(0.04, 0.05, 0.16), 0.35);
            w
        }
        // Damp wood that gives: the cap lifting on its hinge.
        Snd::Creak => {
            let mut w = wave(0.9);
            let mut at = 0.02;
            let mut gap = 0.075;
            while at < 0.7 {
                w.modes(vary(240.0 + at * 260.0), &STRUCK_STONE, env(at, 0.001, 0.014));
                at += gap;
                gap = (gap * 0.9).max(0.02);
            }
            w.hiss(Pass::Band, 500.0, 900.0, 0.2, env(0.0, 0.5, 0.1), 0.35);
            w
        }
        // Small glass notes that rise, pretty on purpose.
        Snd::Lure => {
            let mut w = wave(1.1);
            for (i, note) in [81.0, 85.0, 88.0, 92.0, 95.0].into_iter().enumerate() {
                let at = 0.03 + i as f32 * 0.14;
                w.tone(hertz(note), hertz(note) * 1.004, 0.2, env(at, 0.006, 0.13), 0.22);
                w.tone(hertz(note + 12.02), hertz(note + 12.0), 0.2, env(at, 0.004, 0.06), 0.08);
            }
            w
        }
        // Wings as wide as a door, beating slowly, then faster.
        Snd::Flutter => {
            let mut w = wave(1.1);
            let mut at = 0.0;
            let mut gap = 0.2;
            while at < 0.9 {
                w.hiss(Pass::Low, vary(700.0), 180.0, 0.6, env(at, 0.02, 0.035), 1.1);
                w.tone(62.0, 40.0, 0.05, env(at, 0.008, 0.04), 0.45);
                at += gap;
                gap = (gap * 0.84).max(0.07);
            }
            w
        }
        // Two long blades that slide along each other, and meet: bronze as long as three men.
        Snd::Shears => {
            let mut w = wave(0.9);
            w.hiss(Pass::Band, 1500.0, 4600.0, 0.35, env(0.0, 0.08, 0.06), 0.9);
            w.modes(vary(430.0), &BELL, env(0.14, 0.001, 0.16));
            w.modes(vary(1130.0), &STRUCK_STONE, env(0.14, 0.001, 0.05));
            w.hiss(Pass::Band, 3600.0, 2200.0, 0.3, env(0.14, 0.001, 0.016), 1.2);
            w.tone(120.0, 62.0, 0.05, env(0.14, 0.004, 0.09), 0.6);
            w
        }
        // Stones thrown up and raining back.
        Snd::Scree => {
            let mut w = wave(0.9);
            w.hiss(Pass::Low, 1400.0, 300.0, 0.7, env(0.0, 0.004, 0.09), 0.9);
            w.crackle(160.0, 900.0, 4200.0, env(0.02, 0.03, 0.22), 0.7);
            w.tone(90.0, 44.0, 0.04, env(0.0, 0.003, 0.08), 0.6);
            w
        }
        // Porcelain giving way.
        Snd::Crack => {
            let mut w = wave(1.4);
            w.hiss(Pass::High, 3000.0, 5000.0, 0.5, env(0.0, 0.001, 0.02), 1.3);
            w.modes(vary(1650.0), &CHIME, env(0.0, 0.001, 0.12));
            w.modes(vary(2350.0), &STRUCK_STONE, env(0.06, 0.001, 0.05));
            w.crackle(60.0, 2000.0, 7000.0, env(0.05, 0.02, 0.2), 0.5);
            w.tone(110.0, 48.0, 0.08, env(0.0, 0.004, 0.18), 0.8);
            w
        }
        // Old wood bending under its own weight.
        Snd::Groan => {
            let mut w = wave(1.1);
            let mut filter = Svf::default();
            let mut turns: f32 = 0.0;
            for i in 0..w.samples.len() {
                let t = i as f32 / RATE;
                // A stick and slip that slows and quickens.
                turns += (38.0 + 26.0 * (t * 4.3).sin() + vary(2.0)) / RATE;
                let kick = if turns.fract() < 0.06 { 1.0 } else { 0.0 };
                let shape = (t / 0.25).min(1.0) * (1.0 - ((t - 0.75) / 0.35).clamp(0.0, 1.0));
                w.samples[i] = filter.step(kick + w.noise() * 0.04, 340.0 + 120.0 * (t * 3.0).sin(), 0.07).1 * shape;
            }
            w.tone(64.0, 52.0, 0.6, env(0.0, 0.2, 0.3), 0.35);
            w
        }
        // Voxels swallow the view: many small blocks of wood knocking together, and a rush of air.
        Snd::Wipe => {
            let mut w = wave(1.0);
            for i in 0..26 {
                let at = i as f32 * 0.016 + vary(0.012);
                w.modes(vary(240.0 + (i * 7 % 13) as f32 * 45.0), &WOOD, env(at, 0.002, 0.012));
            }
            w.hiss(Pass::Band, 350.0, 1800.0, 0.5, env(0.0, 0.3, 0.14), 0.35);
            w
        }
        Snd::Enter => {
            let mut w = wave(2.0);
            for (i, note) in [62.0, 69.0, 74.0, 81.0].into_iter().enumerate() {
                w.pluck(hertz(note), i as f32 * 0.11, 0.3, 0.6, 0.4);
            }
            w.hiss(Pass::Band, 500.0, 2500.0, 0.3, env(0.0, 0.6, 0.3), 0.2);
            w
        }
        Snd::Death => {
            let mut w = wave(2.8);
            w.modes(98.0, &BELL, env(0.0, 0.02, 0.7));
            w.tone(220.0, 82.0, 0.8, env(0.0, 0.1, 0.5), 0.3);
            w
        }
        Snd::Arrive => {
            let mut w = wave(2.0);
            w.hiss(Pass::Band, 3000.0, 700.0, 0.2, env(0.0, 0.8, 0.2), 0.5);
            for (i, note) in [81.0, 76.0, 69.0].into_iter().enumerate() {
                w.modes(hertz(note), &CHIME, env(0.6 + i as f32 * 0.14, 0.02, 0.3));
            }
            w
        }
        // Low and all around: a whistle and a rush that dive, like a blade near the ground.
        Snd::Sweep => {
            let mut w = wave(0.55);
            w.tone(980.0, 260.0, 0.18, env(0.0, 0.05, 0.14), 0.7);
            w.hiss(Pass::Band, 3200.0, 350.0, 0.15, env(0.0, 0.1, 0.12), 1.0);
            w
        }
        // A string bowed hard that does not let go: two pitches that beat against each other.
        Snd::Hold => {
            let mut w = wave(0.4);
            let swell = env(0.0, 0.12, 0.2);
            for (pitch, gain) in [(294.0, 0.5), (311.0, 0.5), (588.0, 0.2), (933.0, 0.1)] {
                w.tone(pitch, pitch, 0.01, swell, gain);
            }
            w.hiss(Pass::Band, 1800.0, 1800.0, 0.1, swell, 0.25);
            w
        }
        // And lets go: a hard wooden stroke over a gong.
        Snd::Delayed => {
            let mut w = wave(0.7);
            w.modes(392.0, &STRUCK_STONE, env(0.0, 0.002, 0.16));
            w.modes(1568.0, &CHIME, env(0.0, 0.001, 0.08));
            w.tone(180.0, 90.0, 0.04, env(0.0, 0.003, 0.09), 0.8);
            w
        }
        // Two strikes on metal, close together: there is a second one.
        Snd::Combo => {
            let mut w = wave(0.45);
            for at in [0.0, 0.11] {
                w.modes(1175.0, &CHIME, env(at, 0.002, 0.045));
                w.hiss(Pass::Band, 2400.0, 2400.0, 0.15, env(at, 0.001, 0.008), 0.4);
            }
            w
        }
        // The second one itself: a single strike, higher, that bends up.
        Snd::ComboNext => {
            let mut w = wave(0.4);
            w.modes(1760.0, &CHIME, env(0.0, 0.002, 0.07));
            w.tone(880.0, 1760.0, 0.1, env(0.0, 0.01, 0.08), 0.6);
            w
        }
        // A bowl that sings round and round: the middle is safe.
        Snd::Ring => {
            let mut w = wave(1.1);
            for (pitch, gain) in [(523.0, 0.7), (529.0, 0.7), (1397.0, 0.3), (1409.0, 0.3)] {
                w.tone(pitch, pitch, 0.01, env(0.0, 0.18, 0.32), gain);
            }
            w
        }
        Snd::Turned => {
            let mut w = wave(2.8);
            for i in 0..9 {
                let at = i as f32 * (0.13 - i as f32 * 0.006);
                w.tone(130.0, 62.0, 0.04, env(at, 0.004, 0.07), 0.3 + i as f32 * 0.08);
            }
            w.modes(87.0, &BELL, env(0.85, 0.02, 0.75));
            w.hiss(Pass::Band, 200.0, 900.0, 0.1, env(0.0, 0.8, 0.4), 0.5);
            w
        }
        // Earth that gives way for three seconds, as the walls come out of it.
        Snd::RootsRise => {
            let mut w = wave(3.3);
            w.hiss(Pass::Low, 110.0, 420.0, 0.4, env(0.0, 2.0, 0.5), 1.3);
            w.crackle(40.0, 200.0, 900.0, env(0.2, 1.8, 0.7), 1.2);
            w.tone(40.0, 64.0, 1.5, env(0.0, 1.8, 0.5), 0.5);
            w
        }
        Snd::TideComes => {
            let mut w = wave(2.6);
            w.hiss(Pass::Band, 220.0, 1600.0, 0.3, env(0.0, 1.4, 0.45), 1.2);
            w.hiss(Pass::Band, 900.0, 3200.0, 0.1, env(0.4, 1.2, 0.4), 0.35);
            w
        }
        // One swallow: a bubble that rises in a narrow neck.
        Snd::Gulp => {
            let mut w = wave(0.22);
            w.tone(vary(170.0), vary(460.0), 0.07, env(0.0, 0.02, 0.04), 1.0);
            w.hiss(Pass::Low, 700.0, 350.0, 0.5, env(0.0, 0.015, 0.035), 0.6);
            w.modes(230.0, &WOOD, env(0.1, 0.004, 0.015));
            w
        }
        Snd::Healed => {
            let mut w = wave(1.5);
            for (i, note) in [62.0, 66.0, 69.0, 74.0].into_iter().enumerate() {
                w.tone(hertz(note), hertz(note), 0.01, env(i as f32 * 0.07, 0.08, 0.3), 0.35);
            }
            w.hiss(Pass::Band, 500.0, 1800.0, 0.5, env(0.0, 0.25, 0.2), 0.25);
            w
        }
        // A dry gourd shaken: nothing in it but its pips.
        Snd::Empty => {
            let mut w = wave(0.5);
            for (i, at) in [0.0, 0.055, 0.13, 0.18, 0.27].into_iter().enumerate() {
                w.modes(vary(if i % 2 == 0 { 330.0 } else { 410.0 }), &WOOD, env(at, 0.002, 0.016));
                w.crackle(250.0, 1500.0, 3200.0, env(at, 0.003, 0.012), 0.4);
            }
            w
        }
        // Knocked from the hand: the wood, then what was in it on the ground.
        Snd::Spill => {
            let mut w = wave(0.6);
            w.modes(290.0, &WOOD, env(0.0, 0.002, 0.03));
            w.hiss(Pass::Band, 1900.0, 700.0, 0.7, env(0.05, 0.02, 0.12), 1.0);
            w.tone(520.0, 190.0, 0.1, env(0.06, 0.01, 0.07), 0.35);
            w
        }
        // Long, low and warm: everything is whole again.
        Snd::Rested => {
            let mut w = wave(3.4);
            for (i, note) in [50.0, 57.0, 62.0, 66.0, 69.0].into_iter().enumerate() {
                w.pluck(hertz(note), i as f32 * 0.24, 0.2, 1.0, 0.35);
                w.tone(hertz(note), hertz(note), 0.01, env(i as f32 * 0.24, 0.5, 0.6), 0.08);
            }
            w.hiss(Pass::Band, 700.0, 500.0, 0.6, env(0.0, 1.2, 0.6), 0.12);
            w
        }
        // A breath drawn back in, then two bells that climb.
        Snd::Revived => {
            let mut w = wave(2.0);
            w.hiss(Pass::Band, 350.0, 2000.0, 0.3, env(0.0, 0.45, 0.08), 0.8);
            w.modes(hertz(74.0), &BELL, env(0.45, 0.01, 0.3));
            w.modes(hertz(81.0), &BELL, env(0.68, 0.01, 0.4));
            w
        }
        // The light rushes back into the hero.
        Snd::Taken => {
            let mut w = wave(1.4);
            for i in 0..8 {
                w.modes(hertz(76.0 + [0.0, 2.0, 4.0, 7.0, 9.0, 12.0, 14.0, 16.0][i]), &CHIME, env(i as f32 * 0.045, 0.004, 0.12));
            }
            w.hiss(Pass::Band, 800.0, 5000.0, 0.2, env(0.0, 0.3, 0.08), 0.5);
            w
        }
        // A silk string, dull and long, with the wood of the body under it.
        Snd::Qin0 | Snd::Qin1 | Snd::Qin2 => {
            let pitch = hertz(QIN.iter().find(|(string, _)| *string == snd).map_or(50.0, |(_, note)| *note));
            let mut w = wave(3.6);
            w.pluck(pitch, 0.0, (pitch / 700.0).clamp(0.12, 0.4), 1.1, 1.0);
            w.tone(pitch, pitch, 0.01, env(0.0, 0.008, 0.8), 0.25);
            w.modes(pitch * 2.0, &[(1.0, 0.1, 0.5), (1.5, 0.05, 0.3)], env(0.0, 0.006, 0.6));
            w.hiss(Pass::Band, pitch * 6.0, pitch * 4.0, 0.3, env(0.0, 0.002, 0.01), 0.12);
            w
        }
        // A bamboo flute: a few soft partials, breath, and a vibrato that comes late.
        Snd::Xiao0 | Snd::Xiao1 => {
            let pitch = hertz(XIAO.iter().find(|(flute, _)| *flute == snd).map_or(74.0, |(_, note)| *note));
            let mut w = wave(3.6);
            let mut phase = 0.0;
            let mut breath = Svf::default();
            for i in 0..w.samples.len() {
                let t = i as f32 / RATE;
                let vibrato = ((t - 0.5) / 0.8).clamp(0.0, 1.0) * (TAU * 4.8 * t).sin();
                // Scooped from just below.
                let scoop = 1.0 - 0.025 * (-t / 0.09).exp();
                phase = (phase + pitch * scoop * (1.0 + 0.006 * vibrato) / RATE).fract();
                let body = (TAU * phase).sin() + 0.16 * (TAU * 2.0 * phase).sin() + 0.09 * (TAU * 3.0 * phase).sin();
                let noise = w.noise();
                let (_, air, _) = breath.step(noise, pitch * 2.0, 0.12);
                let swell = (t / 0.28).min(1.0).powi(2) * (1.0 - ((t - 2.6) / 1.0).clamp(0.0, 1.0));
                w.samples[i] = (body * (1.0 + 0.08 * vibrato) + air * 0.09) * swell;
            }
            w
        }
        Snd::Drum => {
            let mut w = wave(1.0);
            w.tone(vary(125.0), 68.0, 0.035, env(0.0, 0.006, 0.19), 1.0);
            w.modes(68.0, &[(1.59, 0.3, 0.5), (2.14, 0.18, 0.35)], env(0.0, 0.004, 0.19));
            w.hiss(Pass::Low, 1400.0, 300.0, 0.8, env(0.0, 0.003, 0.025), 0.5);
            w
        }
        Snd::Rim => {
            let mut w = wave(0.18);
            w.modes(vary(940.0), &WOOD, env(0.0, 0.002, 0.016));
            w.hiss(Pass::Band, 2600.0, 2000.0, 0.4, env(0.0, 0.002, 0.008), 0.3);
            w
        }
    };
    w.done()
}

/// The loop of one bed.
pub fn bed(bed: Bed) -> Vec<f32> {
    let mut w = Wave::new(BED + SEAM, 4000 + bed as u32);
    let n = w.samples.len();
    match bed {
        // Gusts come and go, and the pitch follows them.
        Bed::Wind | Bed::Heights => {
            let high = bed == Bed::Heights;
            let (mut low, mut whistle) = (Svf::default(), Svf::default());
            for i in 0..n {
                // Whole turns over the loop, so that it has no seam.
                let turn = TAU * i as f32 / (BED * RATE);
                let gust = 0.6 + 0.25 * (turn * 2.0).sin() + 0.15 * (turn * 5.0 + 1.7).sin();
                let noise = w.noise();
                let (_, band, _) = low.step(noise, if high { 620.0 } else { 260.0 } * (0.6 + gust), 0.55);
                let (_, thin, _) = whistle.step(noise, 1500.0 + 800.0 * gust, 0.05);
                w.samples[i] = band * gust + if high { thin * 0.09 * gust * gust } else { 0.0 };
            }
        }
        Bed::Leaves => {
            let mut filter = Svf::default();
            for i in 0..n {
                let turn = TAU * i as f32 / (BED * RATE);
                let stir = (0.5 + 0.3 * (turn * 3.0 + 0.4).sin() + 0.2 * (turn * 7.0 + 2.0).sin()).max(0.0);
                let noise = w.noise();
                w.samples[i] = filter.step(noise, 3200.0, 0.8).1 * stir * stir * 0.35;
            }
            w.crackle(60.0, 2400.0, 5200.0, env(0.0, 0.1, 1e4), 0.45);
        }
        // A brook: a soft wash, and many small bubbles that rise in pitch.
        Bed::Water => {
            w.hiss(Pass::Band, 750.0, 750.0, 0.7, env(0.0, 0.05, 1e4), 0.3);
            for _ in 0..(BED * 26.0) as u32 {
                let at = w.dice.between(0.0, BED + SEAM - 0.1);
                let pitch = w.dice.between(350.0, 1300.0);
                let loud = w.dice.between(0.05, 0.22);
                let start = (at * RATE) as usize;
                let mut phase = 0.0;
                for i in 0..(0.07 * RATE) as usize {
                    let t = i as f32 / RATE;
                    phase += TAU * pitch * (1.0 + t * 7.0) / RATE;
                    w.samples[start + i] += f32::sin(phase) * loud * env(0.0, 0.008, 0.016).level(t);
                }
            }
        }
        Bed::Rain => {
            w.hiss(Pass::Band, 2600.0, 2600.0, 0.9, env(0.0, 0.05, 1e4), 0.3);
            w.hiss(Pass::Low, 700.0, 700.0, 0.9, env(0.0, 0.05, 1e4), 0.25);
            w.crackle(190.0, 1200.0, 4500.0, env(0.0, 0.05, 1e4), 0.55);
        }
        // A steady rush with a flutter in it, as of leaves held against the wind.
        Bed::Glide => {
            let (mut low, mut high) = (Svf::default(), Svf::default());
            for i in 0..n {
                let turn = TAU * i as f32 / (BED * RATE);
                let gust = 0.8 + 0.2 * (turn * 3.0 + 1.0).sin() * (turn * 11.0).cos();
                let flutter = 0.75 + 0.25 * (turn * 77.0).sin();
                let noise = w.noise();
                w.samples[i] = low.step(noise, 480.0 + 260.0 * gust, 0.6).1 * gust + high.step(noise, 2100.0, 0.5).1 * 0.22 * flutter;
            }
        }
        // High soft notes that come and go, each with a near twin so that it shimmers.
        Bed::Light => {
            for (i, note) in [81.0, 88.0, 93.0, 95.0].into_iter().enumerate() {
                let pitch = hertz(note);
                // Whole turns over the loop, so that it has no seam.
                let whole = |p: f32| (p * BED).round() / BED;
                for i2 in 0..n {
                    let t = i2 as f32 / RATE;
                    let swell = (0.5 - 0.5 * (TAU * t * (i + 2) as f32 / BED).cos()).powi(2);
                    w.samples[i2] += ((TAU * whole(pitch) * t).sin() + (TAU * whole(pitch * 1.004) * t).sin()) * swell * 0.3;
                }
            }
        }
        // Wood dragged over earth.
        Bed::Roots => {
            w.hiss(Pass::Low, 260.0, 260.0, 0.5, env(0.0, 0.05, 1e4), 0.8);
            w.crackle(28.0, 220.0, 700.0, env(0.0, 0.05, 1e4), 1.6);
        }
        // Wind that bites, in quick gusts.
        Bed::Storm => {
            let (mut low, mut thin) = (Svf::default(), Svf::default());
            for i in 0..n {
                let turn = TAU * i as f32 / (BED * RATE);
                let gust = 0.7 + 0.3 * (turn * 9.0).sin() * (turn * 4.0).cos();
                let noise = w.noise();
                w.samples[i] = (low.step(noise, 700.0 + 500.0 * gust, 0.4).1 + thin.step(noise, 2600.0, 0.12).1 * 0.4) * gust;
            }
        }
        // Far apart, each drop a short falling note, and the hollow ringing after it.
        Bed::Drips => {
            w.hiss(Pass::Low, 190.0, 190.0, 0.6, env(0.0, 0.05, 1e4), 0.12);
            for _ in 0..(BED * 2.2) as u32 {
                let at = w.dice.between(0.0, BED + SEAM - 0.6);
                let pitch = w.dice.between(620.0, 1700.0);
                let loud = w.dice.between(0.12, 0.45);
                // Once, then fainter as it comes back.
                for (late, share) in [(0.0, 1.0), (0.19, 0.35), (0.41, 0.14)] {
                    let start = ((at + late) * RATE) as usize;
                    let mut phase = 0.0;
                    for i in 0..(0.12 * RATE) as usize {
                        let t = i as f32 / RATE;
                        phase += TAU * pitch * (1.0 + (-t * 90.0).exp() * 0.5) / RATE;
                        w.samples[start + i] += f32::sin(phase) * loud * share * env(0.0, 0.002, 0.024).level(t);
                    }
                }
            }
        }
        // A few crickets, each in its own time, far apart enough to hear the night.
        Bed::Crickets => {
            for (pitch, every, from, loud) in [(4300.0, 0.875, 0.1, 1.0), (3900.0, 1.4, 0.55, 0.6), (4650.0, 1.75, 0.9, 0.35)] {
                let mut at = from;
                while at < BED + SEAM - 0.2 {
                    for chirp in 0..4 {
                        let start = ((at + chirp as f32 * 0.032) * RATE) as usize;
                        for i in 0..(0.022 * RATE) as usize {
                            let t = i as f32 / RATE;
                            let shape = (PI * t / 0.022).sin().powi(2);
                            w.samples[start + i] += (TAU * pitch * t).sin() * shape * loud;
                        }
                    }
                    at += every;
                }
            }
        }
    }
    w.looped()
}

/// Every buffer of the game, in two bytes a sample.
pub struct Bank {
    sounds: Vec<Vec<Box<[i16]>>>,
    beds: Vec<Box<[i16]>>,
}

fn packed(samples: Vec<f32>) -> Box<[i16]> {
    samples.into_iter().map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect()
}

impl Bank {
    /// Takes a moment: the game calls it on a thread of its own.
    pub fn build() -> Self {
        Self {
            sounds: Snd::ALL.iter().map(|snd| (0..snd.takes()).map(|take| packed(make(*snd, take))).collect()).collect(),
            beds: BEDS.iter().map(|which| packed(bed(*which))).collect(),
        }
    }

    pub fn sound(&self, snd: Snd, take: u32) -> &[i16] {
        &self.sounds[snd as usize][(take % snd.takes()) as usize]
    }

    pub fn bed(&self, bed: Bed) -> &[i16] {
        &self.beds[bed as usize]
    }

    /// Memory that all of them take.
    pub fn bytes(&self) -> usize {
        self.sounds.iter().flatten().chain(&self.beds).map(|buffer| buffer.len() * 2).sum()
    }
}
