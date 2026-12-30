//! What enemies leave behind and chests hold, and what hands do with it.

use crate::{
    region::Owed,
    Body, Intent, Place, Player,
    elites::Elite,
    arms::{Arms, Gear, Knack, Own, POWER_LIMIT, Rank, SLOTS_LIMIT, Seed, Temper, Weapon},
    fight::{Fighter, Struck, Vitals},
    finds::{BURNS, LANTERN_REACH, Lantern, Seal},
    foe::{Foe, growth},
    region::{Regions, TREE_REACH},
    risk::{Remnants, Resting},
    wear::{Charm, Piece, Wear},
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Quat, Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{Dweller, FindKind, HOME, Site, Terrain};

/// Seconds before something nobody wants is gone.
const LASTS: f32 = 180.0;
/// How fast it comes, in metres per second.
const FLIES: f32 = 9.0;
/// Health given by a seed that was already found, and life added by the heart-fruit.
const SAVOUR: f32 = 10.0;
const FRUIT: f32 = 20.0;
/// The most health anyone can reach.
pub const HEALTH_LIMIT: f32 = 240.0;
/// How much more power weapons have for each region between them and the start.
const RICHER: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Gift {
    Seed(Seed),
    /// Raises the most health one can have.
    HeartFruit,
    Gear(Gear),
    /// Planted in a heart-tree, it changes the region.
    HeartSeed,
    /// Something to wear.
    Wear(Piece),
}

impl Gift {
    /// Whether there is room for it.
    pub fn fits(&self, arms: &Arms) -> bool {
        match self {
            Gift::Gear(gear) => arms.has_room(gear.kind),
            Gift::Wear(_) => arms.has_room_for_clothes(),
            _ => true,
        }
    }
}

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fallen {
    pub owner: Option<Player>,
    pub gift: Gift,
    pub at: Vec3,
    pub age: f32,
    /// How long it can be looked at before anybody takes it.
    pub(crate) waits: f32,
    /// Put down by a hero: it stays, and is nothing new.
    pub dropped: bool,
    /// Earned for good: it waits until it is taken.
    pub stays: bool,
    /// Kept by `Regions::owed` until taken, so that quitting loses nothing.
    pub owed: Option<Owed>,
    /// Who reached for it. It flies to them.
    #[serde(skip)]
    pub(crate) called_by: Option<Entity>,
}

impl Fallen {
    pub fn for_player(&self, player: Player) -> bool {
        self.owner.is_none_or(|owner| owner == player)
    }

    pub fn new(gift: Gift, at: Vec3) -> Self {
        Self { owner: None, gift, at, age: 0.0, waits: 0.7, dropped: false, stays: false, owed: None, called_by: None }
    }
}

/// What a hero would take or open by reaching out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Near {
    Chest(Entity),
    Gift(Entity),
    Lantern(Entity),
    Root,
    /// The heart-tree, for whoever carries a heart-seed.
    Tree,
}

/// The closest thing in reach. `tree` is where a heart-seed can be planted, if there is one to plant
/// (see `Regions::awaits`). The client asks the same question, to show what the key will do.
pub fn in_reach<'a>(at: Vec3, rest: Vec3, tree: Option<Vec3>, chests: impl Iterator<Item = (Entity, &'a Chest)>, gifts: impl Iterator<Item = (Entity, &'a Fallen)>, lanterns: impl Iterator<Item = (Entity, &'a Lantern)>) -> Option<Near> {
    // One that burns can be lit again before it goes out.
    let lanterns = lanterns.filter(|(_, lantern)| !lantern.done && lantern.left < BURNS * 0.8).map(|(entity, lantern)| (Near::Lantern(entity), lantern.at, LANTERN_REACH));
    let chests = chests.filter(|(_, chest)| !chest.open && chest.seal != Some(Seal::Beast)).map(|(entity, chest)| (Near::Chest(entity), chest.at, CHEST_REACH));
    let gifts = gifts.filter(|(_, gift)| gift.age >= gift.waits && gift.called_by.is_none()).map(|(entity, gift)| (Near::Gift(entity), gift.at, CHEST_REACH));
    let root = std::iter::once((Near::Root, rest, REST_REACH));
    let closest = chests.chain(gifts).chain(lanterns).chain(root).map(|(near, place, reach)| (near, place.distance(at), reach)).filter(|(_, far, reach)| far < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(near, ..)| near);
    // The heart-tree is large and reaches far: it gives way to anything else that is close.
    closest.or_else(|| tree.filter(|tree| tree.distance(at) < TREE_REACH).map(|_| Near::Tree))
}

#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Picked {
    pub by: Entity,
    pub gift: Gift,
    pub at: Vec3,
    /// Never found before.
    pub new: bool,
}

/// Dice for what is found. The client shakes them once at the start of a game.
#[derive(Resource, Debug)]
pub struct Luck {
    first: Option<Player>,
    friends: std::collections::BTreeMap<u8, Luck>,
    dice: u32,
    /// Enemies beaten since the last weapon found: the next one is always closer.
    dry: u32,
    /// The same for stalkers.
    spared: u32,
    /// The next seed is left whatever the dice say.
    ripe: bool,
    /// Elites beaten in a row that left nothing.
    passed: u32,
}

/// So many that the next stalker has to leave something: how a hero sets out.
pub const SPARED: u32 = 9;

impl Default for Luck {
    fn default() -> Self {
        Self::new(0x5eed)
    }
}

impl Luck {
    pub fn new(dice: u32) -> Self {
        Self { first: None, friends: Default::default(), dice: dice | 1, dry: 0, spared: SPARED, ripe: false, passed: 0 }
    }

    /// The first hero keeps the original stream, including old journeys.
    pub(crate) fn of(&mut self, player: Player) -> &mut Self {
        if *self.first.get_or_insert(player) == player { return self; }
        let seed = self.dice ^ (player.0 as u32 + 1).wrapping_mul(7919);
        self.friends.entry(player.0).or_insert_with(|| Self::new(seed))
    }

    /// How long weapons have been awaited, to go on from there in the next game.
    pub fn awaited(&self) -> (u32, u32) {
        (self.dry, self.spared)
    }

    /// The same two counters for one hero among several.
    pub fn awaited_for(&self, player: Player) -> (u32, u32) {
        if self.first.is_none_or(|first| first == player) {
            return self.awaited();
        }
        self.friends.get(&player.0).map_or((0, SPARED), Self::awaited)
    }

    pub fn resume_for(&mut self, player: Player, awaited: (u32, u32)) {
        self.of(player).resume(awaited);
    }

    pub fn resume(&mut self, (dry, spared): (u32, u32)) {
        (self.dry, self.spared) = (dry, spared.min(SPARED));
    }

    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    pub(crate) fn below(&mut self, count: usize) -> usize {
        (self.roll() * count as f32) as usize
    }

    /// A weapon better than those one starts with. `rare` is the chance that it has a knack, and
    /// `far` how many regions away from the start it is found.
    pub fn find(&mut self, rare: f32, far: u32) -> Gear {
        let far = growth(far);
        let kind = Weapon::HELD[self.below(Weapon::HELD.len())];
        let is_rare = self.roll() < rare;
        let temper = Temper::ALL[self.below(Temper::ALL.len())];
        let temper = Some((temper, self.within(temper.range(), is_rare)));
        if is_rare {
            let knack = Some(Knack::ALL[self.below(Knack::ALL.len())]);
            Gear { kind, rank: Rank::Rare, power: (15 + self.below(6) as u32 + RICHER * far).min(POWER_LIMIT), slots: SLOTS_LIMIT, knack, temper }
        } else {
            Gear { kind, rank: Rank::Fine, power: (11 + self.below(5) as u32 + RICHER * far).min(POWER_LIMIT - 5), slots: 1 + self.below(2), knack: None, temper }
        }
    }

    /// Rare things are in the better half of what is possible, others seldom are.
    fn within(&mut self, (least, most): (u32, u32), rare: bool) -> u32 {
        let share = if rare { 0.5 + self.roll() * 0.5 } else { self.roll() * 0.6 };
        least + ((most - least) as f32 * share).round() as u32
    }

    /// A piece of this kind. `rare` is the chance that it has a charm.
    pub fn sew(&mut self, wear: Wear, rare: f32) -> Piece {
        let is_rare = self.roll() < rare;
        let charm = is_rare.then(|| Charm::DAY[self.below(Charm::DAY.len())]);
        Piece { wear, gain: self.within(wear.range(), is_rare), charm }
    }

    /// Whether an elite leaves something: often, and never three in a row without.
    fn favours(&mut self) -> bool {
        let found = self.roll() < 0.4 + 0.2 * self.passed as f32 || self.passed >= 2;
        self.passed = if found { 0 } else { self.passed + 1 };
        found
    }

    /// The piece the strider of the night leaves: a kind that grows anywhere, with the moon's charm.
    pub fn moonlit(&mut self) -> Piece {
        let common: Vec<Wear> = Wear::ALL.into_iter().filter(|wear| wear.grows_with().is_none()).collect();
        let wear = common[self.below(common.len())];
        Piece { wear, gain: self.within(wear.range(), true), charm: Some(Charm::Moon) }
    }

    /// Whether an ordinary enemy leaves a weapon: about one in forty does, and never eighty in a
    /// row without. There will be many of them, so good things come from somewhere else.
    fn leaves(&mut self) -> bool {
        let found = self.roll() < 0.012 + 0.0005 * self.dry as f32 || self.dry >= 79;
        self.dry = if found { 0 } else { self.dry + 1 };
        found
    }

    /// Whether a stalker leaves one: the first does, then about one in four.
    fn yields(&mut self) -> bool {
        let found = self.roll() < 0.1 + 0.1 * self.spared as f32;
        self.spared = if found { 0 } else { self.spared + 1 };
        found
    }

    /// Whether an ordinary enemy leaves the seed it carries. One that somebody still misses comes
    /// from a stalker, a guardian or a chest: this is only for the little health it gives.
    fn sheds(&mut self, known: bool) -> bool {
        let found = self.roll() < 0.12;
        std::mem::take(&mut self.ripe) || known && found
    }

    /// Half of what is found is something to wear, and half of that is of a kind that is missing.
    fn tailor(&mut self, all: &[Wear], missing: &[Wear], rare: f32) -> Option<Piece> {
        if self.roll() < 0.5 {
            return None;
        }
        let among = if !missing.is_empty() && self.roll() < 0.5 { missing } else { all };
        let wear = *among.get(self.below(among.len()))?;
        Some(self.sew(wear, rare))
    }

    /// The next enemy leaves its seed, even a new one. For tests and films.
    pub fn ripe() -> Self {
        Self { ripe: true, ..Self::default() }
    }
}

/// Weapons of another kind are kept by the heart-tree, and taken this close to its root.
pub const REST_REACH: f32 = 2.4;
pub const CHEST_REACH: f32 = 2.0;
/// Seconds without a blow before a weapon can be taken out of the bag.
pub const SETTLED: f32 = 4.0;

#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chest {
    pub(crate) earned: Vec<Player>,
    pub at: Vec3,
    pub yaw: f32,
    holds: Vec<Gift>,
    pub open: bool,
    /// It cannot be opened yet.
    pub seal: Option<Seal>,
}

impl Chest {
    pub fn new(at: Vec3, yaw: f32, holds: Vec<Gift>) -> Self {
        Self { earned: Vec::new(), at, yaw, holds, open: false, seal: None }
    }

    /// It was opened in an earlier game. What can only be found once, and was left, can still be taken.
    pub fn was_opened<'a>(&mut self, heroes: impl IntoIterator<Item = &'a Arms>) {
        let heroes: Vec<&Arms> = heroes.into_iter().collect();
        self.holds.retain(|gift| match gift {
            Gift::Seed(seed) => heroes.iter().any(|arms| !arms.found.has(*seed)),
            Gift::Wear(piece) => heroes.iter().any(|arms| arms.best(piece.wear).is_none()),
            _ => false,
        });
        self.open = self.holds.is_empty();
        self.seal = None;
    }
}

/// The seeds of the chests of the first region: the one on the way of a new hero, then one in the
/// glade. All the others are kept by guardians elsewhere (`reasons.rs`).
pub fn first_seeds(seed: i32) -> [Seed; 2] {
    Terrain { seed }.first_seeds().map(Seed::from)
}

/// What a chest holds when nobody has opened it yet.
pub(crate) fn fill(site: &Site, which: usize, far: u32, luck: &mut Luck) -> Vec<Gift> {
    let by_hand = [Wear::SilkHat, Wear::LeatherBoots, Wear::BarkCloak];
    if let Some(wear) = by_hand.get(which).filter(|_| site.id == HOME) {
        // The third one has no seed: clothes and a weapon are what it is worth.
        let seed = first_seeds(site.terrain.seed).get(which).copied().map(Gift::Seed);
        let gear = luck.find(if which == 0 { 0.0 } else { 0.5 }, far);
        return seed.into_iter().chain([Gift::Wear(luck.sew(*wear, 0.0)), Gift::Gear(gear)]).collect();
    }
    // There are several in each region, so each holds a single thing. What was earned is better.
    let rare = match site.keeper(which).map(|find| find.kind) {
        Some(FindKind::Lanterns) => 0.7,
        Some(_) => 0.5,
        None => 0.4,
    };
    let common: Vec<Wear> = Wear::ALL.into_iter().filter(|wear| wear.grows_with().is_none()).collect();
    let wear = common[luck.below(common.len())];
    let find = if luck.roll() < 0.5 { Gift::Wear(luck.sew(wear, rare)) } else { Gift::Gear(luck.find(rare, far)) };
    vec![find]
}

/// What hands do outside of fights: chests, seeds, and weapons that change hands.
pub fn handle(
    mut commands: Commands,
    place: Res<Place>,
    mut regions: ResMut<Regions>,
    mut heroes: Query<(Entity, &Body, &mut Intent, &mut Arms, &Fighter, &Vitals, &Player)>,
    mut luck: ResMut<Luck>,
    mut chests: Query<(Entity, &mut Chest)>,
    lairs: Query<&Lair>,
    mut fallen: Query<(Entity, &mut Fallen)>,
    mut lanterns: Query<(Entity, &mut Lantern)>,
    mut resting: MessageWriter<Resting>,
    flasks: Query<&crate::risk::Flasks>,
) {
    let present: Vec<_> = if heroes.iter().any(|(_, _, intent, ..)| intent.reach_out) {
        heroes.iter().map(|(_, b, .., p)| (*p, b.at)).collect()
    } else {
        Vec::new()
    };
    for (who, body, mut intent, mut arms, fighter, vitals, player) in &mut heroes {
        // Looks before it takes, or the arms would seem to change at every tick.
        if intent.plant.is_none() && intent.hold.is_none() && intent.toss.is_none() && !intent.reach_out {
            continue;
        }
        let (plant, socket, hold, toss) = (intent.plant.take(), intent.socket.take(), intent.hold.take(), intent.toss.take());
        let reaches = std::mem::take(&mut intent.reach_out);
        if vitals.is_down() || vitals.arriving > 0.0 {
            continue;
        }
        let site = place.0.around(body.at);
        let at_root = body.at.distance(site.rest) < REST_REACH;
        // Nobody changes in the middle of a fight: weapons, clothes or seeds.
        let free = fighter.swing.is_none() && (at_root || vitals.calm >= SETTLED);
        if let Some(seed) = plant.filter(|seed| free && arms.found.has(*seed)) {
            match socket {
                Some(socket) => arms.place(seed, socket as usize),
                None => arms.plant(seed),
            }
        }
        match hold.filter(|_| free) {
            Some(Own::Gear(which)) if arms.bag.get(which).is_some_and(|gear| at_root || gear.kind == arms.weapon()) => arms.hold(which),
            Some(Own::Folded(which)) => arms.put_on(which),
            Some(Own::Worn(spot)) => arms.take_off(spot),
            _ => {}
        }
        if let Some(own) = toss.filter(|own| arms.may_toss(*own) && (free || !matches!(own, Own::Worn(_)))) {
            // In front of the hero, each one a little further round.
            let turn = body.yaw + ((arms.bag.len() + arms.clothes().count()) % 5) as f32 * 0.45 - 0.9;
            let at = body.at - Vec3::new(turn.sin(), 0.0, turn.cos()) * 1.4;
            let at = at.with_y(place.0.floor(at.x, at.z, body.at.y + 0.5));
            let gift = match own {
                Own::Gear(which) => Some(Gift::Gear(arms.bag.remove(which))),
                Own::Folded(which) => Some(Gift::Wear(arms.folded.remove(which))),
                Own::Worn(spot) => arms.outfit.take(spot).map(Gift::Wear),
            };
            if let Some(gift) = gift {
                commands.spawn(Fallen { dropped: true, ..Fallen::new(gift, at) });
            }
        }
        if !reaches || flasks.get(who).is_ok_and(|flasks| flasks.helping.is_some()) {
            continue;
        }
        let near = in_reach(body.at, site.rest, Some(site.heart_tree), chests.iter(), fallen.iter().filter(|(_, f)| f.for_player(*player)), lanterns.iter());
        // Reaching for the root or the heart-tree is also how one rests there.
        if matches!(near, Some(Near::Root | Near::Tree)) {
            resting.write(Resting { who });
        }
        if let Some(Near::Chest(chest)) = near && let Ok((entity, mut chest)) = chests.get_mut(chest) {
            if chest.seal.is_some() {
                continue;
            }
            chest.open = true;
            let ahead = Quat::from_rotation_y(chest.yaw);
            let gifts = std::mem::take(&mut chest.holds);
            luck.of(present[0].0);
            for &(owner, at) in &present {
                if at.distance(chest.at) > crate::group::NEAR && !chest.earned.contains(&owner) { continue; }
                let rolled;
                let gifts = if luck.first != Some(owner) && let Ok(lair) = lairs.get(entity)
                    && !regions.opened.contains(lair) && let Some(site) = place.0.site(lair.region) {
                    rolled = fill(site, lair.which, place.0.terrain.far(site.id), luck.of(owner));
                    &rolled
                } else { &gifts };
                for (i, gift) in gifts.iter().enumerate() {
                    let side = i as f32 - (gifts.len() - 1) as f32 / 2.0;
                    let at = chest.at + ahead * Vec3::new(side * 1.3, 0.0, -1.3);
                    let at = at.with_y(place.0.floor(at.x, at.z, chest.at.y + 0.5));
                    // One after the other, once the lid is up.
                    commands.spawn(Fallen { owner: Some(owner), waits: 1.0 + i as f32 * 0.2, ..Fallen::new(*gift, at) });
                }
            }
            regions.opened.extend(lairs.get(entity));
        } else if let Some(Near::Gift(gift)) = near && let Ok((_, mut gift)) = fallen.get_mut(gift) {
            // Things wait until there is room for them.
            gift.called_by = gift.gift.fits(&arms).then_some(who);
        } else if let Some(Near::Lantern(lantern)) = near && let Ok((_, mut lantern)) = lanterns.get_mut(lantern) {
            lantern.light();
        }
    }
}

/// Each kind carries its own seed. New ones come from chests and guardians only.
fn carried(kind: Dweller) -> Gift {
    match kind {
        Dweller::Hollow | Dweller::Stalker => Gift::Seed(Seed::Bloom),
        Dweller::Scorpion => Gift::Seed(Seed::Thorn),
        Dweller::Lizard => Gift::Seed(Seed::Ember),
        Dweller::Whirl => Gift::Seed(Seed::Gale),
        Dweller::Puffball => Gift::Seed(Seed::Gale),
        Dweller::Shellcap => Gift::Seed(Seed::Thorn),
        Dweller::Glimmer => Gift::Seed(Seed::Bloom),
        Dweller::Thistle => Gift::Seed(Seed::Thorn),
        Dweller::Boulder => Gift::Seed(Seed::Frost),
        Dweller::Crane | Dweller::Bell => Gift::Seed(Seed::Gale),
        Dweller::Ram => Gift::Seed(Seed::Frost),
        Dweller::Elder | Dweller::Lion | Dweller::Mantis | Dweller::Moth | Dweller::Gardener => Gift::HeartFruit,
        // Never asked: what it leaves is in `night.rs`.
        Dweller::Strider => Gift::HeartFruit,
    }
}

pub fn leave(
    mut commands: Commands,
    mut news: MessageReader<Struck>,
    mut luck: ResMut<Luck>,
    (place, mut regions, remnants, roster): (Res<Place>, ResMut<Regions>, Res<Remnants>, Option<Res<crate::roster::Roster>>),
    foes: Query<(&Foe, &Body, Has<Elite>, Has<crate::reasons::Quarry>, &crate::group::Fight, Has<crate::trials::Tried>, Has<crate::laws::Twin>, Has<crate::laws::Risen>, Has<crate::places::Garrison>, Has<crate::shrine::Cursed>)>,
    heroes: Query<(Entity, &Player, &Body, &Arms)>,
    fallen: Query<&Fallen>,
) {
    let mut hearts = heroes.iter().map(|(.., arms)| arms.hearts as usize).sum::<usize>()
        + fallen.iter().filter(|f| f.gift == Gift::HeartSeed).count() + remnants.hearts() as usize
        // Those who are away keep theirs: none is given twice.
        + roster.map_or(0, |roster| roster.hearts() as usize);
    for hit in news.read().filter(|hit| hit.deadly) {
        let Ok((Foe(kind), body, elite, wanted, fight, tried, twin, risen, holds, cursed)) = foes.get(hit.victim) else { continue };
        // What the wanted leave is their prize, in `reasons.rs`. One called for a trial, a second
        // guardian and one who got up again leave nothing.
        // Nor do those of the Roots, whose guardians pay on their own (`roots/`), or those a
        // shrine called, which pays in its chest (`shrine.rs`).
        if *kind == Dweller::Strider || wanted || tried || twin || risen || holds || cursed || sylva_worldgen::roots::within(body.at.xz()) {
            continue;
        }
        let guards = kind.guards();
        let region = place.0.terrain.region(body.at.xz());
        let far = place.0.terrain.far(region);
        let grown = regions.planted(region);
        // One for each region whose guardian was beaten, as long as it is wild.
        if guards && !regions.tamed.contains(&region) {
            regions.tamed.insert(region);
        }
        let owed = regions.tamed.iter().filter(|region| regions.planted(**region).is_none()).count();
        if guards && grown.is_none() && hearts < owed {
            hearts += 1;
            let ahead = Vec3::new(-body.yaw.sin(), 0.0, -body.yaw.cos()) * 1.4;
            commands.spawn(Fallen::new(Gift::HeartSeed, body.at + ahead));
        }
        // One hero took part in whatever fell. Small things are for whoever takes them.
        let private = guards || elite;
        let alone = heroes.iter().count() == 1;
        for (who, player, hero, arms) in &heroes {
            if private && !alone && hit.by != who && !fight.includes(*player, hero.at, body.at) { continue; }
            if !private && who != hit.by && heroes.contains(hit.by) { continue; }
            if guards { regions.victors.insert(((region.x, region.y), player.0)); }
            let luck = luck.of(*player);
            let drop_at = |gift, at| Fallen { owner: private.then_some(*player), ..Fallen::new(gift, at) };
            let gift = carried(*kind);
            // A stalker gives its own to whoever has it already, for the health. Nothing new comes from
            // what is beaten out here (guardians keep the seed of their region, below).
            let dropped = match gift {
                Gift::Seed(seed) => {
                    // What lies there for anyone is judged by all who could take it.
                    let known = if private { arms.found.has(seed) } else { heroes.iter().all(|(.., arms)| arms.found.has(seed)) };
                    kind.hunts_alone() && known || luck.sheds(known)
                }
                _ => true,
            };
            if dropped {
                commands.spawn(drop_at(gift, body.at));
            }
            if guards
                && let Some(seed) = crate::reasons::held(&place.0.terrain, region)
                && crate::reasons::owed(seed, [arms], fallen.iter().filter(|f| f.for_player(*player)))
            {
                let ahead = Vec3::new(-body.yaw.sin(), 0.0, -body.yaw.cos()) * 2.6;
                commands.spawn(drop_at(Gift::Seed(seed), body.at + ahead));
            }
            // What some hero misses and nobody left on the ground.
            let missing = |wear: &Wear| arms.best(*wear).is_none() && !fallen.iter().filter(|f| f.for_player(*player)).any(|fallen| matches!(fallen.gift, Gift::Wear(piece) if piece.wear == *wear));
            // A planted region has something of its own.
            let own = Wear::ALL.into_iter().find(|wear| guards && grown.is_some() && wear.grows_with() == grown);
            let first = own.filter(&missing);
            if let Some(wear) = first {
                let behind = Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()) * 1.4;
                commands.spawn(drop_at(Gift::Wear(luck.sew(wear, 0.5)), body.at + behind));
            }
            // Whether there is a weapon or something to wear, and the chance that a weapon is rare.
            let (left, rare) = match kind {
                _ if guards => (true, 1.0),
                _ if kind.hunts_alone() => (luck.yields(), 0.4),
                _ if elite => (luck.favours(), 0.3),
                _ => (luck.leaves(), 0.0),
            };
            if left {
                let beside = Vec3::new(-body.yaw.cos(), 0.0, body.yaw.sin()) * 1.2;
                // Only its guardian leaves what a region grows.
                let grows = |wear: &Wear| wear.grows_with().is_none() || first.is_none() && own == Some(*wear);
                let all: Vec<Wear> = Wear::ALL.into_iter().filter(grows).collect();
                let missing: Vec<Wear> = all.iter().copied().filter(missing).collect();
                // A guardian of the far lands keeps flawless things: the best of its temper.
                let lawful = guards && !place.0.terrain.laws(region).is_empty();
                let gift = luck.tailor(&all, &missing, rare).filter(|_| !lawful).map_or_else(
                    || {
                        let mut gear = luck.find(rare, far);
                        if lawful && let Some((temper, _)) = gear.temper {
                            gear.temper = Some((temper, temper.range().1));
                        }
                        Gift::Gear(gear)
                    },
                    Gift::Wear,
                );
                commands.spawn(drop_at(gift, body.at + beside));
            }
            if !private { break; }
        }
    }
}

pub fn pick(
    mut commands: Commands,
    time: Res<Time>,
    mut gifts: Query<(Entity, &mut Fallen)>,
    mut heroes: Query<(Entity, &Player, &Body, &mut Arms, &mut Vitals)>,
    mut news: MessageWriter<Picked>,
    mut regions: ResMut<Regions>,
) {
    let dt = time.delta_secs();
    for (entity, mut fallen) in &mut gifts {
        fallen.age += dt;
        // What a hero put down stays, and so does what a guardian only gives once.
        if fallen.age > LASTS && !fallen.dropped && !fallen.stays && fallen.gift != Gift::HeartSeed && fallen.called_by.is_none() {
            commands.entity(entity).despawn();
            continue;
        }
        let Some(by) = fallen.called_by else { continue };
        let Ok((_, player, body, mut arms, mut vitals)) = heroes.get_mut(by) else {
            fallen.called_by = None;
            continue;
        };
        // Whoever falls, or fills the bag on the way, leaves it there.
        if !fallen.for_player(*player) || vitals.is_down() || !fallen.gift.fits(&arms) {
            fallen.called_by = None;
            continue;
        }
        let gap = body.at - fallen.at;
        let step = FLIES * dt;
        if gap.length() < 0.4 + step {
            let new = match fallen.gift {
                Gift::Seed(seed) if !arms.found.has(seed) => {
                    arms.found.toggle(seed);
                    // Planted at once if there is room.
                    if arms.planted().count() < arms.gear.slots {
                        arms.plant(seed);
                    }
                    true
                }
                Gift::Seed(_) => {
                    vitals.heal(SAVOUR);
                    false
                }
                Gift::Gear(gear) => {
                    arms.bag.push(gear);
                    !fallen.dropped
                }
                Gift::Wear(piece) => {
                    arms.receive(piece);
                    !fallen.dropped
                }
                Gift::HeartSeed => {
                    arms.hearts += 1;
                    true
                }
                Gift::HeartFruit => {
                    // The limit is on one's own health: what the skills add or take stays.
                    let whole = vitals.whole();
                    let new = whole < HEALTH_LIMIT;
                    vitals.health_most += (whole + FRUIT).min(HEALTH_LIMIT).max(whole) - whole;
                    vitals.health = vitals.health_most;
                    new
                }
            };
            if let Some(owed) = fallen.owed {
                regions.owed.remove(&owed);
            }
            let here = body.at;
            if let Gift::Seed(seed) = fallen.gift {
                for (friend, _, other, mut arms, _) in &mut heroes {
                    if other.at.distance(here) > crate::group::NEAR || arms.found.has(seed) { continue; }
                    arms.found.toggle(seed);
                    if arms.planted().count() < arms.gear.slots { arms.plant(seed); }
                    news.write(Picked { by: friend, gift: fallen.gift, at: fallen.at, new: true });
                }
            }
            news.write(Picked { by, gift: fallen.gift, at: fallen.at, new });
            commands.entity(entity).despawn();
        } else {
            fallen.at += gap.normalize() * step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons_and_seeds_are_seldom_left() {
        let mut luck = Luck::new(99);
        let weapons = (0..9000).filter(|_| luck.leaves()).count();
        assert!((180..300).contains(&weapons), "{weapons} weapons");
        assert!(luck.yields(), "the first stalker");
        let better = (0..900).filter(|_| luck.yields()).count();
        assert!((200..300).contains(&better), "{better} from stalkers");
        let known = (0..1000).filter(|_| luck.sheds(true)).count();
        assert!((80..160).contains(&known), "{known} seeds");
        assert!((0..1000).all(|_| !luck.sheds(false)), "a new seed from an ordinary enemy");
    }

    #[test]
    fn no_two_finds_are_the_same() {
        let mut luck = Luck::new(7);
        for wear in Wear::ALL {
            let (least, most) = wear.range();
            let pieces: Vec<Piece> = (0..400).map(|_| luck.sew(wear, 0.3)).collect();
            assert!(pieces.iter().all(|piece| (least..=most).contains(&piece.gain)));
            let best = |rare: bool| pieces.iter().filter(|piece| piece.charm.is_some() == rare).map(|piece| piece.gain).max().unwrap();
            assert!(best(true) > best(false), "{wear:?}");
        }
        let weapons: Vec<Gear> = (0..40).map(|_| luck.find(0.4, 0)).collect();
        let same = weapons.iter().enumerate().filter(|(i, gear)| weapons[..*i].contains(gear)).count();
        assert!(same < 3, "{same} of 40");
    }

    #[test]
    fn an_opened_chest_keeps_only_the_seed_that_is_missing() {
        let gear = Gift::Gear(Luck::default().find(1.0, 0));
        let mut chest = Chest { earned: Vec::new(), at: Vec3::ZERO, yaw: 0.0, holds: vec![Gift::Seed(Seed::Ember), Gift::Wear(Piece::plain(Wear::SilkHat)), gear], open: false, seal: None };
        let mut arms = Arms::hero();
        arms.receive(Piece::plain(Wear::SilkHat));
        chest.was_opened([&arms]);
        assert_eq!((chest.open, chest.holds.as_slice()), (false, &[Gift::Seed(Seed::Ember)][..]));
        arms.found.toggle(Seed::Ember);
        chest.was_opened([&arms]);
        assert!(chest.open && chest.holds.is_empty());
    }

    #[test]
    fn a_heart_fruit_adds_to_ones_own_health_under_an_oak_or_a_glass_heart() {
        use crate::{skills::{Skill, tests::learnt}, testing::*};
        // The most health with one's own at 100, 120 and 240.
        for (skill, most) in [(Skill::OldOak, [140.0, 160.0, 280.0]), (Skill::GlassHeart, [67.0, 80.0, 160.0])] {
            let (mut app, hero, _) = arena();
            learnt(&mut app, hero, &[skill], [None; 3]);
            let at = app.world().get::<Body>(hero).unwrap().at;
            let eat = |app: &mut bevy_app::App| {
                app.world_mut().spawn(Fallen::new(Gift::HeartFruit, at));
                run(app, 60);
                wish(app, hero, |i| i.reach_out = true);
                // News does not last: it is read as it comes.
                let mut new = None;
                for _ in 0..30 {
                    app.update();
                    let told = app.world().resource::<Messages<Picked>>();
                    new = told.iter_current_update_messages().find(|picked| picked.gift == Gift::HeartFruit).map(|picked| picked.new).or(new);
                }
                new.expect("eaten")
            };
            assert_eq!(vitals(&app, hero).health_most, most[0]);
            assert!(eat(&mut app));
            assert_eq!((vitals(&app, hero).health_most, vitals(&app, hero).health), (most[1], most[1]), "{skill:?}");
            // Ten short of the limit.
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health_most += 110.0;
            app.update();
            assert!(eat(&mut app));
            assert_eq!((vitals(&app, hero).health_most, vitals(&app, hero).health), (most[2], most[2]), "{skill:?}");
            assert!(!eat(&mut app), "nothing more to gain");
            assert_eq!(vitals(&app, hero).health_most, most[2], "{skill:?}");
        }
    }
}
