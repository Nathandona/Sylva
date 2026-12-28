//! Mixes what is heard into one stream of two channels: the sounds, the loops of the place and
//! the music, with a little room around them. The game sends it `Cmd`s, and the audio thread
//! asks it for one pair of samples at a time. No Bevy here.

use crate::music::{self, Composer, Mode, Note, YU};
use crate::synth::{BEDS, Bank, Bed, Dice, RATE, Snd};
use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};

/// Sounds and notes heard at once. Beyond that the least one is cut short.
pub const VOICES: usize = 28;
/// Those that are fading out do not count, within reason.
const LEAVING: usize = 8;
/// How many of one kind, so that a crowd does not become a wall of one sound.
const ALIKE: usize = 4;
/// Seconds over which a voice that is cut fades, so that it does not click.
const CUT: f32 = 0.006;
/// Seconds over which a note that is let go fades.
const RELEASE: f32 = 0.35;
/// Seconds in which the loops of the place go two thirds of the way to where they should be.
const BED_EASE: f32 = 1.2;
/// Room kept below full scale, and the level from which peaks are rounded off.
const MASTER: f32 = 1.3;
const KNEE: f32 = 0.7;
const CEILING: f32 = 0.95;
/// How often, in samples, the music is asked what comes next.
const TICK: u32 = 512;

/// One sound asked for.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub snd: Snd,
    pub take: u32,
    pub gain: f32,
    /// -1 is left, 1 is right.
    pub pan: f32,
    /// Highs above this many hertz are lost on the way.
    pub cutoff: f32,
    pub rate: f32,
    /// Who keeps their place when too many are heard: 0 to 3.
    pub rank: u8,
}

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Play(Play),
    /// How loud each loop of the place should be, in the order of `BEDS`.
    Beds([f32; BEDS.len()]),
    /// All, effects, music: 0 to 1.
    Volumes(f32, f32, f32),
    Music { mode: Mode, fight: bool, guardian: bool, boss: Option<u8>, title: bool },
}

struct Voice {
    snd: Snd,
    take: u32,
    at: f64,
    rate: f32,
    left: f32,
    right: f32,
    /// Share of the way to the new sample that the filter goes: 1 lets all through.
    soften: f32,
    soft: f32,
    rank: u8,
    music: bool,
    /// Samples before it starts, before it is let go (0 never), and since it started.
    delay: u32,
    hold: u32,
    age: u32,
    /// A slide into the pitch that fades.
    slide: f32,
    /// 1, then down to 0 by `fades` a sample once cut.
    level: f32,
    fades: f32,
}

/// A small room: four echoes that go round, then two that blur them, for each ear.
struct Room {
    echoes: [[(Vec<f32>, usize, f32); 4]; 2],
    blurs: [[(Vec<f32>, usize); 2]; 2],
}

impl Room {
    fn new() -> Self {
        let line = |long: usize| vec![0.0; long];
        Self {
            echoes: [0, 17].map(|side| [810, 983, 1082, 1174].map(|long| (line(long + side), 0, 0.0))),
            blurs: [0, 17].map(|side| [403, 320].map(|long| (line(long + side), 0))),
        }
    }

    fn step(&mut self, input: f32) -> [f32; 2] {
        std::array::from_fn(|ear| {
            let mut out = 0.0;
            for (line, at, soft) in &mut self.echoes[ear] {
                let back = line[*at];
                *soft += (back - *soft) * 0.6;
                line[*at] = input + *soft * 0.8;
                *at = (*at + 1) % line.len();
                out += back * 0.25;
            }
            for (line, at) in &mut self.blurs[ear] {
                let back = line[*at];
                let through = out + back * 0.5;
                line[*at] = through;
                *at = (*at + 1) % line.len();
                out = back - through * 0.5;
            }
            out
        })
    }
}

pub struct Mixer {
    /// Empty until the sounds have been built.
    bank: Arc<OnceLock<Bank>>,
    voices: Vec<Voice>,
    /// For each loop: where it is, how loud it is, how loud it should be.
    beds: [(usize, f32, f32); BEDS.len()],
    /// All, effects, music, as they are and as they should be.
    volumes: [f32; 3],
    wanted: [f32; 3],
    composer: Composer,
    notes: Vec<Note>,
    room: Room,
    clock: u32,
    dice: Dice,
}

/// Rounds off what would go over full scale.
fn limit(sample: f32) -> f32 {
    let over = sample.abs() - KNEE;
    if over <= 0.0 { sample } else { (KNEE + (CEILING - KNEE) * (over / (CEILING - KNEE)).tanh()).copysign(sample) }
}

impl Mixer {
    pub fn new(bank: Arc<OnceLock<Bank>>, seed: u32) -> Self {
        Self {
            bank,
            voices: Vec::with_capacity(VOICES + LEAVING),
            // Each loop starts somewhere else, so that they do not come round together.
            beds: std::array::from_fn(|i| (i * 37_000, 0.0, 0.0)),
            volumes: [0.0; 3],
            wanted: [0.8, 0.9, 0.7],
            composer: Composer::new(seed, YU),
            notes: Vec::new(),
            room: Room::new(),
            clock: 0,
            dice: Dice::new(seed ^ 0x51),
        }
    }

    /// How many are heard now, those that fade out aside.
    pub fn voices(&self) -> usize {
        self.voices.iter().filter(|voice| voice.fades == 0.0).count()
    }

    pub fn apply(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Play(play) => {
                let cutoff = play.cutoff;
                let soften = if cutoff >= 12_000.0 { 1.0 } else { 1.0 - (-2.0 * PI * cutoff / RATE).exp() };
                let (right, left) = ((play.pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0).sin_cos();
                self.add(Voice {
                    snd: play.snd, take: play.take, at: 0.0, rate: play.rate, left: left * play.gain, right: right * play.gain,
                    soften, soft: 0.0, rank: play.rank, music: false, delay: 0, hold: 0, age: 0, slide: 0.0, level: 1.0, fades: 0.0,
                });
            }
            Cmd::Beds(gains) => self.beds.iter_mut().zip(gains).for_each(|(bed, gain)| bed.2 = gain.clamp(0.0, 1.0)),
            Cmd::Volumes(all, effects, music) => self.wanted = [all, effects, music].map(|v| v.clamp(0.0, 1.0)),
            Cmd::Music { mode, fight, guardian, boss, title } => {
                (self.composer.mode, self.composer.fight, self.composer.guardian, self.composer.boss) = (mode, fight, guardian, boss);
                self.composer.at_title(title);
            }
        }
    }

    fn add(&mut self, voice: Voice) {
        let cut = 1.0 / (CUT * RATE);
        let alike = self.voices.iter().filter(|other| other.snd == voice.snd && other.fades == 0.0 && other.music == voice.music).count();
        // The one that matters least, and among those the oldest.
        let least = |voices: &[Voice], only: Option<Snd>| {
            let all = voices.iter().enumerate().filter(|(_, other)| other.fades == 0.0 && only.is_none_or(|snd| other.snd == snd));
            all.min_by_key(|(_, other)| (other.rank, u32::MAX - other.age)).map(|(i, other)| (i, other.rank))
        };
        if alike >= ALIKE && !voice.music {
            if let Some((i, _)) = least(&self.voices, Some(voice.snd)) {
                self.voices[i].fades = cut;
            }
        } else if self.voices() >= VOICES {
            match least(&self.voices, None) {
                Some((i, rank)) if rank <= voice.rank => self.voices[i].fades = cut,
                _ => return,
            }
        }
        // Room is made by dropping the one that has nearly faded out.
        if self.voices.len() >= VOICES + LEAVING {
            let fading = self.voices.iter().enumerate().filter(|(_, other)| other.fades > 0.0);
            let Some((gone, _)) = fading.min_by(|a, b| a.1.level.total_cmp(&b.1.level)) else { return };
            self.voices.swap_remove(gone);
        }
        self.voices.push(voice);
    }

    fn note(&mut self, note: Note) {
        let (right, left) = ((note.pan + 1.0) * PI / 4.0).sin_cos();
        let take = (self.dice.next() * 4.0) as u32;
        self.add(Voice {
            snd: note.snd, take, at: 0.0, rate: note.rate, left: left * note.gain * music::LOUD, right: right * note.gain * music::LOUD, soften: 1.0, soft: 0.0,
            rank: 1, music: true, delay: (note.delay * RATE) as u32, hold: (note.hold * RATE) as u32, age: 0, slide: note.slide, level: 1.0, fades: 0.0,
        });
    }

    /// The next pair of samples.
    pub fn frame(&mut self) -> [f32; 2] {
        // A handle of its own, so that voices can be changed while it is read.
        let bank = self.bank.clone();
        let Some(bank) = bank.get() else { return [0.0; 2] };
        if self.clock == 0 {
            let mut notes = std::mem::take(&mut self.notes);
            self.composer.tick(TICK as f32 / RATE, &mut notes);
            notes.drain(..).for_each(|note| self.note(note));
            self.notes = notes;
        }
        self.clock = (self.clock + 1) % TICK;
        // Volumes follow their sliders without a jump.
        for (now, wanted) in self.volumes.iter_mut().zip(self.wanted) {
            *now += (wanted - *now) * (1.0 / (0.05 * RATE));
        }
        // By squares, so that the slider sounds even to the ear.
        let [all, effects, music] = self.volumes.map(|v| v * v);
        let mut dry = [0.0f32; 2];
        let mut echo = 0.0;
        for voice in &mut self.voices {
            if voice.delay > 0 {
                voice.delay -= 1;
                continue;
            }
            let buffer = bank.sound(voice.snd, voice.take);
            let i = voice.at as usize;
            if i + 1 >= buffer.len() {
                voice.level = 0.0;
                continue;
            }
            let part = (voice.at - i as f64) as f32;
            let sample = (buffer[i] as f32 * (1.0 - part) + buffer[i + 1] as f32 * part) / i16::MAX as f32;
            voice.soft += (sample - voice.soft) * voice.soften;
            let sample = voice.soft * voice.level * if voice.music { music } else { effects };
            dry[0] += sample * voice.left;
            dry[1] += sample * voice.right;
            echo += sample * if voice.music { 0.35 } else { 0.07 };
            // The slide is nearly gone after a quarter of a second.
            voice.slide *= 1.0 - 12.0 / RATE;
            voice.at += (voice.rate * (1.0 + voice.slide)) as f64;
            voice.age += 1;
            if voice.fades == 0.0 && voice.hold > 0 && voice.age >= voice.hold {
                voice.fades = 1.0 / (RELEASE * RATE);
            }
            voice.level -= voice.fades;
        }
        self.voices.retain(|voice| voice.level > 0.0);
        for ((at, now, wanted), which) in self.beds.iter_mut().zip(BEDS) {
            // What hurts is heard at once.
            let ease = if which == Bed::Storm { BED_EASE / 4.0 } else { BED_EASE };
            *now += (*wanted - *now) * (1.0 / (ease * RATE));
            let buffer = bank.bed(which);
            *at = (*at + 1) % buffer.len();
            if *now < 1e-4 {
                continue;
            }
            // The other ear hears it half a loop later, which spreads it wide.
            let level = *now * effects * loudness(which) / i16::MAX as f32;
            dry[0] += buffer[*at] as f32 * level;
            dry[1] += buffer[(*at + buffer.len() / 2) % buffer.len()] as f32 * level;
        }
        let wet = self.room.step(echo);
        [0, 1].map(|ear| limit((dry[ear] + wet[ear]) * all * MASTER))
    }
}

/// How loud each loop is at its fullest.
fn loudness(bed: Bed) -> f32 {
    match bed {
        Bed::Wind => 0.2,
        Bed::Heights => 0.22,
        Bed::Leaves => 0.14,
        Bed::Water => 0.22,
        Bed::Rain => 0.26,
        Bed::Crickets => 0.07,
        Bed::Light => 0.1,
        Bed::Roots => 0.25,
        Bed::Storm => 0.32,
        Bed::Glide => 0.26,
        Bed::Drips => 0.17,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer() -> Mixer {
        static BANK: OnceLock<Arc<OnceLock<Bank>>> = OnceLock::new();
        let bank = BANK.get_or_init(|| Arc::new(OnceLock::from(Bank::build()))).clone();
        Mixer::new(bank, 1)
    }

    fn play(snd: Snd, rank: u8) -> Cmd {
        Cmd::Play(Play { snd, take: 0, gain: 1.0, pan: 0.0, cutoff: 20_000.0, rate: 1.0, rank })
    }

    #[test]
    fn voices_are_few_and_the_weighty_keep_their_place() {
        let mut mixer = mixer();
        for snd in Snd::ALL.iter().take(VOICES * 2) {
            mixer.apply(play(*snd, 1));
        }
        assert_eq!(mixer.voices(), VOICES);
        mixer.apply(play(Snd::Warn, 3));
        mixer.apply(play(Snd::Grass, 0));
        assert!(mixer.voices.iter().any(|voice| voice.snd == Snd::Warn && voice.fades == 0.0));
        assert!(mixer.voices.iter().all(|voice| voice.snd != Snd::Grass), "a step does not cut anything");
        assert!(mixer.voices.len() <= VOICES + LEAVING);
    }

    #[test]
    fn a_crowd_does_not_clip_or_click() {
        let mut mixer = mixer();
        mixer.apply(Cmd::Volumes(1.0, 1.0, 1.0));
        mixer.apply(Cmd::Beds([1.0; BEDS.len()]));
        let (mut peak, mut jump, mut before) = (0.0f32, 0.0f32, 0.0);
        for i in 0..(RATE as usize * 3) {
            if i % 2000 == 0 {
                for snd in [Snd::HitKill, Snd::HitHeavy, Snd::Boom, Snd::Firestorm, Snd::Slam] {
                    mixer.apply(play(snd, 2));
                }
            }
            let [left, right] = mixer.frame();
            peak = peak.max(left.abs()).max(right.abs());
            jump = jump.max((left - before).abs());
            before = left;
        }
        assert!(peak <= CEILING, "{peak}");
        assert!(jump < 0.7, "a jump of {jump}");
    }

    #[test]
    fn silence_stays_silent_and_volumes_are_heard() {
        let mut mixer = mixer();
        let loud = |mixer: &mut Mixer, volumes: (f32, f32)| {
            mixer.apply(Cmd::Volumes(volumes.0, volumes.1, 0.0));
            (0..RATE as usize / 2).for_each(|_| {
                mixer.frame();
            });
            mixer.apply(play(Snd::HitHeavy, 2));
            (0..RATE as usize / 2).map(|_| mixer.frame()[0].abs()).fold(0.0, f32::max)
        };
        let full = loud(&mut mixer, (1.0, 1.0));
        assert!(full > 0.1, "{full}");
        assert!(loud(&mut mixer, (0.5, 1.0)) < full * 0.4);
        assert!(loud(&mut mixer, (1.0, 0.0)) < 1e-3);
    }
}
