//! A fight remembers who came, even if one of them has since fallen or run away.
use crate::{
    Body, Place, Player,
    arms::Seed,
    elites::Elite,
    fight::{Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    packs::{Band, Called},
    spell::Spelled,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::Dweller;

/// A little beyond the longest chase, so a friend with a staff still counts.
pub const NEAR: f32 = 24.0;
/// Added for each friend. The bar is still shown as a fraction of one full bar.
const HEALTH: f32 = 0.5;
const BALANCE: f32 = 0.5;
/// Reinforcements have no roles of their own.
const BAND_LIMIT: usize = 15;
/// Five points of damage draw a metre of attention. A metre fades each second.
const DAMAGE: f32 = 5.0;
const BLOOM: f32 = 6.0;
const CROWD: f32 = 5.0;
const ATTENTION: f32 = 8.0;
const CHANGE: f32 = 2.0;
/// Metres of attention a big foe takes from whom it has just struck.
const TURNS_AWAY: f32 = 8.0;
const RECONSIDER: f32 = 3.0;

pub fn near(at: Vec3, heroes: impl Iterator<Item = Vec3>) -> usize {
    heroes.filter(|p| p.distance(at) <= NEAR).take(4).count().max(1)
}

#[derive(Component, Default, Debug)]
pub struct Fight {
    pub(crate) joined: Vec<Player>,
    count: usize,
    base: f32,
    pub(crate) extra: Vec<Entity>,
    threat: Vec<(Entity, f32)>,
    pub(crate) target: Option<Entity>,
    pub(crate) reconsider: f32,
    /// Whom a big foe has just struck, and would rather leave for another.
    pub(crate) avoid: Option<Entity>,
    pub(crate) crowd: crate::crowd::Crowd,
}

impl Fight {
    pub fn includes(&self, player: Player, at: Vec3, here: Vec3) -> bool {
        self.joined.contains(&player) || at.distance(here) <= NEAR
    }

    /// Friends beyond the first hero.
    pub(crate) fn friends(&self) -> usize {
        self.count.saturating_sub(1)
    }

    /// Share of its usual rest a big foe takes between two blows.
    pub(crate) fn brisk(&self) -> f32 {
        if self.crowd.brisk > 0.0 { self.crowd.brisk } else { 1.0 }
    }

    pub(crate) fn together(&self) -> bool {
        self.count > 1
    }

    pub(crate) fn bar(&self) -> f32 {
        1.0 + BALANCE * self.count.saturating_sub(1) as f32
    }

    fn notice(&mut self, who: Entity, weight: f32) {
        if let Some((_, level)) = self.threat.iter_mut().find(|(id, _)| *id == who) {
            *level = (*level + weight).min(ATTENTION);
        } else {
            self.threat.push((who, weight));
        }
    }
}

pub(crate) fn gather(
    mut commands: Commands,
    place: Res<Place>,
    time: Res<Time>,
    heroes: Query<(Entity, &Player, &Body, &Vitals), Without<Foe>>,
    mut foes: Query<(Entity, &Foe, &Body, Option<&Brain>, &mut Vitals, &mut Fight, Option<&Band>, Has<Elite>, Has<Called>)>,
    homes: Query<&crate::wild::Lair>,
    mut hits: MessageReader<Struck>,
    mut spells: MessageReader<Spelled>,
) {
    let dt = time.delta_secs();
    for hit in hits.read() {
        if let Ok((_, player, ..)) = heroes.get(hit.by)
            && let Ok((_, _, _, _, _, mut fight, ..)) = foes.get_mut(hit.victim)
        {
            if !fight.joined.contains(player) {
                fight.joined.push(*player);
            }
            // Struck records the blow, so use its base damage as the weight.
            fight.notice(hit.by, (hit.attack.blow().damage / DAMAGE).clamp(1.0, ATTENTION));
        }
    }
    for spell in spells.read().filter(|spell| spell.seed == Seed::Bloom) {
        for (_, _, body, _, _, mut fight, ..) in &mut foes {
            if body.at.distance(spell.at) < NEAR {
                fight.notice(spell.by, BLOOM);
            }
        }
    }
    let mut bands = std::collections::HashMap::new();
    let many = heroes.iter().count() > 1;
    if many {
        for (_, _, _, _, _, fight, band, _, called) in &foes {
            if let Some(band) = band.filter(|_| !called) {
                *bands.entry(band.0).or_insert(0) += 1 + fight.extra.len();
            }
        }
    }
    let mut chosen = Vec::new();
    for (id, Foe(kind), body, brain, mut vitals, mut fight, band, elite, called) in &mut foes {
        if vitals.is_down() || brain.is_some_and(|brain| brain.mood == Mood::Rest && vitals.health == vitals.health_most) {
            if fight.base > 0.0 && *kind != Dweller::Gardener {
                vitals.health_most = fight.base;
                vitals.health = vitals.health.min(fight.base);
            }
            if fight.count > 0 || !fight.joined.is_empty() {
                if !vitals.is_down() {
                    for extra in fight.extra.drain(..) {
                        commands.entity(extra).try_despawn();
                    }
                }
                *fight = Fight::default();
            }
            continue;
        }
        let at = body.at;
        let count = near(at, heroes.iter().map(|(_, _, b, _)| b.at));
        for (_, player, b, _) in &heroes {
            if at.distance(b.at) <= NEAR && !fight.joined.contains(player) {
                fight.joined.push(*player);
            }
        }
        if count > fight.count {
            let old = fight.count.max(1);
            fight.count = count;
            if count > 1 && *kind != Dweller::Gardener && (kind.guards() || kind.hunts_alone() || elite) {
                if fight.base == 0.0 {
                    fight.base = vitals.health_most;
                }
                let ratio = vitals.health / vitals.health_most;
                vitals.health_most = (fight.base * (1.0 + HEALTH * (count - 1) as f32)).round();
                vitals.health = vitals.health_most * ratio;
            }
            // An elite or Wanted without a band brings ordinary members of its own kind.
            if many && !called && (band.is_some() || elite) {
                let mut alone = 1 + fight.extra.len();
                let size = band.and_then(|band| bands.get_mut(&band.0)).unwrap_or(&mut alone);
                // Share the limit across all members of the band.
                for _ in old..count {
                    if *size >= BAND_LIMIT { break; }
                    *size += 1;
                    let side = if *size % 2 == 0 { 1.0 } else { -1.0 };
                    let mut home = at + Vec3::X * side * 1.6 * (*size / 2).min(2) as f32;
                    if place.0.blocked(home.xz(), 0.6) { home = at; }
                    home.y = place.0.floor(home.x, home.z, at.y + 0.5);
                    let mut extra = commands.spawn((foe(*kind, home, 977 * *size as u32), Called));
                    if let Some(band) = band { extra.insert(*band); }
                    if let Ok(lair) = homes.get(id) {
                        extra.insert(crate::finds::Reinforcement(*lair));
                    }
                    fight.extra.push(extra.id());
                    strengthen(&mut extra, *kind, home, place.0.terrain.far(place.0.terrain.region(at.xz())));
                    let mut brain = Brain::new(home, 977 * *size as u32);
                    brain.mood = Mood::Hunt;
                    extra.insert(brain);
                }
            }
        }
        if !many || count == 1 {
            fight.target = None;
            continue;
        }
        for (_, weight) in &mut fight.threat {
            *weight = (*weight - dt).max(0.0);
        }
        fight.reconsider -= dt;
        let valid = |b: &Body, v: &Vitals| !v.is_down() && v.arriving == 0.0 && (b.at.y - at.y).abs() < 6.0
            && b.at.xz().distance(at.xz()) < crate::foe::GIVES_UP && brain.is_none_or(|brain| b.at.xz().distance(brain.home().xz()) < crate::foe::LEASH);
        if fight.reconsider <= 0.0 || !fight.target.is_some_and(|e| heroes.get(e).is_ok_and(|(_, _, b, v)| valid(b, v))) {
            let score = |e: Entity, b: &Body| {
                let attention = fight.threat.iter().find(|(who, _)| *who == e).map_or(0.0, |(_, w)| *w);
                let others = chosen.iter().filter(|who| **who == e).count();
                let turned = if fight.avoid == Some(e) { TURNS_AWAY } else { 0.0 };
                at.distance(b.at) + CROWD * others as f32 - attention + turned + if fight.target == Some(e) { CHANGE } else { 0.0 }
            };
            fight.target = heroes.iter().filter(|(_, _, b, v)| valid(b, v))
                .min_by(|a, b| score(a.0, a.2).total_cmp(&score(b.0, b.2))).map(|h| h.0);
            fight.reconsider = RECONSIDER + (id.to_bits() % 5) as f32 * 0.3;
            fight.avoid = None;
        }
        chosen.extend(fight.target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Intent, arms::{Arms, Weapon}, fight::{Fighter, Side}, loot::{Chest, Fallen, Gift},
        region::Regions, testing::*,
    };
    use sylva_worldgen::HOME;

    fn friend(app: &mut bevy_app::App, id: u8, at: Vec3) -> Entity {
        app.world_mut().spawn((Player(id), Arms::hero(), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
    }

    #[test]
    fn a_fight_only_grows_and_counts_the_fallen() {
        let (mut app, hero, at) = arena();
        let elder = facing(&mut app, at, Dweller::Elder, 6.0);
        let before = vitals(&app, elder);
        run(&mut app, 4);
        assert_eq!(vitals(&app, elder).health_most, before.health_most);
        assert_eq!(app.world().get::<Fight>(elder).unwrap().bar(), 1.0);
        let far = at + Vec3::X * (NEAR + 10.0);
        let two = friend(&mut app, 7, far);
        run(&mut app, 2);
        assert_eq!(vitals(&app, elder).health_most, before.health_most);
        app.world_mut().get_mut::<Body>(two).unwrap().at = at;
        app.world_mut().get_mut::<Vitals>(two).unwrap().health = 0.0;
        run(&mut app, 2);
        assert_eq!(vitals(&app, elder).health_most, (before.health_most * (1.0 + HEALTH)).round());
        for id in [3, 4] { friend(&mut app, id, at); }
        run(&mut app, 2);
        let full = vitals(&app, elder).health_most;
        assert_eq!(full, (before.health_most * (1.0 + 3.0 * HEALTH)).round());
        app.world_mut().get_mut::<Body>(hero).unwrap().at = far;
        run(&mut app, 2);
        assert_eq!(vitals(&app, elder).health_most, full);
    }

    #[test]
    fn one_hero_meets_what_they_always_met() {
        let (mut app, _, at) = arena();
        for (kind, away) in [(Dweller::Elder, 9.0), (Dweller::Stalker, 6.0), (Dweller::Hollow, 4.0)] {
            let id = facing(&mut app, at, kind, away);
            let before = vitals(&app, id).health_most;
            app.world_mut().entity_mut(id).insert(Band(1));
            run(&mut app, 2);
            let fight = app.world().get::<Fight>(id).unwrap();
            assert_eq!((fight.bar(), fight.together(), fight.target, fight.extra.len()), (1.0, false, None, 0));
            assert_eq!(vitals(&app, id).health_most, before);
        }
        assert_eq!(app.world_mut().query::<&Called>().iter(app.world()).count(), 0);
    }

    #[test]
    fn a_group_brings_more_of_them() {
        for heroes in [1, 2, 4] {
            let (mut app, _, at) = arena();
            for id in 1..heroes {
                friend(&mut app, id, at + Vec3::X * f32::from(id));
            }
            let hollow = facing(&mut app, at, Dweller::Hollow, 6.0);
            app.world_mut().entity_mut(hollow).insert(Band(1));
            run(&mut app, 3);
            let called = app.world_mut().query::<&Called>().iter(app.world()).count();
            assert_eq!(called, usize::from(heroes - 1));
        }
    }

    #[test]
    fn gifts_wait_for_their_owner_and_a_seed_reaches_nearby_friends() {
        let (mut app, hero, at) = arena();
        let two = friend(&mut app, 5, at + Vec3::X * 2.0);
        let three = friend(&mut app, 8, at + Vec3::X * 5.0);
        let four = friend(&mut app, 9, at + Vec3::X * 35.0);
        app.world_mut().spawn(Chest::new(at, 0.0, vec![Gift::Seed(Seed::Gale)]));
        wish(&mut app, hero, |i| i.reach_out = true);
        run(&mut app, 3);
        let gifts: Vec<_> = app.world_mut().query::<(Entity, &Fallen)>().iter(app.world())
            .filter(|(_, f)| f.gift == Gift::Seed(Seed::Gale)).map(|(id, f)| (id, f.owner)).collect();
        assert_eq!(gifts.len(), 3);
        let gift = gifts.iter().find(|(_, p)| *p == Some(Player(5))).unwrap().0;
        app.world_mut().get_mut::<Fallen>(gift).unwrap().called_by = Some(hero);
        run(&mut app, 2);
        assert!(app.world().get::<Fallen>(gift).unwrap().called_by.is_none());
        app.world_mut().get_mut::<Fallen>(gift).unwrap().called_by = Some(two);
        run(&mut app, 40);
        for who in [hero, two, three, four] {
            assert_eq!(app.world().get::<Arms>(who).unwrap().found.has(Seed::Gale), who != four);
        }
    }

    #[test]
    fn one_land_and_a_later_choice_for_each_friend() {
        let (mut app, hero, _) = arena();
        let tree = app.world().resource::<Place>().0.home().heart_tree;
        let at = tree + Vec3::Z * 3.0;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
        let two = friend(&mut app, 1, at + Vec3::X);
        let three = friend(&mut app, 2, at + Vec3::X * 7.0);
        let four = friend(&mut app, 3, at + Vec3::X * 40.0);
        for who in [hero, two, three, four] {
            let mut arms = Arms::new(Weapon::Staff);
            arms.found.toggle(Seed::Thorn);
            arms.found.toggle(Seed::Bloom);
            arms.hearts = 1;
            app.world_mut().entity_mut(who).insert(arms);
        }
        wish(&mut app, hero, |i| i.grow = Some(Seed::Thorn));
        run(&mut app, 3);
        assert!(app.world().resource::<Regions>().may_give(Player(2), HOME));
        assert!(!app.world().resource::<Regions>().may_give(Player(3), HOME));
        for seed in [Seed::Bloom, Seed::Thorn] {
            app.world_mut().get_mut::<Body>(two).unwrap().at = at;
            app.world_mut().get_mut::<Intent>(two).unwrap().grow = Some(seed);
            run(&mut app, 2);
        }
        assert_eq!(app.world().resource::<Regions>().planted(HOME), Some(Seed::Thorn));
        for who in [hero, two, three, four] {
            let arms = app.world().get::<Arms>(who).unwrap();
            assert_eq!(arms.seeds.trees(Seed::Thorn), usize::from(who == hero));
            assert_eq!(arms.seeds.trees(Seed::Bloom), usize::from(who == two));
            assert_eq!(arms.hearts, u32::from(who != hero));
        }
    }

    #[test]
    fn guardians_reward_each_participant_and_free_one_region() {
        use crate::arms::Attack;
        let (mut app, hero, at) = arena();
        let elder = facing(&mut app, at, Dweller::Elder, 5.0);
        let left = friend(&mut app, 1, at + Vec3::X);
        let fallen = friend(&mut app, 2, at + Vec3::X * 3.0);
        let far = at + Vec3::X * 36.0;
        friend(&mut app, 3, far);
        run(&mut app, 4);
        app.world_mut().get_mut::<Body>(left).unwrap().at = far;
        app.world_mut().get_mut::<Vitals>(fallen).unwrap().health = 0.0;
        app.world_mut().write_message(Struck { by: hero, victim: elder, at, towards: bevy_math::Vec2::Y,
            attack: Attack::Bolt, seeds: Default::default(), deadly: true, behind: false });
        run(&mut app, 2);
        let gifts = app.world_mut().query::<&Fallen>().iter(app.world()).collect::<Vec<_>>();
        for id in 0..4 {
            assert_eq!(gifts.iter().filter(|g| g.owner == Some(Player(id)) && g.gift == Gift::HeartFruit).count(), usize::from(id != 3));
        }
        assert_eq!(gifts.iter().filter(|g| g.gift == Gift::HeartSeed).count(), 1);
        assert_eq!(app.world().resource::<Regions>().freed(), 1);
        assert_eq!(app.world().get::<Arms>(left).unwrap().bags, 1);
    }

    #[test]
    fn two_foes_split_the_hunt_and_bloom_draws_attention() {
        let (mut app, hero, at) = arena();
        let other = friend(&mut app, 7, at + Vec3::X);
        let a = facing(&mut app, at, Dweller::Hollow, 4.0);
        let b = facing(&mut app, at, Dweller::Hollow, 5.0);
        run(&mut app, 4);
        let target = |app: &bevy_app::App, id| app.world().get::<Fight>(id).unwrap().target.unwrap();
        assert_ne!(target(&app, a), target(&app, b));
        app.world_mut().despawn(b);
        let healer = if target(&app, a) == hero { other } else { hero };
        app.world_mut().get_mut::<Fight>(a).unwrap().reconsider = 0.0;
        app.world_mut().write_message(Spelled { by: healer, seed: Seed::Bloom, spell: crate::skills::Spell::Bloom, at, weapon: Weapon::Staff });
        run(&mut app, 1);
        assert_eq!(target(&app, a), healer);
    }

    #[test]
    fn a_rest_rewards_each_weapon_once_and_claims_are_independent() {
        use crate::risk::Rested;
        let (mut app, first, at) = arena();
        let second = friend(&mut app, 5, at + Vec3::X);
        app.world_mut().entity_mut(second).insert(Arms::new(Weapon::Sword));
        app.world_mut().resource_mut::<Regions>().plant(HOME, Seed::Thorn);
        for who in [first, second, first, second] {
            app.world_mut().write_message(Rested { who });
        }
        run(&mut app, 2);
        assert_eq!(app.world().resource::<Regions>().owed.len(), 2);
        let id = app.world_mut().query::<(Entity, &Fallen)>().iter(app.world())
            .find(|(_, gift)| gift.owner == Some(Player(5)) && matches!(gift.gift, Gift::Gear(gear) if gear.kind == Weapon::Sword)).unwrap().0;
        app.world_mut().get_mut::<Fallen>(id).unwrap().called_by = Some(second);
        run(&mut app, 30);
        let regions = app.world().resource::<Regions>();
        assert_eq!(regions.owed.len(), 1);
        assert!(regions.owed.contains_key(&((0, 0), true, Some(0), 0)));
    }
}
