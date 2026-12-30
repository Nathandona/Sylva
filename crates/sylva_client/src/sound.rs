//! What is heard. Reads what the simulation says and does, and what the hero and the boards do,
//! and asks `mixer.rs` for the sounds, placed by where they are and by where the camera looks.
//! It decides nothing: with no audio device, the game runs exactly the same.

use crate::spells::{bark, cinders, double, grasp, hail, meteor, sleeping, step, swarm, updraft};
use crate::{
    camera::Orbit,
    hero::Hero,
    journey::AtTitle,
    title::Front,
    menu::Menu,
    mixer::{Cmd, Mixer, Play},
    music::{self, Mode},
    settings::{Do, Settings},
    synth::{BEDS, Bank, Bed, Dice, RATE, Snd},
};
use bevy::{
    audio::{AddAudioSource, AudioPlayer, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source},
    ecs::system::SystemParam,
    platform::collections::HashMap,
    prelude::*,
    reflect::TypePath,
};
use std::{
    f32::consts::PI,
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};
use sylva_sim::tracks::{Beast, Doing};
use sylva_sim::places::{mine::Lamps, nest::Rattled, temple::{Flow, Sluice}};
use sylva_sim::named::{Chime, Chimed};
use sylva_sim::{
    skills::Spell,
    book::Discovered,
    trials::{Called, Over},
    shield::{Guarded, Stopped},
    Body, Place, Player,
    canyon::Vent,
    fungal::Cloud,
    clouds::{Tide, WAITS},
    forest::{SPOKE, Spoke, Tell, Turned, tell},
    risk::{Flasks, Remnants, Rested, Revived},
    arms::{Arms, Attack, Seed, Shape, Weapon},
    fight::{Fighter, Side, Struck, Vitals},
    finds::{Lantern, Solved},
    foe::Foe,
    gardener::{Gardener, Hex, HexKind, Stroke, Work},
    hours::Clock,
    loot::{Chest, Picked},
    magic::{Blast, Burst, Fizzled},
    region::{Gave, Planted, Regions},
    spell::{Dodged, Field, Kind, Reacted, Reaction, Refused, Returned, Spelled},
    wild::{Fell, Reached, Travelled},
};
use sylva_worldgen::{Biome, Dweller, terrain::WATER_LEVEL};

/// Beyond this many metres nothing is heard, and at this many a sound has half its strength.
const FARTHEST: f32 = 45.0;
const HALF_AT: f32 = 9.0;
/// Highs that are left close by, and the least that is left of them far away.
const BRIGHTEST: f32 = 14_000.0;
const DULLEST: f32 = 900.0;
/// How far left or right a sound can be.
const WIDEST: f32 = 0.85;
/// Seconds between two swallows.
const SWALLOW: f32 = 0.3;
/// Seconds between two grains of a held warning, and how long before the blow it lands.
const GRAIN: f32 = 0.18;
const LANDS_EARLY: f32 = 0.04;
/// From how far the light of a fall and the walls of roots are heard, in metres.
const LIGHT_HEARD: f32 = 14.0;
const ROOTS_HEARD: f32 = 14.0;
/// Seconds between two warnings, so that a crowd does not knock without end.
const WARN_REST: f32 = 0.35;
/// An enemy this far from the hero can be heard winding up, whatever it means to do.
const HEARD: f32 = 22.0;
/// How close a foe that swings or a blow given keeps the drum going, and for how long after.
const FIGHT_NEAR: f32 = 16.0;
const FIGHT_LASTS: f32 = 5.0;
/// Seconds between two looks at the land around, for what is heard of it.
const LOOKS: f32 = 0.25;
/// What may wait for the audio thread. More than that is dropped, such as with no device.
const QUEUE: usize = 256;

/// Where the sounds go: to the speakers, or nowhere but counted, to measure them.
pub struct SoundPlugin {
    pub counted: bool,
}

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let (send, asked) = mpsc::sync_channel(QUEUE);
        let bank = Arc::new(OnceLock::new());
        let mixer = Mixer::new(bank.clone(), 7);
        let player = Booth { mixer, asked };
        app.insert_resource(Out { send, dice: Dice::new(11) })
            .init_resource::<Listener>()
            .add_systems(PostUpdate, listen.after(TransformSystems::Propagate))
            .add_systems(Update, (blows, finds, temples, threats, ground, garden, colossus, feet, places, boards, titles, stakes, ambience, crossing, items, springs, beasts, shrines));
        if self.counted {
            // Built at once, so that the measure covers the whole game.
            let since = Instant::now();
            let built = bank.get_or_init(Bank::build);
            println!("sound: {:.1} MB of buffers, built in {:.0} ms", built.bytes() as f32 / 1e6, since.elapsed().as_secs_f32() * 1000.0);
            app.insert_resource(Counter { player: Mutex::new(player), owed: 0.0, frames: 0, spent: Duration::ZERO, voices: 0, peak: 0.0 })
                .add_systems(Last, count);
        } else {
            std::thread::spawn(move || drop(bank.set(Bank::build())));
            app.add_audio_source::<Stream>();
            let stream = app.world_mut().resource_mut::<Assets<Stream>>().add(Stream(Mutex::new(Some(player))));
            app.add_systems(Startup, move |mut commands: Commands| {
                commands.spawn((AudioPlayer(stream.clone()), PlaybackSettings::ONCE));
            });
        }
    }
}

/// The mixer and what it was asked for, which live on the audio thread.
struct Booth {
    mixer: Mixer,
    asked: mpsc::Receiver<Cmd>,
}

impl Booth {
    fn heed(&mut self) {
        while let Ok(cmd) = self.asked.try_recv() {
            self.mixer.apply(cmd);
        }
    }
}

/// The one sound that Bevy plays: it never ends.
#[derive(Asset, TypePath)]
struct Stream(Mutex<Option<Booth>>);

struct Feed {
    player: Option<Booth>,
    pair: [f32; 2],
    ear: usize,
    frames: u32,
}

impl Iterator for Feed {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.ear == 0 {
            self.pair = self.player.as_mut().map_or([0.0; 2], |player| {
                if self.frames % 128 == 0 {
                    player.heed();
                }
                player.mixer.frame()
            });
            self.frames = self.frames.wrapping_add(1);
        }
        let sample = self.pair[self.ear];
        self.ear ^= 1;
        Some(sample)
    }
}

impl Source for Feed {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("two ears")
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE as u32).expect("a rate")
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Stream {
    type Decoder = Feed;

    fn decoder(&self) -> Feed {
        let player = self.0.lock().ok().and_then(|mut player| player.take());
        Feed { player, pair: [0.0; 2], ear: 0, frames: 0 }
    }
}

/// In place of the speakers: mixes what a sixtieth of a second would, and times it.
#[derive(Resource)]
struct Counter {
    player: Mutex<Booth>,
    owed: f32,
    frames: u64,
    spent: Duration,
    voices: usize,
    peak: f32,
}

fn count(mut counter: ResMut<Counter>, mut exits: MessageReader<AppExit>) {
    let counter = &mut *counter;
    let player = counter.player.get_mut().expect("only this thread");
    let since = Instant::now();
    player.heed();
    counter.voices = counter.voices.max(player.mixer.voices());
    counter.owed += RATE / 60.0;
    while counter.owed >= 1.0 {
        let [left, right] = player.mixer.frame();
        counter.peak = counter.peak.max(left.abs()).max(right.abs());
        counter.owed -= 1.0;
        counter.frames += 1;
    }
    counter.spent += since.elapsed();
    if exits.read().next().is_some() {
        let heard = counter.frames as f32 / RATE;
        let spent = counter.spent.as_secs_f32();
        println!("sound: {heard:.0} s mixed in {:.0} ms ({:.2}% of one core), at most {} voices, loudest sample {:.2}", spent * 1000.0, spent / heard * 100.0, counter.voices, counter.peak);
    }
}

/// How the client asks for sounds.
#[derive(Resource)]
struct Out {
    send: mpsc::SyncSender<Cmd>,
    dice: Dice,
}

impl Out {
    fn tell(&self, cmd: Cmd) {
        // Full only when nobody listens.
        let _ = self.send.try_send(cmd);
    }

    /// Never quite the same twice.
    fn play(&mut self, snd: Snd, gain: f32, pan: f32, cutoff: f32, rate: f32, rank: u8) {
        let take = (self.dice.next() * snd.takes() as f32) as u32;
        let (gain, rate) = (gain * self.dice.between(0.9, 1.08), rate * self.dice.between(0.96, 1.04));
        self.tell(Cmd::Play(Play { snd, take, gain, pan, cutoff, rate, rank }));
    }
}

/// Where one listens from: the hero's place, turned like the camera.
#[derive(Resource, Default)]
struct Listener {
    at: Vec3,
    camera: Vec3,
    right: Vec3,
    ahead: Vec3,
    /// Half of what is seen from side to side, as a tangent.
    half_wide: f32,
    hero: Option<Entity>,
}

impl Listener {
    /// How loud, how far to a side and how bright something at `at` is, if it is heard at all.
    fn place(&self, at: Vec3) -> Option<(f32, f32, f32)> {
        let way = at - self.at;
        let far = way.length();
        (far < FARTHEST).then(|| {
            let loud = 1.0 / (1.0 + (far / HALF_AT).powi(2));
            let side = way.dot(self.right) / far.max(0.01);
            // Close by, everything comes from the middle.
            let pan = side * WIDEST * (far / 3.0).min(1.0);
            let behind = if way.dot(self.ahead) < 0.0 && far > 2.0 { 0.55 } else { 1.0 };
            (loud, pan, (BRIGHTEST / (1.0 + far / 7.0) * behind).max(DULLEST))
        })
    }

    /// Whether a point is on the screen, roughly: walls aside.
    fn sees(&self, at: Vec3) -> bool {
        let way = (at - self.camera).with_y(0.0);
        let ahead = way.dot(self.ahead);
        ahead > 0.0 && way.dot(self.right).abs() < ahead * self.half_wide
    }
}

fn listen(
    me: Res<crate::Me>,
    mut listener: ResMut<Listener>,
    heroes: Query<(Entity, &Player, &Body)>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    orbit: Res<Orbit>,
) {
    let (transform, projection) = *camera;
    listener.camera = transform.translation;
    let turn = Quat::from_rotation_y(orbit.yaw);
    (listener.ahead, listener.right) = (turn * Vec3::NEG_Z, turn * Vec3::X);
    listener.half_wide = match projection {
        Projection::Perspective(lens) => (lens.fov / 2.0).tan() * lens.aspect_ratio,
        _ => 1.0,
    };
    if let Some((hero, _, body)) = heroes.iter().find(|(_, player, _)| **player == me.0) {
        (listener.hero, listener.at) = (Some(hero), body.at);
    }
}

/// The two things every sound system needs.
#[derive(SystemParam)]
struct Ears<'w> {
    out: ResMut<'w, Out>,
    listener: Res<'w, Listener>,
}

impl Ears<'_> {
    /// Something that happens somewhere.
    fn at(&mut self, snd: Snd, at: Vec3, gain: f32, rate: f32, rank: u8) {
        if let Some((loud, pan, cutoff)) = self.listener.place(at) {
            self.out.play(snd, gain * loud, pan, cutoff, rate, rank);
        }
    }

    /// Something that is the player's own, or of the whole place: in the middle, as it is.
    fn here(&mut self, snd: Snd, gain: f32, rate: f32, rank: u8) {
        self.out.play(snd, gain, 0.0, BRIGHTEST * 2.0, rate, rank);
    }

    /// Placed, unless it is the player's own.
    fn of(&mut self, who: Entity, snd: Snd, at: Vec3, gain: f32, rank: u8) {
        if self.listener.hero == Some(who) {
            self.here(snd, gain, 1.0, rank);
        } else {
            self.at(snd, at, gain, 1.0, rank);
        }
    }
}

fn voice_of(seed: Seed) -> Snd {
    match seed {
        Seed::Frost => Snd::Frost,
        Seed::Thorn => Snd::Thorn,
        Seed::Bloom => Snd::Bloom,
        Seed::Ember => Snd::Ember,
        Seed::Gale => Snd::Gale,
    }
}

/// What a foe is made of adds to the sound of a blow on it.
fn made_of(dweller: Dweller) -> Option<Snd> {
    match dweller {
        Dweller::Boulder | Dweller::Lion | Dweller::Lizard | Dweller::Scorpion | Dweller::Mantis => Some(Snd::Stone),
        Dweller::Bell => Some(Snd::Bronze),
        _ => None,
    }
}

/// Each seed casts its own spell, and another one with each weapon. The learnt ones sound the same
/// in every hand.
fn spell_of(spell: Spell, weapon: Weapon) -> Snd {
    match spell {
        Spell::Swarm => return swarm::SOUND,
        Spell::Sleeping => return sleeping::SOUND,
        Spell::Cinders => return cinders::SOUND,
        Spell::Meteor => return meteor::SOUND,
        Spell::Hail => return hail::SOUND,
        Spell::Double => return double::SOUND,
        Spell::Bark => return bark::SOUND,
        Spell::Roots => return grasp::SOUND,
        Spell::Step => return step::SOUND,
        Spell::Updraft => return updraft::SOUND,
        _ => {}
    }
    let [staff, blade, knight] = match spell.seed() {
        Seed::Frost => [Snd::StaffFrost, Snd::BladeFrost, Snd::KnightFrost],
        Seed::Thorn => [Snd::StaffThorn, Snd::BladeThorn, Snd::KnightThorn],
        Seed::Bloom => [Snd::StaffBloom, Snd::BladeBloom, Snd::KnightBloom],
        Seed::Ember => [Snd::StaffEmber, Snd::BladeEmber, Snd::KnightEmber],
        Seed::Gale => [Snd::StaffGale, Snd::BladeGale, Snd::KnightGale],
    };
    match weapon {
        Weapon::Daggers => blade,
        Weapon::Sword => knight,
        _ => staff,
    }
}

/// The one warning of each sign, the same for every enemy that shows it. The second of a pair has
/// its own, and a held blow swells before it lands.
fn warning(attack: Attack) -> Option<Snd> {
    Some(match tell(attack)? {
        Tell::Sweep => Snd::Sweep,
        Tell::Delayed => Snd::Hold,
        Tell::Combo if matches!(attack, Attack::Respit | Attack::Redart | Attack::Rake | Attack::Backswing) => Snd::ComboNext,
        Tell::Combo => Snd::Combo,
        Tell::Ring => Snd::Ring,
    })
}

/// How an attack that takes its time is announced, when it is seen.
fn omen(attack: Attack) -> Snd {
    match attack {
        Attack::Sting => Snd::Rattle,
        Attack::Burrow | Attack::Upheaval => Snd::Rumble,
        Attack::Coals | Attack::Scour => Snd::Whirl,
        Attack::Puff | Attack::Lob => Snd::Swell,
        Attack::Clamp | Attack::Stamp => Snd::Creak,
        Attack::Dazzle | Attack::Tendril => Snd::Lure,
        Attack::Buffet | Attack::Swoop | Attack::Scales | Attack::Downpour => Snd::Flutter,
        _ => Snd::Telegraph,
    }
}

fn blows(
    mut ears: Ears,
    mut struck: MessageReader<Struck>,
    mut spelled: MessageReader<Spelled>,
    mut refused: MessageReader<Refused>,
    mut reacted: MessageReader<Reacted>,
    mut dodged: MessageReader<Dodged>,
    mut returned: MessageReader<Returned>,
    mut bursts: MessageReader<Burst>,
    mut fizzled: MessageReader<Fizzled>,
    victims: Query<(&Fighter, Option<&Foe>)>,
    mut guarded: MessageReader<Guarded>,
) {
    for stop in guarded.read() {
        let (snd, gain) = match stop.how {
            Stopped::Block => (Snd::Block, 0.85),
            Stopped::Parry => (Snd::Parry, 1.0),
            Stopped::Broke => (Snd::GuardBreak, 0.9),
        };
        ears.of(stop.by, snd, stop.at, gain, 3);
    }
    for blow in struck.read() {
        // Stopped by a shield: already heard above.
        if blow.attack == Attack::Warded {
            continue;
        }
        let Ok((fighter, foe)) = victims.get(blow.victim) else { continue };
        if fighter.side == Side::Heroes {
            ears.of(blow.victim, Snd::Hurt, blow.at, 0.9, 3);
            continue;
        }
        let dealt = blow.attack.blow();
        let heavy = dealt.damage >= 14.0 || dealt.staggers || blow.behind;
        let (snd, gain) = match () {
            _ if blow.deadly => (Snd::HitKill, 1.0),
            _ if heavy => (Snd::HitHeavy, 0.9),
            _ => (Snd::HitLight, 0.7),
        };
        ears.at(snd, blow.at, gain, 1.0, 2);
        if let Some(layer) = foe.and_then(|foe| made_of(foe.0)) {
            ears.at(layer, blow.at, gain * 0.45, 1.0, 1);
        }
        for seed in Seed::ALL.into_iter().filter(|seed| blow.seeds.has(*seed)) {
            ears.at(voice_of(seed), blow.at, 0.35, 1.0, 1);
        }
    }
    for spell in spelled.read() {
        ears.of(spell.by, spell_of(spell.spell, spell.weapon), spell.at, 0.9, 3);
        // The effort of it: daggers are quick and high, the staff is deep.
        ears.at(Snd::Heave, spell.at, 0.45, match spell.weapon {
            Weapon::Daggers => 1.5,
            Weapon::Sword => 0.85,
            _ => 1.0,
        }, 1);
    }
    for no in refused.read() {
        if ears.listener.hero == Some(no.by) {
            ears.here(Snd::Refused, 0.6, 1.0, 2);
        }
    }
    for news in reacted.read() {
        let snd = match news.kind {
            Reaction::Shatter => Snd::Shatter,
            Reaction::Ignite => Snd::Ignite,
            Reaction::Firestorm => Snd::Firestorm,
            Reaction::Slam => Snd::Slam,
        };
        ears.at(snd, news.at, 1.0, 1.0, 3);
    }
    for dodge in dodged.read() {
        ears.of(dodge.by, Snd::Dodge, dodge.at, 0.75, 3);
    }
    for shot in returned.read() {
        ears.at(Snd::Return, shot.at, 0.85, 1.0, 3);
    }
    for burst in bursts.read() {
        ears.at(Snd::Boom, burst.at, if burst.strong { 1.0 } else { 0.55 }, if burst.strong { 0.9 } else { 1.2 }, 2);
    }
    for puff in fizzled.read() {
        ears.at(Snd::Fizzle, puff.at, 0.3, 1.0, 0);
    }
}

fn finds(
    mut ears: Ears,
    mut picked: MessageReader<Picked>,
    mut planted: MessageReader<Planted>,
    mut reached: MessageReader<Reached>,
    mut fell: MessageReader<Fell>,
    mut travelled: MessageReader<Travelled>,
    mut solved: MessageReader<Solved>,
    mut given: MessageReader<Gave>,
    (mut called, mut over): (MessageReader<Called>, MessageReader<Over>),
) {
    // A low call, then what came of it.
    for _ in called.read() {
        ears.here(Snd::Planted, 0.7, 0.7, 3);
    }
    for news in over.read() {
        ears.here(if news.won { Snd::Reached } else { Snd::Planted }, 0.7, if news.won { 0.9 } else { 0.5 }, 3);
    }
    // Smaller than a planting: the land stays as it is.
    for news in given.read() {
        ears.here(Snd::Planted, 0.55, 1.25, 3);
        ears.here(voice_of(news.seed), 0.5, 0.9, 3);
    }
    for find in picked.read() {
        ears.of(find.by, Snd::Pick, find.at, if find.new { 0.7 } else { 0.4 }, 2);
    }
    for news in planted.read() {
        ears.here(Snd::Planted, 0.9, 1.0, 3);
        ears.here(voice_of(news.seed), 0.6, 0.8, 3);
    }
    for news in reached.read() {
        if ears.listener.hero == Some(news.by) {
            ears.here(Snd::Reached, 0.55, 1.0, 2);
        }
    }
    for fall in fell.read() {
        ears.of(fall.who, Snd::Fell, fall.at, 0.8, 2);
    }
    for news in travelled.read() {
        if ears.listener.hero == Some(news.by) {
            ears.here(Snd::Travel, 0.7, 1.0, 2);
        }
    }
    for news in solved.read() {
        ears.at(Snd::Solved, news.at, 0.9, 1.0, 2);
    }
}

/// What a cursed shrine does, read from what everyone is told of it.
fn shrines(mut ears: Ears, shrines: Query<(Entity, &sylva_sim::shrine::Shrine)>, mut before: Local<HashMap<Entity, sylva_sim::shrine::Shrine>>) {
    use sylva_sim::shrine::Stage;
    for (entity, now) in &shrines {
        let Some(was) = before.insert(entity, now.clone()) else { continue };
        let at = now.at + Vec3::Y;
        if now.lit > was.lit && now.stage == Stage::Fighting {
            ears.at(Snd::Cursed, at, 1.0, 1.0 - 0.08 * (now.lit - 1) as f32, 3);
            ears.at(Snd::Ignite, at, 0.7, 0.8, 2);
        }
        // Each mark that leaves the ground, one that climbs out of it.
        for one in was.rising.iter().filter(|one| !now.rising.iter().any(|other| other.when == one.when)) {
            if now.stage == Stage::Fighting {
                ears.at(Snd::Split, one.at, 0.8, 1.0, 2);
            }
        }
        for one in now.rising.iter().filter(|one| !was.rising.iter().any(|other| other.when == one.when)).take(1) {
            ears.at(Snd::Rumble, one.at, 0.7, 0.8, 2);
        }
        match (was.stage, now.stage) {
            (Stage::Fighting, Stage::Calm) => ears.at(Snd::Hushed, at, 1.0, 1.0, 3),
            (Stage::Fighting | Stage::Calm, Stage::Asleep | Stage::Ready) => ears.at(Snd::Snuffed, at, 1.0, 1.0, 3),
            (Stage::Asleep, Stage::Ready) => ears.at(Snd::Wakes, at, 0.9, 1.0, 2),
            (_, Stage::Spent) if was.stage != Stage::Spent => ears.at(Snd::Chest, at, 1.0, 0.75, 3),
            _ => {}
        }
    }
    before.retain(|entity, _| shrines.contains(*entity));
}

/// A soft cap of the giant mushroom throws somebody.
fn springs(mut ears: Ears, heroes: Query<(Entity, &sylva_sim::Body), With<sylva_sim::Player>>, mut rose: Local<HashMap<Entity, f32>>) {
    for (who, body) in &heroes {
        let was = rose.insert(who, body.velocity.y);
        if body.sprung && was.is_some_and(|was| body.velocity.y > was + 8.0) {
            ears.of(who, Snd::Spring, body.at, 0.85, 2);
        }
    }
}

/// A wheel that turns and the water that follows, a pad that is pushed: heard where they are.
fn temples(mut ears: Ears, place: Res<Place>, temples: Query<(Entity, &Sluice, &Flow)>, mut before: Local<HashMap<Entity, Sluice>>, mut rattled: MessageReader<Rattled>, mines: Query<(Entity, &Lamps)>, mut burnt: Local<HashMap<Entity, u32>>, regions: Res<Regions>, mut roped: Local<Option<std::collections::BTreeSet<(i32, i32)>>>) {
    // A rope bridge that runs out and drops into place.
    if let Some(was) = roped.as_ref() {
        for (x, y) in regions.roped.difference(was) {
            let Some(great) = place.0.site(sylva_worldgen::RegionId::new(*x, *y)).and_then(|site| site.great.as_deref()) else { continue };
            let at = sylva_worldgen::bridge::post(great);
            ears.at(Snd::Wheel, at, 1.0, 0.8, 2);
            ears.at(Snd::Stone, at, 0.9, 0.6, 2);
        }
    }
    *roped = Some(regions.roped.clone());
    // A lamp of a mine that catches, or goes out.
    for (entity, lamps) in &mines {
        let Some(was) = burnt.insert(entity, lamps.lit) else { continue };
        let Some(great) = place.0.site(lamps.region).and_then(|site| site.great.as_deref()) else { continue };
        for (i, at) in great.lamps.iter().enumerate() {
            match (was & (1 << i) != 0, lamps.is_lit(i)) {
                (false, true) => ears.at(Snd::Ignite, *at, 0.8, 0.8, 2),
                (true, false) => ears.at(Snd::Fizzle, *at, 1.0, 0.7, 2),
                _ => {}
            }
        }
    }
    // The nest shakes: stone on wood, deep.
    for news in rattled.read() {
        ears.at(Snd::Stone, news.at, 1.0, 0.45, 2);
        ears.at(Snd::Stone, news.at + Vec3::X * 2.0, 0.6, 0.8, 2);
    }
    for (entity, sluice, flow) in &temples {
        let Some(was) = before.insert(entity, *sluice) else { continue };
        let Some(great) = place.0.site(sluice.region).and_then(|site| site.great.as_deref()) else { continue };
        for i in 0..great.halls.len() {
            let at = Vec3::new(flow.pads[i].x, flow.top(great, i), flow.pads[i].y);
            if was.high[i] != sluice.high[i] {
                ears.at(Snd::Wheel, at, 0.8, 1.0, 2);
                ears.at(Snd::Tide, at, 0.7, if sluice.high[i] { 1.0 } else { 0.85 }, 2);
            }
            if was.pads[i] != sluice.pads[i] {
                ears.at(Snd::Splash, at, 0.9, 0.7, 2);
            }
        }
    }
}

/// A warning: by the sign it stands for, it is never lost to distance, and from behind or off the
/// screen it is louder and comes from its side.
fn signal(ears: &mut Ears, snd: Snd, at: Vec3, rate: f32, gain: f32) {
    let way = (at - ears.listener.at).normalize_or_zero();
    let far = at.distance(ears.listener.at);
    let unseen = !ears.listener.sees(at);
    let loud = gain * if unseen { 1.0 } else { 0.75 } * (1.0 - 0.5 * (far / HEARD).min(1.0));
    let pan = way.dot(ears.listener.right) * if unseen { 1.0 } else { WIDEST * 0.7 };
    // Not by `play`, which would change the pitch: these have to be known.
    ears.out.tell(Cmd::Play(Play { snd, take: 0, gain: loud, pan, cutoff: BRIGHTEST, rate, rank: 3 }));
}

/// Enemies that start to wind up, and the ground that starts to glow. From behind or off the
/// screen it knocks twice, so that nothing lands unannounced.
fn threats(
    mut ears: Ears,
    time: Res<Time>,
    foes: Query<(Entity, &Body, &Fighter, &Vitals), With<Foe>>,
    blasts: Query<&Blast, Added<Blast>>,
    mut seen: Local<HashMap<Entity, (Attack, f32, bool)>>,
    mut held: Local<HashMap<Entity, f32>>,
    mut warned: Local<f32>,
) {
    *warned = (*warned - time.delta_secs()).max(0.0);
    for (foe, body, fighter, vitals) in &foes {
        // A guardian that changes is told by `Turned`, not as a blow.
        let Some(attack) = fighter.swing.filter(|attack| fighter.side == Side::Foes && !vitals.is_down() && *attack != Attack::Wake) else {
            seen.remove(&foe);
            continue;
        };
        let blow = attack.blow();
        let before = seen.get(&foe).copied().filter(|(other, since, _)| *other == attack && *since <= fighter.since);
        let landed = before.is_some_and(|(.., landed)| landed);
        let lands = fighter.since >= blow.windup;
        seen.insert(foe, (attack, fighter.since, lands));
        let far = body.at.distance(ears.listener.at);
        // The held warning goes on with the windup, climbing, and lands with the blow. Cut short
        // by a flinch, it simply stops.
        if tell(attack) == Some(Tell::Delayed) && far < HEARD && !landed {
            let due = blow.windup - LANDS_EARLY;
            let next = held.entry(foe).or_insert(0.0);
            if before.is_none() {
                *next = 0.0;
            }
            if fighter.since >= due && *next < f32::MAX {
                *next = f32::MAX;
                signal(&mut ears, Snd::Delayed, body.at, 1.0, 0.85);
            } else if fighter.since >= *next && fighter.since < due - GRAIN / 2.0 {
                *next = fighter.since + GRAIN;
                signal(&mut ears, Snd::Hold, body.at, 1.0 + 0.3 * fighter.since / due, 0.6);
            }
        }
        if before.is_none() && !lands {
            let reach = match blow.shape {
                _ if attack.leaps() => 14.0,
                Shape::Arc { reach, .. } => reach + 6.0,
                _ => HEARD,
            };
            let sign = warning(attack);
            if far < reach.min(HEARD) && sign.is_some() {
                // The held one has started above.
                if let Some(snd) = sign.filter(|snd| *snd != Snd::Hold) {
                    signal(&mut ears, snd, body.at, 1.0, 0.75);
                }
            } else if far < reach.min(HEARD) {
                if !ears.listener.sees(body.at) && *warned == 0.0 {
                    *warned = WARN_REST;
                    // From the side it comes from, as loud near or far, and never muffled.
                    let way = (body.at - ears.listener.at).normalize_or_zero();
                    let pan = way.dot(ears.listener.right);
                    let ahead = way.dot(ears.listener.ahead);
                    ears.out.play(Snd::Warn, 0.8, pan, if ahead < 0.0 { 5000.0 } else { BRIGHTEST }, 1.0, 3);
                    // And what it is, if it has a sound of its own.
                    if omen(attack) != Snd::Telegraph {
                        ears.at(omen(attack), body.at, 0.5, 1.0, 2);
                    }
                } else {
                    // Deeper the longer it takes, so that the slow and heavy ones are known.
                    let snd = omen(attack);
                    let deeper = snd == Snd::Telegraph && blow.windup >= 1.0;
                    ears.at(snd, body.at, 0.6, if deeper { 0.72 } else { 1.0 }, 2);
                }
            }
        }
        if lands && !landed && before.is_some() {
            match blow.shape {
                _ if attack == Attack::Burrow => ears.at(Snd::Slam, body.at, 0.6, 1.1, 2),
                _ if attack == Attack::Tumble => ears.at(Snd::Roll, body.at, 0.9, 0.6, 2),
                _ if matches!(attack, Attack::Pincer | Attack::Snap) => ears.at(Snd::Clack, body.at, 0.85, 1.0, 2),
                _ if attack == Attack::Sting => ears.at(Snd::Stone, body.at, 0.8, 0.7, 2),
                _ if attack == Attack::Scour => ears.at(Snd::Gale, body.at, 0.8, 0.7, 2),
                _ if attack == Attack::Coals => ears.at(Snd::Ember, body.at, 0.8, 1.0, 2),
                _ if attack == Attack::Toll => ears.at(Snd::Bronze, body.at, 0.9, 1.0, 2),
                _ if attack == Attack::Halo => ears.at(Snd::Gale, body.at, 0.9, 0.8, 2),
                Shape::Arc { .. } => ears.at(Snd::Swing, body.at, 0.75, 0.7, 1),
                Shape::Shot { .. } => ears.at(Snd::Bolt, body.at, 0.6, 0.62, 2),
                Shape::Roots { .. } => ears.at(Snd::Slam, body.at, 0.8, 0.9, 2),
            }
        }
    }
    seen.retain(|foe, _| foes.contains(*foe));
    held.retain(|foe, _| foes.contains(*foe));
    for blast in &blasts {
        if blast.warns() && blast.at.distance(ears.listener.at) < 12.0 {
            ears.at(Snd::Fuse, blast.at, 0.7, 1.0, 2);
        }
    }
}

/// What is remembered of the Gardener from one frame to the next.
#[derive(Default)]
struct Colossus {
    /// Whether each stroke still warns.
    strokes: HashMap<Entity, bool>,
    awake: f32,
    phase: usize,
    fallen: bool,
    down: f32,
    step: f32,
}

/// The colossus itself: waking, each stroke told and landing, its roots on the gravel, its mask
/// cracking and falling.
fn colossus(
    mut ears: Ears,
    time: Res<Time>,
    keepers: Query<(&Body, &Gardener, &Vitals)>,
    strokes: Query<(Entity, &Stroke)>,
    mut was: Local<Colossus>,
) {
    let dt = time.delta_secs();
    let Some((body, keeper, vitals)) = keepers.iter().next() else {
        *was = Colossus::default();
        return;
    };
    let head = body.at + Vec3::Y * 5.0;
    let passed = |before: f32, now: f32, at: f32| before < at && now >= at;
    if vitals.is_down() {
        // It stops, its mask falls, then its pads flower one by one.
        let before = was.down;
        was.down += dt;
        if before == 0.0 {
            ears.at(Snd::Groan, head, 1.0, 0.55, 3);
        }
        if passed(before, was.down, 1.55) {
            ears.at(Snd::Crack, head, 1.0, 0.7, 3);
            ears.at(Snd::Scree, body.at, 0.8, 0.8, 2);
        }
        for i in 0..7 {
            if passed(before, was.down, 2.5 + i as f32 * 0.45) {
                ears.at(Snd::Bloom, head, 0.8, 0.8 + i as f32 * 0.09, 2);
            }
        }
        return;
    }
    was.down = 0.0;
    // Coming awake: the roots close, then its lamp, then it straightens.
    let before = was.awake;
    was.awake = keeper.awake;
    if before == 0.0 && keeper.waking() {
        ears.at(Snd::RootsRise, body.at, 1.0, 0.6, 3);
    }
    if passed(before, keeper.awake, 1.2) && keeper.waking() {
        ears.at(Snd::Arrive, head, 0.8, 0.6, 3);
    }
    if passed(before, keeper.awake, 2.2) && keeper.waking() {
        ears.at(Snd::Groan, head, 1.0, 0.7, 3);
    }
    if keeper.phase > was.phase {
        ears.at(Snd::Crack, head, 1.0, if keeper.phase == 2 { 0.75 } else { 1.0 }, 3);
        ears.at(Snd::Groan, head, 1.0, 0.6, 3);
    }
    was.phase = keeper.phase;
    if keeper.fallen && !was.fallen {
        // The great moment: heard over everything.
        ears.here(Snd::Crack, 0.8, 0.85, 3);
        ears.at(Snd::Slam, body.at, 1.0, 0.6, 3);
        ears.at(Snd::Scree, body.at, 1.0, 0.7, 3);
    }
    was.fallen = keeper.fallen;
    // Its roots on the gravel.
    let pace = body.velocity.xz().length();
    was.step -= dt * pace;
    if pace > 0.4 && was.step <= 0.0 {
        was.step = 1.1;
        ears.at(Snd::Scree, body.at, 0.28, 0.75, 1);
    }
    for (which, stroke) in &strokes {
        let warning = stroke.warning();
        let before = was.strokes.insert(which, warning);
        let at = if matches!(stroke.work, Work::Stab | Work::Snap) { stroke.at } else { body.at };
        match (before, warning) {
            (None, true) => match stroke.work {
                // What has a sign over its head sounds like every other of that sign.
                Work::Shear | Work::Stamp => signal(&mut ears, Snd::Sweep, at, 0.8, 0.9),
                Work::Stab => signal(&mut ears, Snd::Delayed, at, 0.75, 0.85),
                Work::Lamp => signal(&mut ears, Snd::Ring, at, 0.8, 0.85),
                Work::Snap => signal(&mut ears, Snd::Combo, at, 0.7, 0.85),
                Work::Flare => ears.at(Snd::Rumble, at, 0.9, 1.2, 3),
                Work::Rake | Work::Grab => ears.at(Snd::Groan, head, 1.0, 1.25, 3),
                Work::Topiary => ears.at(Snd::Shears, head, 0.8, 1.25, 3),
            },
            (Some(true), false) => {
                let (snd, rate) = match stroke.work {
                    Work::Shear | Work::Snap | Work::Grab => (Snd::Shears, 0.8),
                    Work::Stab | Work::Stamp => (Snd::Slam, 0.7),
                    Work::Flare | Work::Topiary => (Snd::Rumble, 1.3),
                    Work::Rake => (Snd::Scree, 1.1),
                    Work::Lamp => (Snd::Ember, 0.6),
                };
                ears.at(snd, at, 1.0, rate, 3);
                if !matches!(stroke.work, Work::Rake | Work::Lamp) {
                    ears.at(Snd::Scree, at, 0.8, 0.85, 2);
                }
            }
            _ => {}
        }
    }
    was.strokes.retain(|which, _| strokes.contains(*which));
}

/// The spells of the Gardener: the ground that is marked, then what comes out of it. Several come
/// at once, and the nearest speaks for them.
fn garden(mut ears: Ears, hexes: Query<(Entity, &Hex)>, mut heard: Local<HashMap<Entity, bool>>) {
    let at = ears.listener.at;
    let (mut told, mut comes): (Option<&Hex>, Option<&Hex>) = (None, None);
    for (which, hex) in &hexes {
        let was = heard.insert(which, hex.warning());
        // Ice is what a prison leaves behind: it was heard already.
        if hex.kind == HexKind::Ice {
            continue;
        }
        let kept = match (was, hex.warning()) {
            (None, true) => &mut told,
            (Some(true), false) => &mut comes,
            _ => continue,
        };
        if kept.is_none_or(|other| hex.at.distance(at) < other.at.distance(at)) {
            *kept = Some(hex);
        }
    }
    heard.retain(|which, _| hexes.contains(*which));
    if let Some(hex) = told {
        ears.at(Snd::Fuse, hex.at, 0.8, 0.8, 3);
    }
    if let Some(hex) = comes {
        ears.at(voice_of(hex.kind.seed()), hex.at, 0.9, 0.8, 2);
    }
}

/// What spells and the mantis do to the ground: the wind of a dive, and vents that open.
fn ground(
    mut ears: Ears,
    fields: Query<&Field, Added<Field>>,
    vents: Query<&Vent, Added<Vent>>,
    mut turned: MessageReader<Turned>,
    walls: Query<&Spoke, Added<Spoke>>,
    tides: Query<&Tide, Added<Tide>>,
    clouds: Query<(Entity, &Cloud)>,
    mut opened: Local<bevy::platform::collections::HashSet<Entity>>,
    mut discovered: MessageReader<Discovered>,
) {
    for told in discovered.read() {
        if ears.listener.hero == Some(told.by) {
            ears.here(Snd::Found, 0.8, 1.0, 3);
        }
    }
    // Spores are heard as they are let out, not as the ground starts to glow.
    opened.retain(|which| clouds.contains(*which));
    // Several that open at once are one sound.
    let mut burst = None;
    for (which, cloud) in &clouds {
        if cloud.warns <= 0.0 && opened.insert(which) {
            burst = Some(cloud.at);
        }
    }
    if let Some(at) = burst {
        ears.at(Snd::Puff, at, 0.9, 1.0, 3);
    }
    for turned in turned.read() {
        if turned.at.distance(ears.listener.at) < FARTHEST {
            ears.here(Snd::Turned, 0.9, 1.0, 3);
        }
    }
    // Several walls rise as one.
    if let Some(wall) = walls.iter().next() {
        ears.at(Snd::RootsRise, wall.home, 1.0, 1.0, 3);
    }
    for tide in &tides {
        if tide.home.distance(ears.listener.at) < FARTHEST {
            ears.here(Snd::TideComes, 0.8, 1.0, 3);
        }
    }
    for field in &fields {
        if field.kind == Kind::Gust {
            ears.at(Snd::DiveLand, field.at, 1.0, 1.0, 3);
        }
        if field.kind == Kind::Blade {
            ears.at(Snd::Blade, field.at, 1.0, 1.0, 3);
        }
    }
    // They all open at once: one is enough.
    if let Some(vent) = vents.iter().min_by(|a, b| a.at.distance(ears.listener.at).total_cmp(&b.at.distance(ears.listener.at))) {
        ears.at(Snd::Rumble, vent.at, 0.9, 0.8, 2);
    }
}

/// The empty flask, rest, and the light where the player fell, taken back.
fn stakes(
    me: Res<crate::Me>,
    mut ears: Ears,
    keys: Res<ButtonInput<KeyCode>>,
    (settings, menu): (Res<Settings>, Res<Menu>),
    remnants: Res<Remnants>,
    mut rested: MessageReader<Rested>,
    heroes: Query<(&Player, &Flasks, &Vitals)>,
    mut lay: Local<Option<Vec3>>,
) {
    for news in rested.read() {
        if ears.listener.hero == Some(news.who) {
            ears.here(Snd::Rested, 0.8, 1.0, 3);
        }
    }
    let Some((_, flasks, vitals)) = heroes.iter().find(|(player, ..)| **player == me.0) else { return };
    if flasks.left() == 0 && !vitals.is_down() && !menu.is_open() && settings.just_pressed(&keys, Do::Drink) {
        ears.here(Snd::Empty, 0.6, 1.0, 2);
    }
    // A light that is gone while the hero stands on it was taken. One that moved was not.
    let now = remnants.0.get(&me.0.0).map(|light| light.at);
    if let (Some(was), None) = (*lay, now)
        && was.distance(ears.listener.at) < 4.0
        && !vitals.is_down()
    {
        ears.here(Snd::Taken, 0.8, 1.0, 3);
    }
    *lay = now;
}

/// What one hero was doing, to hear what changes.
#[derive(Clone, Copy)]
struct Gone {
    step: i32,
    grounded: bool,
    roll: f32,
    fall: f32,
    swing: Option<Attack>,
    since: f32,
    down: bool,
    arriving: bool,
    drinking: Option<f32>,
    used: u8,
}

/// Which foot is down: it changes twice a turn of the stride, as each leg reaches its furthest.
fn foot(stride: f32) -> i32 {
    ((stride - PI / 2.0) / PI).floor().rem_euclid(2.0) as i32
}

/// The named items of the great places where they act. The glint is the lamp's wearer's alone,
/// as what it shows is.
fn items(mut ears: Ears, news: Query<&Chimed, Added<Chimed>>, shown: Query<(), Added<crate::named::Shown>>) {
    for news in &news {
        match news.chime {
            Chime::Waits => {}
            Chime::Stings => ears.at(Snd::Sting, news.to, 0.8, 1.0, 2),
            Chime::Shell => ears.of(news.by, Snd::Shell, news.at, 1.0, 3),
            Chime::Lit => ears.of(news.by, Snd::Wisp, news.at, 0.7, 2),
            Chime::Burst => ears.at(Snd::WispOut, news.at, 0.85, 1.0, 2),
            Chime::Lands(share) => ears.of(news.by, Snd::Ram, news.at, 0.4 + share * 0.6, 2),
        }
    }
    if !shown.is_empty() {
        ears.here(Snd::Glint, 0.35, 1.0, 1);
    }
}

fn feet(
    mut ears: Ears,
    place: Res<Place>,
    heroes: Query<(Entity, &Body, &Hero, &Fighter, &Vitals, &Arms, &Flasks), With<Player>>,
    mut revived: MessageReader<Revived>,
    mut gone: Local<HashMap<Entity, Gone>>,
) {
    let helped: Vec<Entity> = revived.read().map(|news| news.who).collect();
    for (who, body, hero, fighter, vitals, arms, flasks) in &heroes {
        let (stride, pace) = hero.gait();
        let now = Gone { step: foot(stride), grounded: body.grounded, roll: body.roll, fall: body.velocity.y, swing: fighter.swing, since: fighter.since, down: vitals.is_down(), arriving: vitals.arriving > 0.0, drinking: flasks.drinking, used: flasks.used };
        let Some(before) = gone.insert(who, now) else { continue };
        if now.down && !before.down {
            ears.of(who, Snd::Death, body.at, 0.8, 3);
        }
        // A swallow every so often, for as long as the drink lasts.
        let swallow = |since: f32| (since / SWALLOW) as u32;
        match (before.drinking, now.drinking) {
            (was, Some(since)) if was.is_none_or(|was| swallow(was) != swallow(since)) => ears.of(who, Snd::Gulp, body.at, 0.6, 2),
            (Some(_), None) if now.used > before.used => ears.of(who, Snd::Healed, body.at, 0.7, 2),
            (Some(_), None) if !now.down => ears.of(who, Snd::Spill, body.at, 0.7, 2),
            _ => {}
        }
        if helped.contains(&who) {
            ears.of(who, Snd::Revived, body.at, 0.8, 3);
        } else if now.arriving && !before.arriving {
            ears.of(who, Snd::Arrive, body.at, 0.6, 2);
        }
        if vitals.is_down() || vitals.arriving > 0.0 {
            continue;
        }
        let own = ears.listener.hero == Some(who);
        let ground = || {
            let land = place.0.terrain;
            match land.biome(land.region(body.at.xz())) {
                // A pad takes each step (`named.rs`).
                _ if body.at.y < WATER_LEVEL + 0.05 && body.lily => Snd::Lily,
                _ if body.at.y < WATER_LEVEL + 0.05 => Snd::Splash,
                Biome::CloudSea => Snd::Gravel,
                Biome::RedCanyon => Snd::Sand,
                _ => Snd::Grass,
            }
        };
        if now.roll > before.roll + 0.1 {
            ears.of(who, Snd::Roll, body.at, 0.5, 1);
        }
        if before.grounded && !now.grounded && body.velocity.y > 2.0 {
            ears.of(who, Snd::Jump, body.at, 0.3, 1);
        } else if !before.grounded && now.grounded && before.fall < -4.0 {
            let hard = (-before.fall / 14.0).min(1.0);
            ears.of(who, Snd::Land, body.at, 0.25 + hard * 0.45, 1);
            ears.of(who, ground(), body.at, 0.3, 0);
        } else if now.step != before.step && now.grounded && pace > 1.0 && body.roll == 0.0 {
            // Heavier at a run.
            let gain = 0.12 + ((pace - 4.0) / 4.0).clamp(0.0, 1.0) * 0.1;
            ears.of(who, ground(), body.at, if own { gain } else { gain * 1.4 }, 0);
        }
        // The weapon is heard as it comes round.
        let Some(attack) = fighter.swing else { continue };
        let windup = attack.blow().windup;
        let was = if before.swing == Some(attack) && before.since <= fighter.since { before.since } else { -1.0 };
        if fighter.since >= windup && was < windup {
            let light = arms.weapon() == Weapon::Daggers;
            let (snd, gain, rate) = match attack.blow().shape {
                _ if attack == Attack::Spell => continue,
                _ if attack == Attack::Dash => (Snd::Roll, 0.6, 1.5),
                // The sword is heavy.
                Shape::Arc { .. } if arms.weapon() == Weapon::Sword => (Snd::Swing, 0.45, 0.68),
                Shape::Arc { .. } => (Snd::Swing, 0.35, if light { 1.35 } else { 0.85 }),
                Shape::Shot { .. } => (Snd::Bolt, 0.45, if attack == Attack::GreatBolt { 0.75 } else { 1.0 }),
                Shape::Roots { .. } => (Snd::Heave, 0.8, 1.0),
            };
            if own { ears.here(snd, gain, rate, 1) } else { ears.at(snd, body.at, gain, rate, 1) }
        }
    }
    gone.retain(|who, _| heroes.contains(*who));
}

/// How far a hand goes up a wall before it takes hold again, in metres.
const HANDHOLD: f32 = 0.55;

/// The leaf that opens, the rising air that takes it, and hands on rock.
fn crossing(
    mut ears: Ears,
    time: Res<Time>,
    place: Res<Place>,
    heroes: Query<(Entity, &Body), With<Player>>,
    mut was: Local<HashMap<Entity, (bool, bool, Option<f32>)>>,
) {
    for (who, body) in &heroes {
        let (gliding, lifted, climbed) = was.get(&who).copied().unwrap_or_default();
        if body.gliding && !gliding {
            ears.of(who, Snd::Unfurl, body.at, 0.55, 2);
        }
        let lifts = body.gliding && body.velocity.y > 1.5 && sylva_sim::glide::draft_at(&place.0, body.at).is_some();
        if lifts && !lifted {
            ears.of(who, Snd::Updraft, body.at, 0.6, 2);
        }
        // A new hold when one takes the wall, and then every so often as long as one moves.
        let climbs = body.climbing.map(|_| climbed.map_or(HANDHOLD, |far| far + body.velocity.length() * time.delta_secs()));
        if climbs.is_some_and(|far| far >= HANDHOLD) {
            ears.of(who, Snd::Grip, body.at, 0.4, 1);
        }
        was.insert(who, (body.gliding, lifts, climbs.map(|far| if far >= HANDHOLD { 0.0 } else { far })));
    }
    was.retain(|who, _| heroes.contains(*who));
}

/// The beast of the tracks: it breathes as it dozes, and each thing it does is heard.
fn beasts(
    mut ears: Ears,
    time: Res<Time>,
    beasts: Query<(Entity, &Beast, &GlobalTransform)>,
    mut known: Local<HashMap<Entity, (Doing, f32)>>,
) {
    known.retain(|entity, _| beasts.contains(*entity));
    for (which, beast, at) in &beasts {
        let at = at.translation() + Vec3::Y * 1.5;
        // Seconds until its next breath or footfall.
        let (was, wait) = known.entry(which).or_insert((beast.doing, 0.5));
        *wait -= time.delta_secs();
        if *was != beast.doing {
            *was = beast.doing;
            let heard = match beast.doing {
                Doing::Stirs => Some((Snd::BeastStirs, 1.0, 1.0)),
                Doing::Rises => Some((Snd::BeastRises, 1.0, 1.0)),
                Doing::Sighs => Some((Snd::BeastSigh, 0.9, 1.0)),
                Doing::Kneels => Some((Snd::BeastSigh, 0.9, 0.82)),
                Doing::Settles => Some((Snd::BeastRises, 0.6, 0.8)),
                _ => None,
            };
            if let Some((snd, gain, rate)) = heard {
                ears.at(snd, at, gain, rate, 3);
            }
        }
        if *wait > 0.0 {
            continue;
        }
        match beast.doing {
            Doing::Trots => {
                ears.at(Snd::BeastStep, at - Vec3::Y * 1.5, 0.9, 1.0, 2);
                *wait = 0.42;
            }
            Doing::Dozes | Doing::Kneels => {
                // Carries further than what is as small as a chest.
                ears.at(Snd::BeastBreath, at, 1.0, 1.0, 1);
                *wait = 4.19;
            }
            _ => *wait = 0.2,
        }
    }
}

/// Chests that open and lanterns that are lit. What was so before is not heard again.
fn places(
    mut ears: Ears,
    chests: Query<(Entity, &Chest), Changed<Chest>>,
    lanterns: Query<(Entity, &Lantern), Changed<Lantern>>,
    mut known: Local<HashMap<Entity, bool>>,
) {
    for (which, chest) in &chests {
        if known.insert(which, chest.open) == Some(false) && chest.open {
            ears.at(Snd::Chest, chest.at, 0.8, 1.0, 2);
        }
    }
    for (which, lantern) in &lanterns {
        if known.insert(which, lantern.is_lit()) == Some(false) && lantern.is_lit() {
            ears.at(Snd::Lantern, lantern.at, 0.8, 1.0, 2);
        }
    }
}

fn boards(mut ears: Ears, menu: Res<Menu>, mut was: Local<(Option<crate::menu::Page>, usize)>) {
    let now = (menu.page, menu.focus);
    if menu.pressed() {
        ears.here(Snd::Tok, 0.35, 1.0, 2);
    }
    if now.0 != was.0 {
        ears.here(Snd::Page, 0.3, if now.0.is_some() { 1.0 } else { 0.8 }, 2);
    } else if now.0.is_some() && now.1 != was.1 {
        ears.here(Snd::Tick, 0.2, 1.0, 1);
    }
    *was = now;
}

/// What the boards of the title screen showed, to hear what changes on them.
#[derive(Clone, Copy, Default, PartialEq)]
struct Shown {
    title: bool,
    page: u8,
    focus: usize,
    sure: bool,
    seed: i32,
    leaving: bool,
}

/// The title screen and the way into the world and out of it.
fn titles(mut ears: Ears, front: Option<Res<Front>>, title: Option<Res<AtTitle>>, mut was: Local<Option<Shown>>) {
    let Some(front) = front else { return };
    let (page, focus, sure, seed, leaving) = front.heard();
    let now = Shown { title: title.is_some(), page, focus, sure, seed, leaving };
    let Some(before) = was.replace(now) else { return };
    if now.leaving && !before.leaving {
        // Voxels swallow the view.
        ears.here(Snd::Wipe, 0.6, 1.0, 3);
    } else if before.title && !now.title && !now.leaving && !before.leaving {
        ears.here(Snd::Enter, 0.6, 1.0, 3);
    } else if !now.title || now.leaving {
    } else if now.page != before.page {
        ears.here(Snd::Page, 0.35, 1.0, 2);
    } else if now.sure && !before.sure || now.seed != before.seed {
        ears.here(Snd::Tok, 0.35, 1.0, 2);
    } else if now.focus != before.focus {
        ears.here(Snd::Tick, 0.22, 1.0, 1);
    }
}

/// What the land around the hero sounds like, at this hour and in this weather.
#[derive(Clone, Copy, Debug)]
struct Around {
    biome: Biome,
    seed: Option<Seed>,
    /// 0 in daylight to 1 at night.
    night: f32,
    rain: f32,
    /// How much water is close, 0 to 1.
    water: f32,
    /// How close the light of a fall and a turning wall of roots are, 0 to 1, and whether the
    /// closing clouds hurt.
    light: f32,
    roots: f32,
    storm: bool,
    /// How fast the player's own leaf goes through the air, 0 folded to 1 in a full dive.
    glide: f32,
    /// Behind a board, or on the title screen: hushed.
    open_menu: bool,
}

fn beds(around: Around) -> [f32; BEDS.len()] {
    let (mut wind, mut heights, mut leaves, mut crickets) = match around.biome {
        Biome::OldForest => (0.35, 0.0, 0.75, 1.0),
        Biome::CloudSea => (0.3, 0.85, 0.0, 0.15),
        Biome::RedCanyon => (0.8, 0.2, 0.0, 0.6),
        // Still air under the caps: it is the drops that are heard.
        Biome::Hollow => (0.18, 0.0, 0.2, 0.35),
        // A land to come: a little of everything.
        #[allow(unreachable_patterns)]
        _ => (0.5, 0.2, 0.3, 0.5),
    };
    match around.seed {
        Some(Seed::Gale) => (wind, heights) = (wind + 0.3, heights + 0.4),
        Some(Seed::Thorn | Seed::Bloom) => leaves += 0.2,
        Some(Seed::Frost) => (wind, leaves, crickets) = (wind + 0.3, leaves * 0.4, 0.0),
        _ => {}
    }
    // Where frost grows it snows, which makes no sound.
    let rain = if around.seed == Some(Seed::Frost) { 0.0 } else { around.rain };
    crickets *= around.night * (1.0 - rain * 1.5).max(0.0);
    leaves *= 1.0 - 0.3 * around.night;
    let hush = if around.open_menu { 0.5 } else { 1.0 };
    BEDS.map(|bed| {
        hush * match bed {
            Bed::Wind => wind + rain * 0.3,
            Bed::Heights => heights,
            Bed::Leaves => leaves,
            Bed::Water => around.water,
            Bed::Rain => rain,
            Bed::Crickets => crickets,
            Bed::Light => around.light,
            Bed::Roots => around.roots,
            Bed::Storm => around.storm as u8 as f32,
            Bed::Glide => around.glide,
            Bed::Drips => (around.biome == Biome::Hollow) as u8 as f32 * if around.seed == Some(Seed::Frost) { 0.2 } else { 1.0 },
        }
        .min(1.0)
    })
}

fn mode_of(biome: Biome) -> Mode {
    match biome {
        Biome::OldForest => music::YU,
        Biome::CloudSea => music::ZHI,
        Biome::RedCanyon => music::SHANG,
        Biome::Hollow => music::JUE,
        #[allow(unreachable_patterns)]
        _ => music::GONG,
    }
}

#[allow(clippy::too_many_arguments)]
fn ambience(
    me: Res<crate::Me>,
    ears: Ears,
    time: Res<Time<Real>>,
    (settings, menu): (Res<Settings>, Res<Menu>),
    (place, clock, regions): (Res<Place>, Res<Clock>, Res<Regions>),
    heroes: Query<(&Player, &Vitals, &Body)>,
    foes: Query<(&Foe, &Body, &Fighter, &Vitals)>,
    mut struck: MessageReader<Struck>,
    (mut wait, mut fighting): (Local<f32>, Local<f32>),
    title: Option<Res<AtTitle>>,
    (remnants, walls, tides): (Res<Remnants>, Query<&Spoke>, Query<&Tide>),
    keepers: Query<(&Gardener, &Vitals)>,
) {
    let dt = time.delta_secs();
    let at = ears.listener.at;
    if struck.read().any(|blow| Some(blow.by) == ears.listener.hero || Some(blow.victim) == ears.listener.hero) {
        *fighting = FIGHT_LASTS;
    }
    *fighting = (*fighting - dt).max(0.0);
    let title = title.is_some();
    if title {
        *fighting = 0.0;
    }
    *wait -= dt;
    if *wait > 0.0 {
        return;
    }
    *wait = LOOKS;
    ears.out.tell(Cmd::Volumes(settings.volume_all, settings.volume_effects, settings.volume_music));

    let land = place.0.terrain;
    let id = land.region(at.xz());
    let biome = land.biome(id);
    // Water is looked for on two rings around. Above the clouds there is none.
    let wet = (0..16).filter(|i| {
        let far = if i % 2 == 0 { 4.0 } else { 9.0 };
        let (sin, cos) = (*i as f32 * PI / 8.0).sin_cos();
        land.surface(at.x + cos * far, at.z + sin * far) < WATER_LEVEL
    });
    let water = if biome == Biome::CloudSea { 0.0 } else { (wet.count() as f32 / 5.0).min(1.0) };
    let light = remnants.0.get(&me.0.0).map_or(0.0, |light| (1.0 - light.at.distance(at) / LIGHT_HEARD).max(0.0));
    let roots = walls.iter().filter(|wall| wall.stands()).map(|wall| {
        // To the nearest point of the wall, which runs outwards.
        let out = (at - wall.home).xz();
        let near = wall.way() * out.dot(wall.way()).clamp(SPOKE.0, SPOKE.1);
        (1.0 - out.distance(near) / ROOTS_HEARD).max(0.0)
    });
    let storm = tides.iter().any(|tide| {
        let far = at.xz().distance(tide.home.xz());
        tide.age > WAITS && far > tide.radius() && far < 22.0
    });
    let glide = heroes.iter().find(|(player, ..)| **player == me.0).filter(|(.., body)| body.gliding);
    let around = Around {
        glide: glide.map_or(0.0, |(.., body)| 0.25 + 0.75 * ((body.velocity.length() - 6.0) / 13.0).clamp(0.0, 1.0)),
        light,
        roots: roots.fold(0.0, f32::max),
        storm: storm && !title,
        biome,
        seed: regions.planted(id),
        night: (clock.dark() - 1.0).clamp(0.0, 1.0),
        rain: clock.rain(land.seed, id),
        water,
        open_menu: menu.is_open() || title,
    };
    ears.out.tell(Cmd::Beds(beds(around)));

    let alive = heroes.iter().any(|(player, vitals, _)| *player == me.0 && !vitals.is_down());
    let near = |far: f32| foes.iter().filter(move |(_, body, fighter, vitals)| fighter.side == Side::Foes && !vitals.is_down() && body.at.distance(at) < far);
    if near(FIGHT_NEAR).any(|(_, _, fighter, _)| fighter.swing.is_some()) {
        *fighting = FIGHT_LASTS;
    }
    let fight = alive && *fighting > 0.0;
    let guardian = fight && near(28.0).any(|(foe, ..)| matches!(foe.0, Dweller::Elder | Dweller::Lion | Dweller::Mantis | Dweller::Moth | Dweller::Gardener));
    let boss = keepers.iter().find(|(_, vitals)| !vitals.is_down() && alive && !title).map(|(keeper, _)| if keeper.waking() { 0 } else { keeper.phase as u8 + 1 });
    ears.out.tell(Cmd::Music { mode: mode_of(biome), fight, guardian, boss, title });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener() -> Listener {
        Listener { at: Vec3::ZERO, camera: Vec3::Z * 8.0, right: Vec3::X, ahead: Vec3::NEG_Z, half_wide: 1.0, hero: None }
    }

    #[test]
    fn far_is_quiet_and_dull_and_sides_are_told_apart() {
        let ears = listener();
        let (near, ..) = ears.place(Vec3::NEG_Z).unwrap();
        let (far, _, dull) = ears.place(Vec3::NEG_Z * 30.0).unwrap();
        assert!(far < near / 5.0 && dull < 5000.0, "{near} {far} {dull}");
        assert!(ears.place(Vec3::X * 60.0).is_none());
        assert!(ears.place(Vec3::X * 8.0).unwrap().1 > 0.7 && ears.place(Vec3::NEG_X * 8.0).unwrap().1 < -0.7);
        assert!(ears.place(Vec3::Z * 8.0).unwrap().2 < ears.place(Vec3::NEG_Z * 8.0).unwrap().2);
        assert!(ears.sees(Vec3::NEG_Z * 4.0) && !ears.sees(Vec3::Z * 20.0) && !ears.sees(Vec3::X * 30.0));
    }

    #[test]
    fn each_sign_has_one_sound_for_every_enemy() {
        use Attack::*;
        for (attacks, snd) in [(&[Reap, Stomp, Swat][..], Snd::Sweep), (&[Fell, Trample, Sting], Snd::Hold), (&[Twin, Peck], Snd::Combo), (&[Respit, Redart, Rake, Backswing], Snd::ComboNext), (&[Toll, Halo], Snd::Ring)] {
            assert!(attacks.iter().all(|attack| warning(*attack) == Some(snd)), "{snd:?}");
        }
        assert_eq!(warning(Claw), None);
    }

    #[test]
    fn each_foot_is_heard_once_a_turn() {
        let steps = (0..1000).map(|i| foot((i as f32 * 0.01 * PI) % (2.0 * PI))).collect::<Vec<_>>();
        // Five turns of the stride, two feet each.
        assert_eq!(steps.windows(2).filter(|pair| pair[0] != pair[1]).count(), 10);
    }

    #[test]
    fn the_land_changes_with_the_hour_and_the_weather() {
        let day = Around { biome: Biome::OldForest, seed: None, night: 0.0, rain: 0.0, water: 0.0, light: 0.0, roots: 0.0, storm: false, glide: 0.0, open_menu: false };
        let of = |around: Around, bed: Bed| beds(around)[bed as usize];
        assert_eq!((of(day, Bed::Crickets), of(day, Bed::Rain), of(day, Bed::Water)), (0.0, 0.0, 0.0));
        assert!(of(Around { night: 1.0, ..day }, Bed::Crickets) > 0.9);
        assert_eq!(of(Around { night: 1.0, rain: 1.0, ..day }, Bed::Crickets), 0.0);
        assert!(of(Around { rain: 0.8, ..day }, Bed::Rain) > 0.7);
        assert_eq!(of(Around { rain: 0.8, seed: Some(Seed::Frost), ..day }, Bed::Rain), 0.0);
        let clouds = Around { biome: Biome::CloudSea, ..day };
        assert!(of(clouds, Bed::Heights) > 0.5 && of(clouds, Bed::Leaves) == 0.0);
        assert!(beds(Around { open_menu: true, ..day }).iter().zip(beds(day)).all(|(hushed, full)| *hushed <= full));
    }
}
