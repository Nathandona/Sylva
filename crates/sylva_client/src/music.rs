//! Music that is never the same twice: now and then a short phrase on a silk string or a bamboo
//! flute, in a five-note mode of the land, then a long silence. A skin drum comes in with a
//! fight, and hits harder before a guardian. `mixer.rs` calls this from the audio thread.

use crate::synth::{Dice, QIN, Snd, XIAO};

/// How loud the instruments are, next to what happens.
pub const LOUD: f32 = 1.35;
/// Seconds of silence between two phrases, when calm.
const SILENCE: (f32, f32) = (13.0, 30.0);
/// The same on the title screen, where the music is what one came to hear.
const TITLE_SILENCE: (f32, f32) = (3.0, 7.0);
/// Seconds before the first one.
const FIRST: f32 = 5.0;
/// Seconds the drum takes to come in, and to leave.
const COMES: f32 = 1.5;
const LEAVES: f32 = 5.0;
/// Seconds of a half beat of the drum, in a fight and before a guardian.
const HALF_BEAT: f32 = 0.3125;
const GUARD_HALF_BEAT: f32 = 0.27;

/// Five notes above a root, as MIDI numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub root: f32,
    pub steps: [f32; 5],
}

/// For a land that has no mode of its own: the bright gong mode on C.
pub const GONG: Mode = Mode { root: 48.0, steps: [0.0, 2.0, 4.0, 7.0, 9.0] };
/// The old forest: the shaded yu mode on D.
pub const YU: Mode = Mode { root: 50.0, steps: [0.0, 3.0, 5.0, 7.0, 10.0] };
/// Above the clouds: the open zhi mode on G.
pub const ZHI: Mode = Mode { root: 55.0, steps: [0.0, 2.0, 5.0, 7.0, 9.0] };
/// The red canyon: the restless shang mode on E.
pub const SHANG: Mode = Mode { root: 52.0, steps: [0.0, 2.0, 5.0, 7.0, 10.0] };

/// The mushroom hollow: the low and doubtful jue mode on A.
pub const JUE: Mode = Mode { root: 45.0, steps: [0.0, 3.0, 5.0, 8.0, 10.0] };

impl Mode {
    /// The note at a degree of the mode, which goes on over the octaves, both ways.
    pub fn note(&self, degree: i32) -> f32 {
        self.root + 12.0 * degree.div_euclid(5) as f32 + self.steps[degree.rem_euclid(5) as usize]
    }
}

/// One note to play.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub snd: Snd,
    /// Speed of the buffer, which sets the pitch.
    pub rate: f32,
    pub gain: f32,
    pub pan: f32,
    /// Seconds before it starts.
    pub delay: f32,
    /// Seconds before it is let go, or 0 to ring out.
    pub hold: f32,
    /// A slide into the pitch, as a share of it, from below if negative.
    pub slide: f32,
}

/// The closest buffer of an instrument, and the speed that brings it to a note.
fn tuned(buffers: &[(Snd, f32)], note: f32) -> (Snd, f32) {
    let (snd, from) = buffers.iter().copied().min_by(|a, b| (a.1 - note).abs().total_cmp(&(b.1 - note).abs())).unwrap_or((Snd::Qin1, 50.0));
    (snd, ((note - from) / 12.0).exp2())
}

#[derive(Clone)]
pub struct Composer {
    dice: Dice,
    pub mode: Mode,
    /// What the game says: in a fight, and against a guardian.
    pub fight: bool,
    pub guardian: bool,
    /// Before the Gardener, its own theme: 0 is the hush while it wakes, then one layer more for
    /// each phase.
    pub boss: Option<u8>,
    /// On the title screen, where phrases follow each other more closely.
    title: bool,
    /// How much of the drum is heard, 0 to 1.
    pub drum: f32,
    /// Seconds left before the next phrase, and before the next half beat.
    wait: f32,
    beat: f32,
    half: u32,
}

impl Composer {
    pub fn new(seed: u32, mode: Mode) -> Self {
        Self { dice: Dice::new(seed), mode, fight: false, guardian: false, boss: None, title: false, drum: 0.0, wait: FIRST, beat: 0.0, half: 0 }
    }

    fn pick(&mut self, n: u32) -> u32 {
        (self.dice.next() * n as f32) as u32 % n
    }

    /// A few notes that wander by small steps and come to rest.
    fn phrase(&mut self, out: &mut Vec<Note>) {
        let blown = self.dice.next() < 0.4;
        let long = 3 + self.pick(4);
        let mut degree: i32 = [0, 2, 3, 5][self.pick(4) as usize] + if blown { 5 } else { 0 };
        let mut at = 0.0;
        let pan = self.dice.between(-0.3, 0.3);
        // The open string under the first note.
        if !blown && self.dice.next() < 0.6 {
            let (snd, rate) = tuned(&QIN, self.mode.note(-5));
            out.push(Note { snd, rate, gain: 0.45, pan, delay: 0.0, hold: 0.0, slide: 0.0 });
        }
        for i in 0..long {
            let last = i + 1 == long;
            if last {
                // Home: the root or the fifth of the mode that is closest.
                degree = [0, 3, 5, 8, 10].into_iter().min_by_key(|rest: &i32| (rest - degree).abs()).unwrap_or(0);
            }
            let lasts = if blown { self.dice.between(0.9, 1.9) } else { self.dice.between(0.4, 1.2) } * if last { 1.7 } else { 1.0 };
            let (snd, rate) = tuned(if blown { &XIAO } else { &QIN }, self.mode.note(degree));
            let slide = if self.dice.next() < 0.3 { -0.055 } else { 0.0 };
            let gain = self.dice.between(0.5, 0.75) * if blown { 0.3 } else { 1.0 };
            // A flute holds its note until the next one, a string rings on.
            out.push(Note { snd, rate, gain, pan, delay: at, hold: if blown { (lasts * 0.95).min(2.8) } else { 0.0 }, slide });
            at += lasts;
            degree = (degree + [-2, -1, -1, 1, 1, 2][self.pick(6) as usize]).clamp(-1, 11);
        }
        let silence = if self.title { TITLE_SILENCE } else { SILENCE };
        self.wait = at + self.dice.between(silence.0, silence.1);
    }

    /// One half beat of the Gardener's theme: a figure that never changes, as its garden would
    /// have it, with the drum of a fight. Each phase lays one more voice over the last.
    fn garden(&mut self, layer: u8, out: &mut Vec<Note>) {
        const FIGURE: [i32; 8] = [0, 0, 3, 2, 0, -2, -1, 0];
        let step = self.half % 32;
        let mut put = |snd: Snd, gain: f32, rate: f32, pan: f32, hold: f32| out.push(Note { snd, rate, gain, pan, delay: 0.0, hold, slide: 0.0 });
        // The figure, low on the silk strings, over two slow strokes of the drum.
        if step % 4 == 0 {
            let (snd, rate) = tuned(&QIN, self.mode.note(FIGURE[(step / 4) as usize] - 5));
            put(snd, 0.75, rate, -0.15, 0.0);
        }
        if matches!(step % 16, 0 | 3 | 8) {
            put(Snd::Drum, if step % 16 == 0 { 0.85 } else { 0.5 }, 0.66, -0.05, 0.0);
        }
        if layer >= 2 {
            if step % 2 == 1 {
                let (snd, rate) = tuned(&QIN, self.mode.note(FIGURE[(step % 8) as usize]));
                put(snd, 0.32, rate, 0.25, 0.4);
            }
            if matches!(step % 8, 2 | 4 | 7) {
                put(Snd::Rim, 0.28, 1.0, 0.3, 0.0);
            }
        }
        if layer >= 3 {
            // A flute, high and long, and the drum doubled.
            if step % 8 == 0 {
                let (snd, rate) = tuned(&XIAO, self.mode.note([5, 7, 8, 6][(step / 8) as usize]));
                put(snd, 0.3, rate, 0.05, 2.1);
            }
            if matches!(step % 16, 6 | 11 | 14 | 15) {
                put(Snd::Drum, 0.45, 0.95, 0.15, 0.0);
            }
        }
        self.half += 1;
    }

    /// One half beat of the drum, and now and then a low string under it.
    fn strike(&mut self, out: &mut Vec<Note>) {
        let step = self.half % 16;
        let big: &[u32] = if self.guardian { &[0, 3, 4, 8, 11, 12, 14] } else { &[0, 4, 8, 11] };
        let rim: &[u32] = if self.guardian { &[2, 6, 10, 13, 15] } else { &[6, 14] };
        let drum = self.drum;
        let mut hit = |snd: Snd, gain: f32, rate: f32, pan: f32| out.push(Note { snd, rate, gain: gain * drum, pan, delay: 0.0, hold: 0.0, slide: 0.0 });
        if big.contains(&step) {
            let strong = if step % 8 == 0 { 0.8 } else { 0.5 };
            hit(Snd::Drum, strong, if self.guardian { 0.82 } else { 1.0 }, -0.1);
        }
        if rim.contains(&step) {
            hit(Snd::Rim, 0.3, 1.0, 0.25);
        }
        if step % 4 == 2 && self.dice.next() < if self.guardian { 0.8 } else { 0.35 } {
            let degree = [-5, -2, -4, 0][self.pick(4) as usize];
            let (snd, rate) = tuned(&QIN, self.mode.note(degree));
            out.push(Note { snd, rate, gain: 0.4 * drum, pan: 0.1, delay: 0.0, hold: 0.9, slide: 0.0 });
        }
        self.half += 1;
    }

    /// Coming to the title screen, a phrase starts almost at once.
    pub fn at_title(&mut self, title: bool) {
        if title && !self.title {
            self.wait = self.wait.min(1.5);
        }
        self.title = title;
    }

    /// Lets `dt` seconds pass, and says what starts in them.
    pub fn tick(&mut self, dt: f32, out: &mut Vec<Note>) {
        if let Some(layer) = self.boss {
            // Nothing else plays, and nothing at all while it wakes.
            (self.wait, self.drum) = (FIRST, 0.0);
            if layer == 0 {
                (self.beat, self.half) = (0.0, 0);
                return;
            }
            self.beat -= dt;
            if self.beat <= 0.0 {
                self.beat += GUARD_HALF_BEAT;
                self.garden(layer, out);
            }
            return;
        }
        let to = if self.fight { 1.0 } else { 0.0 };
        let step = dt / if self.fight { COMES } else { LEAVES };
        self.drum += (to - self.drum).clamp(-step, step);
        if self.drum > 0.0 {
            self.beat -= dt;
            if self.beat <= 0.0 {
                self.beat += if self.guardian { GUARD_HALF_BEAT } else { HALF_BEAT };
                self.strike(out);
            }
        } else {
            (self.beat, self.half) = (0.0, 0);
        }
        // No tune over a fight.
        self.wait -= dt;
        if self.fight {
            self.wait = self.wait.max(FIRST);
        } else if self.wait <= 0.0 {
            self.phrase(out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every note of a composer over some minutes, with the second at which it starts.
    fn listen(composer: &mut Composer, seconds: f32) -> Vec<(f32, Note)> {
        let (mut heard, mut new) = (Vec::new(), Vec::new());
        for i in 0..(seconds * 20.0) as u32 {
            composer.tick(0.05, &mut new);
            heard.extend(new.drain(..).map(|note| (i as f32 * 0.05 + note.delay, note)));
        }
        heard
    }

    #[test]
    fn phrases_stay_in_the_mode_and_leave_silences() {
        for mode in [GONG, YU, ZHI, SHANG] {
            let heard = listen(&mut Composer::new(3, mode), 600.0);
            assert!(heard.len() > 40, "{} notes in ten minutes", heard.len());
            for (_, note) in &heard {
                let of = QIN.iter().chain(&XIAO).find(|(snd, _)| *snd == note.snd).expect("only string and flute when calm");
                let pitch = of.1 + 12.0 * note.rate.log2();
                let step = (pitch - mode.root).rem_euclid(12.0);
                assert!(mode.steps.iter().any(|s| (s - step).abs() < 0.01 || (s - step).abs() > 11.99), "{pitch} is not in {mode:?}");
            }
            let mut starts: Vec<f32> = heard.iter().map(|(at, _)| *at).collect();
            starts.sort_by(f32::total_cmp);
            let silences = starts.windows(2).filter(|pair| pair[1] - pair[0] > 10.0).count();
            assert!(silences >= 12, "{silences} long silences");
        }
    }

    #[test]
    fn the_title_screen_sings_more() {
        let notes = |title: bool| {
            let mut composer = Composer::new(3, YU);
            composer.at_title(title);
            listen(&mut composer, 300.0).len()
        };
        assert!(notes(true) > notes(false) * 3 / 2);
    }

    #[test]
    fn each_phase_of_the_garden_adds_a_voice_and_waking_is_silent() {
        let mut composer = Composer::new(7, YU);
        composer.fight = true;
        let mut notes = [0; 4];
        for (layer, count) in notes.iter_mut().enumerate() {
            composer.boss = Some(layer as u8);
            *count = listen(&mut composer, 20.0).len();
        }
        assert_eq!(notes[0], 0);
        assert!(notes[1] > 0 && notes[2] > notes[1] && notes[3] > notes[2], "{notes:?}");
    }

    #[test]
    fn the_drum_comes_with_a_fight_and_leaves_after_it() {
        let drums = |heard: &[(f32, Note)]| heard.iter().filter(|(_, note)| note.snd == Snd::Drum).count();
        let mut composer = Composer::new(5, YU);
        assert_eq!(drums(&listen(&mut composer, 30.0)), 0);
        composer.fight = true;
        let fight = drums(&listen(&mut composer, 30.0));
        composer.guardian = true;
        let guardian = drums(&listen(&mut composer, 30.0));
        assert!(fight > 20 && guardian > fight, "{fight} and {guardian}");
        (composer.fight, composer.guardian) = (false, false);
        listen(&mut composer, LEAVES + 1.0);
        assert_eq!(drums(&listen(&mut composer, 30.0)), 0);
    }
}
