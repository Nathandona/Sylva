//! What a lone big foe (guardian, elite, Wanted, stalker) does once two heroes or more are near,
//! so that those it does not hunt cannot strike it freely. Alone, a hero meets what they always
//! met: nothing here moves then. Each of these is announced like any other blow.

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Attack, Seeds},
    elites::Elite,
    fight::{Fighter, Side, Struck, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    group::{Fight, NEAR},
    magic::Blast,
    packs::Called,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::Dweller;

/// Seconds a hero who struck from behind is remembered, and between two turns on them.
const GRUDGE: f32 = 3.0;
const TURN_REST: f32 = 3.0;
/// Seconds between two times the ground rises under those it does not hunt, and how long it warns.
/// A guardian is fought for longer and hits harder: it asks less often.
const GROUND_REST: f32 = 2.8;
const GUARDS_GROUND_REST: f32 = 5.0;
/// The elder is the first guardian met.
const ELDER_GROUND_REST: f32 = 6.5;
const GROUND_WARNS: f32 = 1.2;
/// Health the ground takes, before the might of its owner.
const GROUND_HURTS: f32 = 22.0;
/// How much less it rests between two blows for each friend, and the least.
const BRISKER: f32 = 0.35;
const GUARDS_BRISKER: f32 = 0.2;
const BRISKEST: f32 = 0.2;
/// Share of health under which a guardian or a stalker calls two small ones, once.
const CALLS_AT: f32 = 0.6;

/// The ground that rises under a hero, told apart from the other bursts by those who watch.
#[derive(Component)]
pub(crate) struct Upheaved;

/// What a fight remembers of the above.
#[derive(Default, Debug)]
pub(crate) struct Crowd {
    grudge: Option<(Entity, f32)>,
    turn_rest: f32,
    ground_rest: f32,
    called: bool,
    swinging: bool,
    /// How many blows it has begun: every other one is its widest.
    blows: u32,
    /// Share of its usual rest it takes between two blows, 0 while it is not set.
    pub(crate) brisk: f32,
}

/// The widest blow each kind already has, if it has one.
fn wide(kind: Dweller) -> Option<Attack> {
    Some(match kind {
        Dweller::Elder => Attack::Lash,
        Dweller::Lion => Attack::Swat,
        Dweller::Mantis => Attack::Stoop,
        Dweller::Moth => Attack::Swoop,
        Dweller::Stalker => Attack::Pounce,
        Dweller::Hollow => Attack::Reap,
        Dweller::Thistle => Attack::Bristle,
        Dweller::Boulder => Attack::Stomp,
        Dweller::Crane => Attack::Wingsweep,
        Dweller::Ram => Attack::Trample,
        Dweller::Bell => Attack::Toll,
        Dweller::Scorpion => Attack::Pincer,
        Dweller::Lizard => Attack::Burrow,
        Dweller::Whirl => Attack::Scour,
        Dweller::Puffball => Attack::Puff,
        Dweller::Shellcap => Attack::Stamp,
        Dweller::Glimmer => Attack::Dazzle,
        Dweller::Gardener | Dweller::Strider => return None,
    })
}

/// Whom a guardian or a stalker calls to its side.
fn small(kind: Dweller) -> Option<Dweller> {
    match kind {
        Dweller::Elder | Dweller::Stalker => Some(Dweller::Hollow),
        Dweller::Lion => Some(Dweller::Crane),
        Dweller::Mantis => Some(Dweller::Lizard),
        Dweller::Moth => Some(Dweller::Puffball),
        _ => None,
    }
}

type Big<'a> = (Entity, &'a Foe, &'a Brain, &'a Body, &'a Fighter, &'a Vitals, &'a Arms, &'a mut Intent, &'a mut Fight, Has<Elite>);

pub(crate) fn press(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut struck: MessageReader<Struck>,
    heroes: Query<(Entity, &Body, &Vitals), With<Player>>,
    mut foes: Query<Big, Without<Player>>,
) {
    let dt = time.delta_secs();
    for hit in struck.read() {
        if let Ok((_, _, _, body, .., mut fight, _)) = foes.get_mut(hit.victim)
            && fight.together()
            && heroes.contains(hit.by)
            && fight.target != Some(hit.by)
            // Told from behind by the way the blow goes: along the way it looks.
            && body.forward().dot(hit.towards) > 0.0
        {
            fight.crowd.grudge = Some((hit.by, GRUDGE));
        }
    }
    for (me, Foe(kind), brain, body, fighter, vitals, arms, mut intent, mut fight, elite) in &mut foes {
        let kind = *kind;
        let big = kind.guards() || kind.hunts_alone() || elite;
        if !big || kind == Dweller::Gardener || !fight.together() || vitals.is_down() || brain.mood == Mood::Rest {
            continue;
        }
        let brisker = if kind.guards() { GUARDS_BRISKER } else { BRISKER };
        fight.crowd.brisk = (1.0 - brisker * fight.friends() as f32).max(BRISKEST);
        let swinging = fighter.swing.is_some();
        if fight.crowd.swinging && !swinging {
            // After a blow it looks for someone else.
            fight.avoid = fight.target;
            fight.reconsider = 0.0;
        }
        fight.crowd.swinging = swinging;
        fight.crowd.turn_rest -= dt;
        fight.crowd.ground_rest -= dt;
        fight.crowd.grudge = fight.crowd.grudge.map(|(who, left)| (who, left - dt)).filter(|(_, left)| *left > 0.0);
        let free = !swinging && fighter.flinch == 0.0 && fighter.balance.down == 0.0 && fighter.held == 0.0;

        if !fight.crowd.called
            && vitals.health < vitals.health_most * CALLS_AT
            && let Some(called) = small(kind)
        {
            fight.crowd.called = true;
            let far = place.0.terrain.far(place.0.terrain.region(body.at.xz()));
            for side in [-1.0, 1.0] {
                let mut home = body.at + Vec3::X * side * 3.0;
                if place.0.blocked(home.xz(), 0.6) {
                    home = body.at;
                }
                home.y = place.0.floor(home.x, home.z, body.at.y + 0.5);
                let dice = 977 * (side as i32 + 2) as u32;
                let mut new = commands.spawn((foe(called, home, dice), Called));
                strengthen(&mut new, called, home, far);
                let mut brain = Brain::new(home, dice);
                brain.mood = Mood::Hunt;
                new.insert(brain);
                fight.extra.push(new.id());
            }
        }

        // Turns on whoever cut it from behind, and sweeps.
        if free
            && fight.crowd.turn_rest <= 0.0
            && let Some((who, _)) = fight.crowd.grudge
            && let Ok((_, hero, alive)) = heroes.get(who)
            && !alive.is_down()
            && let Some(attack) = wide(kind)
        {
            fight.crowd.grudge = None;
            fight.crowd.turn_rest = TURN_REST;
            fight.target = Some(who);
            intent.face = Some((hero.at - body.at).xz().normalize_or(body.forward()));
            (intent.attack, intent.heavy, intent.art) = (true, false, Some(attack));
            continue;
        }
        if free && intent.attack {
            fight.crowd.blows += 1;
            if fight.crowd.blows % 2 == 0
                && let Some(attack) = wide(kind)
            {
                intent.art = Some(attack);
            }
        }

        // The ground rises under those it does not hunt, who would strike it in peace.
        if fight.crowd.ground_rest <= 0.0 {
            let others: Vec<Vec3> = heroes
                .iter()
                .filter(|(who, hero, alive)| Some(*who) != fight.target && !alive.is_down() && alive.arriving == 0.0 && hero.grounded && hero.at.distance(body.at) <= NEAR)
                .map(|(_, hero, _)| hero.at)
                .collect();
            if !others.is_empty() {
                fight.crowd.ground_rest = match kind {
                    Dweller::Elder => ELDER_GROUND_REST,
                    _ if kind.guards() => GUARDS_GROUND_REST,
                    // Friends help each other up: with more of them it may ask a little less.
                    _ => GROUND_REST * (1.0 + 0.2 * (fight.friends() - 1) as f32),
                };
                for at in others {
                    commands.spawn((Blast::warned(me, Side::Foes, Seeds::default(), at, GROUND_HURTS * arms.might(), GROUND_WARNS), Upheaved));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fight::Fighter, testing::*};
    use bevy_app::App;

    fn friend(app: &mut App, id: u8, at: Vec3) -> Entity {
        app.world_mut().spawn((Player(id), Arms::hero(), Body::new(at), Fighter::new(Side::Heroes), Vitals::hero(at))).id()
    }

    fn blasts(app: &mut App) -> usize {
        app.world_mut().query::<&Blast>().iter(app.world()).filter(|blast| blast.warns()).count()
    }

    #[test]
    fn alone_nothing_changes() {
        let (mut app, _, at) = arena();
        let elder = facing(&mut app, at, Dweller::Elder, 9.0);
        app.world_mut().get_mut::<Vitals>(elder).unwrap().health = 10.0;
        run(&mut app, 60 * 8);
        assert_eq!(app.world_mut().query::<&Called>().iter(app.world()).count(), 0);
        assert!(app.world().get::<Fight>(elder).unwrap().crowd.blows == 0);
    }

    #[test]
    fn a_group_brings_up_the_ground_under_those_not_hunted_and_calls_small_ones_once() {
        let (mut app, hero, at) = arena();
        let two = friend(&mut app, 1, at + Vec3::X);
        let elder = facing(&mut app, at, Dweller::Elder, 4.0);
        app.world_mut().get_mut::<Body>(two).unwrap().at = at + Vec3::Z * 7.0;
        run(&mut app, 4);
        assert!(blasts(&mut app) >= 1, "nothing under who stands far");
        app.world_mut().get_mut::<Vitals>(elder).unwrap().health = 10.0;
        for _ in 0..3 {
            app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 100.0;
            run(&mut app, 60);
        }
        assert_eq!(app.world_mut().query::<&Called>().iter(app.world()).count(), 2);
    }

    #[test]
    fn it_turns_on_who_strikes_its_back() {
        let (mut app, hero, at) = arena();
        let two = friend(&mut app, 1, at - Vec3::Z * 7.0);
        let elder = dummy(&mut app, at, Dweller::Elder, 4.0);
        let mut brain = Brain::new(at - Vec3::Z * 4.0, 3);
        brain.mood = Mood::Hunt;
        app.world_mut().entity_mut(elder).insert(brain);
        run(&mut app, 3);
        app.world_mut().get_mut::<Fight>(elder).unwrap().target = Some(hero);
        let behind = app.world().get::<Body>(elder).unwrap().forward();
        app.world_mut().write_message(Struck { by: two, victim: elder, at, towards: behind, attack: Attack::Slash, seeds: Seeds::default(), deadly: false, behind: false });
        let turned = (0..60 * 3).any(|_| {
            app.update();
            app.world().get::<Fighter>(elder).unwrap().swing == Some(Attack::Lash)
        });
        assert!(turned);
    }
}
