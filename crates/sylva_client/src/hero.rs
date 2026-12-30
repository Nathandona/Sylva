//! The wanderer: how the simulated body looks and moves on screen.

use crate::camera::Orbit;
use crate::{cloth, effects::Edge, flask, glider, look::Ink, meshing::mesh_of, shatter::Crumbs, clothes, wanderer::{SHIN, THIGH, UNIT, arm, head, dagger, scarf, shield, staff, sword, thigh, torso}};
use bevy::{math::Affine3A, prelude::*};
use sylva_worldgen::Assembly;
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    spells::meteor::METEOR_FALLS,
    Body, Player, SimSystems,
    arms::{Arms, Attack, Gear, Seed, Weapon},
    fight::{FLINCH, Fighter, Side, Vitals},
    glide::{STRIDE, stride_pace},
    movement::ROLL_TIME,
    shield::{Guarded, Stopped},
    risk::Flasks,
    spell::{Flies, Flight},
    wear::{Outfit, Spot},
};

pub struct HeroPlugin;

impl Plugin for HeroPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn.run_if(not(resource_exists::<sylva_net::Guest>)))
            .add_systems(PreUpdate, friends.after(sylva_net::Received))
            .add_systems(Update, (cloth::dress, cloth::redress, rearm, reclothe, animate, cloth::flow).chain().after(SimSystems));
    }
}

/// Drawn body of a player, and what its animation remembers between frames.
impl Hero {
    /// How far the body banks under the leaf, in radians.
    pub fn bank_in_air(&self) -> f32 {
        self.roll_in_air
    }

    /// Where the legs are in their turn, and how fast it goes over the ground, for the steps.
    pub fn gait(&self) -> (f32, f32) {
        (self.stride, self.pace)
    }
}

#[derive(Component)]
pub struct Hero {
    /// Where the feet are, without the bounce of the animation. The camera follows this.
    pub feet: Vec3,
    /// Height the camera uses. It trails behind, so that a jump is seen to rise.
    pub eye: f32,
    stride: f32,
    pace: f32,
    yaw: f32,
    bank: f32,
    air: f32,
    /// 1 at full speed upwards, -1 downwards.
    rising: f32,
    /// Fastest fall since leaving the ground, to land harder from higher.
    fall: f32,
    /// How far the knees are bent, 0 to 1.
    crouch: f32,
    /// How curled up the body is, 0 to 1.
    pub tuck: f32,
    /// Where the cloak is sewn on, from the feet, in metres.
    pub shoulders: Transform,
    /// How the staff is held in an attack, how much of it shows, and what it was when the attack began.
    stance: Stance,
    armed: f32,
    came_from: (Stance, f32),
    since: f32,
    /// 0 with the staff in hand, 1 with the daggers. In between, one goes and the other comes.
    pub pair: f32,
    /// The weapon as it is drawn.
    holds: Option<Gear>,
    /// The clothes as they are drawn.
    wears: Outfit,
    /// 1 with the gourd at the mouth.
    drink: f32,
    /// How open the leaf is, how much the body hangs from it, and how it swings: back and sideways.
    pub open: f32,
    glides: f32,
    pub pitch: f32,
    roll_in_air: f32,
    /// 1 with the sword and shield in the hands, 0 with them on the back.
    pub drawn: f32,
    /// Whether there is a shield at all, for the cloak under it.
    pub slung: bool,
    /// The push back of the shield when something meets it, or forward when it parries.
    jolt: f32,
    /// How much of a climb this is, and where hands and feet are in their turn.
    climbs: f32,
    hands: f32,
    /// 0 to 1 as the stride grows.
    pub strides: f32,
}

/// A moment of an attack. Positions in `UNIT`s from the feet, angles in radians.
#[derive(Clone, Copy, Default)]
struct Stance {
    /// Where the right hand reaches.
    hand: Vec3,
    /// Where the staff points: around the body (0 ahead, positive to the left), and up.
    around: f32,
    up: f32,
    twist: f32,
    /// Forwards when negative.
    lean: f32,
    /// How low, and how far apart the legs are.
    low: f32,
    /// The left hand and its blade, with daggers. It helps to hold a staff.
    left: Vec3,
    left_around: f32,
    left_up: f32,
}

impl Stance {
    fn lerp(self, to: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            hand: self.hand.lerp(to.hand, t),
            around: mix(self.around, to.around),
            up: mix(self.up, to.up),
            twist: mix(self.twist, to.twist),
            lean: mix(self.lean, to.lean),
            low: mix(self.low, to.low),
            left: self.left.lerp(to.left, t),
            left_around: mix(self.left_around, to.left_around),
            left_up: mix(self.left_up, to.left_up),
        }
    }

    /// Gathering a spell, then letting it go. The staff is raised high and thrust forward. The
    /// daggers are drawn wide apart behind, then thrown together in front.
    fn casting(weapon: Weapon, seed: Seed) -> [Self; 2] {
        let stance = |hand: [f32; 3], around, up, twist, lean, low| Self { hand: hand.into(), around, up, twist, lean, low, ..default() };
        if weapon == Weapon::Sword {
            let ready = stance([9.0, 24.0, 3.0], -0.6, 1.8, -0.4, 0.15, 0.2).with_left([-7.0, 25.0, -4.0], 0.2, 0.7);
            let through = match seed {
                // The rim of the shield struck on the ground, ice running out of it.
                Seed::Frost => stance([10.0, 13.0, 3.0], -1.4, 0.0, 0.3, -0.45, 0.9).with_left([-2.0, 8.0, -9.0], 0.0, -0.5),
                // Sword point and shield rim driven down together.
                Seed::Thorn => stance([3.0, 14.0, -9.0], 0.2, -1.4, 0.2, -0.4, 0.8).with_left([-5.0, 11.0, -8.0], 0.3, -0.4),
                // The shield raised to the sky.
                Seed::Bloom => stance([9.0, 12.0, -1.0], -0.5, -0.6, 0.1, 0.12, 0.15).with_left([-3.0, 28.0, -3.0], 0.0, 1.25),
                Seed::Ember => return Self::of(Attack::Bash),
                // All the way round with the blade.
                Seed::Gale => return [
                    stance([13.0, 19.0, 4.0], -2.8, 0.1, -1.1, 0.05, 0.4).with_left([-8.0, 17.0, -5.0], 0.2, 0.0),
                    stance([-6.0, 17.0, -7.0], 3.0, 0.0, 1.2, -0.2, 0.6).with_left([-12.0, 15.0, 3.0], 1.9, 0.0),
                ],
            };
            [ready, through]
        } else if weapon == Weapon::Daggers {
            [
                stance([14.0, 23.0, 6.0], -2.2, 1.0, 0.0, 0.22, 0.45).with_left([-14.0, 23.0, 6.0], 2.2, 1.0),
                stance([3.0, 17.0, -10.0], 0.25, 0.1, 0.0, -0.34, 0.6).with_left([-3.0, 17.0, -10.0], -0.25, 0.1),
            ]
        } else {
            [
                stance([10.0, 27.0, 2.0], -0.2, 1.75, -0.6, 0.24, 0.1),
                stance([3.0, 19.0, -11.0], 0.0, 0.3, 0.5, -0.32, 0.55),
            ]
        }
    }

    /// The daggers' moves that follow some spells: leaping back with the blades before them, dashing
    /// with them spread, both raised on the way up, both pointed at the ground on the way down.
    fn flying(flight: &Flight) -> Self {
        let stance = |hand: [f32; 3], around, up, lean, low| Self { hand: hand.into(), around, up, lean, low, ..default() };
        match flight.kind {
            // Head down behind the shield.
            Flies::Charge => stance([11.0, 13.0, 5.0], -2.5, 0.1, -0.55, 0.6).with_left([-1.0, 16.0, -9.0], 0.0, 0.0),
            Flies::Back => stance([10.0, 17.0, -8.0], -0.7, -0.15, 0.3, 0.3).with_left([-10.0, 17.0, -8.0], 0.7, -0.15),
            Flies::Forth | Flies::Drawn | Flies::Step => Self::of(Attack::Dash)[1],
            Flies::Leap if flight.age < METEOR_FALLS * 0.5 => stance([8.0, 29.0, 1.0], -0.3, 1.9, 0.18, 0.1).with_left([-8.0, 29.0, 1.0], 0.3, 1.9),
            Flies::Leap => stance([4.0, 15.0, -9.0], 0.1, -1.35, -0.7, 0.2).with_left([-4.0, 15.0, -9.0], -0.1, -1.35),
            Flies::Dive if flight.age < RISES => stance([8.0, 29.0, 1.0], -0.3, 1.9, 0.18, 0.1).with_left([-8.0, 29.0, 1.0], 0.3, 1.9),
            Flies::Dive => stance([4.0, 15.0, -9.0], 0.1, -1.35, -0.7, 0.2).with_left([-4.0, 15.0, -9.0], -0.1, -1.35),
        }
    }

    fn with_left(self, left: [f32; 3], left_around: f32, left_up: f32) -> Self {
        Self { left: left.into(), left_around, left_up, ..self }
    }

    /// The same, done by the other hand.
    fn mirrored(self) -> Self {
        let flip = |v: Vec3| v * Vec3::new(-1.0, 1.0, 1.0);
        Self {
            hand: flip(self.left),
            around: -self.left_around,
            up: self.left_up,
            left: flip(self.hand),
            left_around: -self.around,
            left_up: self.up,
            twist: -self.twist,
            ..self
        }
    }

    /// Behind the shield: it covers the body, the sword waits at the hip to answer.
    fn guard() -> Self {
        Self { hand: Vec3::new(9.0, 12.0, 1.0), around: -0.35, up: 0.25, twist: -0.15, lean: -0.12, low: 0.4, left: Vec3::new(-1.0, 16.5, -8.0), left_around: 0.0, left_up: 0.05 }
    }

    /// Drawn back, then at the end of the blow.
    fn of(attack: Attack) -> [Self; 2] {
        let stance = |hand: [f32; 3], around, up, twist, lean, low| Self { hand: hand.into(), around, up, twist, lean, low, ..default() };
        match attack {
            // The crook is thrown forwards, from one side, then the other, then with the whole body.
            Attack::Bolt | Attack::Spit | Attack::WindCut | Attack::Gust | Attack::Roar | Attack::Coals | Attack::Shards => [
                stance([10.0, 19.0, 4.0], -0.6, 1.3, -0.5, 0.04, 0.12),
                stance([4.0, 18.0, -9.0], 0.05, 0.4, 0.4, -0.14, 0.28),
            ],
            Attack::SecondBolt => [
                stance([0.0, 21.0, -6.0], 1.0, 1.35, 0.5, 0.02, 0.12),
                stance([7.0, 18.0, -9.0], -0.15, 0.4, -0.25, -0.14, 0.28),
            ],
            // The staff goes up beside the hat, not through it.
            Attack::GreatBolt => [
                stance([11.0, 26.0, 2.0], 0.4, 2.0, -0.6, 0.18, 0.25),
                stance([3.0, 16.0, -10.0], 0.05, 0.2, 0.45, -0.34, 0.6),
            ],
            Attack::Push | Attack::Blast | Attack::Claw | Attack::Tumble | Attack::GreatClaw | Attack::Rake | Attack::Pounce | Attack::Dart | Attack::Butt | Attack::Pincer | Attack::Sting | Attack::Snap | Attack::Burrow | Attack::Scour | Attack::Scythe | Attack::Backswing | Attack::Stoop
            | Attack::Reap | Attack::Fell | Attack::Twin | Attack::Respit | Attack::Bristle | Attack::Stomp | Attack::Maul | Attack::Lash | Attack::Crush | Attack::Wake | Attack::Peck | Attack::Redart | Attack::Wingsweep | Attack::Trample | Attack::Toll | Attack::Halo | Attack::Swat | Attack::Hex | Attack::Warded | Attack::Echo | Attack::Landing
            | Attack::Puff | Attack::Lob | Attack::Spores | Attack::Clamp | Attack::Stamp | Attack::Dazzle | Attack::Tendril | Attack::Buffet | Attack::Swoop | Attack::Scales | Attack::Downpour => [
                stance([12.0, 18.0, 5.0], -2.1, 0.35, -0.75, 0.02, 0.25),
                stance([-3.0, 14.0, -9.0], 1.6, -0.12, 0.7, -0.22, 0.45),
            ],
            // Raised upright, then its foot driven into the ground.
            Attack::Roots | Attack::Quake | Attack::Upheaval | Attack::Spell => [
                stance([7.0, 25.0, -7.0], 0.0, 1.5, -0.15, 0.1, 0.15),
                stance([4.0, 12.0, -9.0], 0.0, 1.35, 0.15, -0.4, 0.85),
            ],
            // One blade goes through while the other guards, then they trade places.
            Attack::Slash => [
                stance([14.0, 20.0, 4.0], -2.0, 0.35, -0.85, -0.05, 0.3).with_left([-5.0, 16.0, -8.0], -0.5, 0.35),
                stance([-3.0, 16.0, -10.0], 1.3, -0.1, 0.8, -0.24, 0.5).with_left([-13.0, 13.0, 5.0], 2.3, -0.1),
            ],
            Attack::BackSlash => Self::of(Attack::Slash).map(Self::mirrored),
            // The sword goes level from one side to the other, the shield pulled out of its way.
            Attack::Cut => [
                stance([12.0, 19.0, 3.0], -2.2, 0.35, -0.7, 0.04, 0.3).with_left([-5.0, 15.0, -8.0], -0.1, 0.0),
                stance([-3.0, 15.0, -10.0], 1.5, -0.1, 0.75, -0.24, 0.5).with_left([-10.0, 14.0, -3.0], 0.9, 0.0),
            ],
            // And back.
            Attack::BackCut => [
                stance([-3.0, 18.0, -8.0], 2.1, 0.3, 0.75, 0.0, 0.35).with_left([-10.0, 14.0, -3.0], 0.9, 0.0),
                stance([12.0, 16.0, -6.0], -1.4, 0.0, -0.6, -0.2, 0.5).with_left([-5.0, 15.0, -8.0], -0.1, 0.0),
            ],
            // High over the hat's shoulder, then down with the whole body.
            Attack::Cleave => [
                stance([10.0, 27.0, 3.0], -0.35, 2.2, -0.4, 0.22, 0.25).with_left([-6.0, 18.0, -7.0], 0.1, 0.2),
                stance([3.0, 12.0, -10.0], 0.1, -0.55, 0.4, -0.46, 0.75).with_left([-10.0, 13.0, 0.0], 1.2, 0.0),
            ],
            // Coiled behind the shield, then the point straight out.
            Attack::Riposte => [
                stance([11.0, 16.0, 6.0], 0.0, 0.05, -0.9, 0.1, 0.45).with_left([-2.0, 17.0, -8.0], 0.0, 0.0),
                stance([3.0, 17.0, -13.0], 0.02, 0.02, 0.65, -0.36, 0.7).with_left([-10.0, 14.0, -1.0], 1.0, 0.0),
            ],
            // The shield drawn in, then thrown out with the shoulder behind it.
            Attack::Bash => [
                stance([10.0, 14.0, 2.0], -0.9, 0.2, 0.55, 0.12, 0.45).with_left([-5.0, 15.0, -3.0], 0.35, 0.0),
                stance([11.0, 13.0, 5.0], -2.0, 0.0, -0.6, -0.38, 0.6).with_left([0.0, 17.0, -12.0], -0.1, 0.0),
            ],
            // Both raised wide, then crossed all the way down.
            Attack::CrossCut => [
                stance([13.0, 27.0, 2.0], -0.7, 1.7, 0.0, 0.2, 0.2).with_left([-13.0, 27.0, 2.0], 0.7, 1.7),
                stance([-2.0, 12.0, -9.0], 0.9, -0.45, 0.0, -0.46, 0.75).with_left([2.0, 12.0, -9.0], -0.9, -0.45),
            ],
            // Coiled, blades behind. Then an arrow, with the blades spread like wings.
            Attack::Dash => [
                stance([11.0, 14.0, 8.0], -2.6, 0.1, -0.25, -0.5, 0.95).with_left([-9.0, 15.0, -6.0], -0.9, 0.2),
                stance([14.0, 18.0, 5.0], -1.9, 0.05, 0.0, -0.62, 0.9).with_left([-14.0, 18.0, 5.0], 1.9, 0.05),
            ],
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum Limb {
    Torso,
    LeftThigh,
    RightThigh,
    LeftShin,
    RightShin,
    LeftArm,
    RightArm,
    Scarf,
    Head,
    Staff,
    RightBlade,
    LeftBlade,
    /// Only there while drinking.
    Gourd,
    /// The knight's.
    Shield,
}

pub fn spawn(
    mut commands: Commands,
    place: Res<sylva_sim::Place>,
    me: Res<crate::Me>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut orbit: ResMut<Orbit>,
) {
    // A new journey begins on a road, looking along the way to the first great tree.
    let home = place.0.home();
    let at = home.start;
    let yaw = home.steps.first().map_or(0.0, |first| sylva_sim::movement::heading((first.at - at).xz()));
    orbit.yaw = yaw;
    let id = commands.spawn((crate::journey::Bound, me.0, Body { yaw, ..Body::new(at) },
        Arms::hero(), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
    dress(&mut commands, &ink, &mut meshes, id, me.0, at, yaw);
}

fn friends(
    mut commands: Commands,
    new: Query<(Entity, &Player, &Body), (Without<Hero>, With<Arms>, With<Fighter>, With<Vitals>)>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (id, player, body) in &new {
        dress(&mut commands, &ink, &mut meshes, id, *player, body.at, body.yaw);
    }
}

pub fn dye(mut shape: Assembly, player: Player) -> Assembly {
    use sylva_worldgen::{Mat, VoxelModel};
    // Four cloaks, by the seat in the world.
    let (light, dark) = match player.0 % 4 {
        1 => (Mat::Ochre, Mat::Earth),
        2 => (Mat::Cloud, Mat::Rock),
        3 => (Mat::LeafLight, Mat::LeafDark),
        _ => return shape,
    };
    for part in &mut shape.parts {
        part.model = VoxelModel::from_fn(part.model.size, |p| {
            let mat = part.model.get(p);
            if mat == 0 { return None }
            Some(match Mat::ALL[mat as usize - 1] {
                Mat::Cinnabar => light,
                Mat::CinnabarDark => dark,
                other => other,
            })
        });
    }
    shape
}

fn dress(commands: &mut Commands, ink: &Ink, meshes: &mut Assets<Mesh>, id: Entity, player: Player, at: Vec3, yaw: f32) {
    let limbs = [
        (Limb::Torso, torso()),
        (Limb::LeftThigh, thigh()),
        (Limb::RightThigh, thigh()),
        (Limb::LeftShin, clothes::shin(None)),
        (Limb::RightShin, clothes::shin(None)),
        (Limb::LeftArm, arm(0.45)),
        (Limb::RightArm, arm(0.0)),
        (Limb::Scarf, dye(scarf(), player)),
        (Limb::Head, head(None)),
        (Limb::Staff, staff(&Gear::worn(Weapon::Staff))),
        (Limb::RightBlade, dagger(&Gear::worn(Weapon::Daggers))),
        (Limb::LeftBlade, dagger(&Gear::worn(Weapon::Daggers))),
        (Limb::Gourd, flask::gourd(true, UNIT * 0.6)),
        (Limb::Shield, shield(&Gear::worn(Weapon::Sword))),
    ];
    commands.entity(id)
        .insert((
            Hero { feet: at, eye: at.y, stride: 0.0, pace: 0.0, yaw, bank: 0.0, air: 0.0, rising: 0.0, fall: 0.0, crouch: 0.0, tuck: 0.0, shoulders: Transform::IDENTITY, stance: Stance::default(), armed: 0.0, came_from: default(), since: 0.0, pair: 0.0, holds: None, wears: Outfit::default(), drink: 0.0, drawn: 0.0, slung: false, jolt: 0.0, open: 0.0, glides: 0.0, pitch: 0.0, roll_in_air: 0.0, climbs: 0.0, hands: 0.0, strides: 0.0 },
            Edge::default(),
            Transform::from_translation(at),
            Visibility::default(),
        ))
        .with_children(|hero| {
            for (limb, shape) in limbs {
                hero.spawn((
                    limb,
                    Crumbs::of(&shape),
                    Mesh3d(meshes.add(mesh_of(&shape))),
                    MeshMaterial3d(ink.0.clone()),
                    Transform::default(),
                ));
            }
        });
}

/// Puts the weapon that was just taken in the hero's hands. One of another kind keeps its look
/// while it goes away.
fn rearm(
    mut heroes: Query<(&Arms, &mut Hero, &Children), Changed<Arms>>,
    mut limbs: Query<(&Limb, &mut Mesh3d, &mut Crumbs)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (arms, mut hero, children) in &mut heroes {
        if hero.holds == Some(arms.gear) {
            continue;
        }
        hero.holds = Some(arms.gear);
        let shape = match arms.weapon() {
            Weapon::Daggers => dagger(&arms.gear),
            Weapon::Sword => sword(&arms.gear),
            _ => staff(&arms.gear),
        };
        let (new, crumbs) = (meshes.add(mesh_of(&shape)), Crumbs::of(&shape));
        let knight = (arms.weapon() == Weapon::Sword).then(|| {
            let shape = shield(&arms.gear);
            (meshes.add(mesh_of(&shape)), Crumbs::of(&shape))
        });
        for child in children.iter() {
            let Ok((limb, mut mesh, mut pieces)) = limbs.get_mut(child) else { continue };
            if matches!(limb, Limb::Shield) && let Some((new, crumbs)) = &knight {
                (mesh.0, *pieces) = (new.clone(), crumbs.clone());
                continue;
            }
            let held = match limb {
                // The sword takes the place of the staff in the right hand.
                Limb::Staff => arms.weapon() != Weapon::Daggers,
                Limb::RightBlade | Limb::LeftBlade => arms.weapon() == Weapon::Daggers,
                _ => false,
            };
            if held {
                (mesh.0, *pieces) = (new.clone(), crumbs.clone());
            }
        }
    }
}

/// Changes the hat and the boots. The cloak is in `cloth.rs`.
fn reclothe(
    mut heroes: Query<(&Arms, &mut Hero, &Children), Changed<Arms>>,
    mut limbs: Query<(&Limb, &mut Mesh3d, &mut Crumbs)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (arms, mut hero, children) in &mut heroes {
        let worn = |outfit: &Outfit| (outfit.at(Spot::Hat), outfit.at(Spot::Boots));
        let ((hat, boots), old) = (worn(&arms.outfit), worn(&hero.wears));
        if (hat, boots) == old {
            continue;
        }
        hero.wears = arms.outfit;
        for child in children.iter() {
            let Ok((limb, mut mesh, mut pieces)) = limbs.get_mut(child) else { continue };
            let shape = match limb {
                Limb::Head if hat != old.0 => head(hat),
                Limb::LeftShin | Limb::RightShin if boots != old.1 => clothes::shin(boots),
                _ => continue,
            };
            (mesh.0, *pieces) = (meshes.add(mesh_of(&shape)), Crumbs::of(&shape));
        }
    }
}

/// Where each limb is, in `UNIT`s from the feet.
pub struct Pose {
    pub torso: Transform,
    pub thighs: [Transform; 2],
    pub shins: [Transform; 2],
    pub arms: [Transform; 2],
    pub cloak: Transform,
    pub head: Transform,
    pub staff: Transform,
    /// Right, then left.
    pub blades: [Transform; 2],
    pub gourd: Transform,
    pub shield: Transform,
}

/// What the pose depends on, all worked out from the simulated body.
struct Motion {
    time: f32,
    stride: f32,
    /// 0 standing, 1 walking or faster.
    moving: f32,
    /// 0 walking, 1 running.
    running: f32,
    bank: f32,
    air: f32,
    rising: f32,
    crouch: f32,
    /// 1 when curled into a ball.
    tuck: f32,
    /// Way of walking compared to where the body looks: right, and ahead.
    way: Vec2,
    stance: Stance,
    armed: f32,
    /// 1 with daggers in hand.
    pair: f32,
    /// 1 for a sword and shield, and 1 once they are in the hands.
    knight: f32,
    drawn: f32,
    /// 1 when just wounded.
    flinch: f32,
    /// 1 with the gourd at the mouth.
    drink: f32,
    /// 0 to 1 as the stride grows.
    strides: f32,
}

fn joint(at: Vec3, rotation: Quat) -> Transform {
    Transform::from_translation(at).with_rotation(rotation)
}

/// Heights when standing, in units.
const HIPS: f32 = 9.6;
const SHOULDERS: f32 = 19.4;
const NECK: f32 = 20.6;
/// From the hand to the tip of a dagger.
const DAGGER: f32 = 9.5;
/// From the hand to the tip of the sword.
const SWORD: f32 = 18.0;

fn pose(m: &Motion) -> Pose {
    let mix = |walk: f32, run: f32| walk + (run - walk) * m.running;
    let grounded = 1.0 - m.air;
    // Push off, gather at the top, then reach for the ground.
    let (up, down) = (m.rising.max(0.0), (-m.rising).max(0.0));
    let top = m.air * (1.0 - up - down);
    let (sin, cos) = m.stride.sin_cos();
    let step = m.moving * grounded * (1.0 - m.tuck);
    let breath = (m.time * 1.8).sin();
    // The legs stop walking to hold a blow.
    let step = step * (1.0 - m.armed * (m.stance.low * 2.0).min(0.85));
    let low = m.stance.low * m.armed * grounded;

    // Angle of a thigh, forward, and how much its knee is bent.
    let leg = |side: f32| {
        let (sin, cos) = (sin * -side, cos * -side);
        let swing = sin * mix(0.5, 0.85) * step
            // The knee leads when the foot is lifted on its way forward.
            + cos.max(0.0) * mix(0.25, 0.6) * step
            // Running, a jump is a long stride. On the spot, both knees come up.
            // In a blow the left foot goes ahead and the right one stays behind.
            + low * (0.45 - side * 0.5)
            + m.moving * side * (up * 0.6 + top * 0.85 + down * 0.35)
            + (1.0 - m.moving) * (up * -0.1 + top * 0.9 + down * 0.3)
            + m.crouch * 0.75
            + m.tuck * 2.1;
        let knee = 0.06
            + cos.max(0.0) * mix(0.75, 1.7) * step
            + top * (1.0 - side * 0.35 * m.moving)
            + down * 0.35
            + m.crouch * 1.4
            + low * 0.7
            + m.tuck * 2.2;
        (swing, knee)
    };
    let legs = [leg(-1.0), leg(1.0)];
    // The hips are as high as the leg that carries them allows, so feet stay on the ground.
    let reach = legs.map(|(swing, knee)| THIGH * swing.cos() + SHIN * (swing - knee).cos());
    let carried_by = reach[0].max(reach[1]) * grounded + (THIGH + SHIN) * 0.96 * m.air;
    let hop = step * m.running * 1.5 * sin * sin;
    let hips = Vec3::new(0.0, HIPS - (THIGH + SHIN) + carried_by + hop, 0.0);

    // Everything above the hips leans and turns together.
    let lean = -mix(0.05, 0.24) * m.moving - m.crouch * 0.3 - m.tuck * 0.55 - top * 0.12 + down * 0.1;
    let lean = lean - 0.22 * m.strides * m.moving * grounded;
    let lean = lean * (1.0 - m.armed) * (0.4 + 0.6 * m.way.y) + m.stance.lean * m.armed + m.flinch * 0.4;
    let twist = Quat::from_rotation_y(sin * mix(0.08, 0.16) * step + m.stance.twist * m.armed - m.flinch * 0.35);
    let tilt = Quat::from_rotation_z(m.bank + cos * 0.035 * step);
    // Curling up shortens the back.
    let curl = 1.0 - m.tuck * 0.35;
    let upper = joint(hips, tilt * Quat::from_rotation_x(lean) * twist);
    let above = |x: f32, y: f32, z: f32| upper.transform_point(Vec3::new(x, (y - HIPS) * curl, z));

    // Facing an enemy, the hero also walks sideways and backwards: legs swing the way they go.
    let ahead = 1.0 + (m.way.y.abs() - 1.0) * step * 0.7;
    let sideways = |i: usize| Quat::from_rotation_z(sin * (1.0 - 2.0 * i as f32) * 0.34 * m.way.x * step);
    let thighs = [0, 1].map(|i| {
        let side = i as f32 * 2.0 - 1.0;
        joint(hips + Vec3::new(1.9 * side, 0.4, m.tuck * -2.6), sideways(i) * Quat::from_rotation_x(legs[i].0 * ahead))
    });
    let shins = [0, 1].map(|i| {
        joint(thighs[i].transform_point(Vec3::NEG_Y * THIGH), sideways(i) * Quat::from_rotation_x(legs[i].0 * ahead - legs[i].1))
    });

    // Free arm: against the leg of its side. It lifts for balance in the air.
    let left_swing = sin * -mix(0.55, 1.0) * step + mix(0.0, 0.25) * step + m.tuck * 1.7;
    let left_out = -0.16 - breath * 0.015 - (up * 0.3 + top * 0.8 + down * 1.5) * (1.0 - m.tuck);

    // Staff arm: out to the side, so that the staff always passes clear of the hat.
    let reach = Vec3::new(0.62, -0.62, -0.48)
        .lerp(Vec3::new(0.42, -0.9, -0.1), m.running * m.moving)
        .lerp(Vec3::new(0.25, -0.5, -0.8), m.tuck)
        + Vec3::new(0.0, top * 0.25 + down * 0.55, sin * mix(0.16, 0.3) * step);
    let shoulder = above(5.0, SHOULDERS, 0.0);
    let swung = Quat::from_rotation_arc(Vec3::NEG_Y, (m.stance.hand - shoulder).normalize_or(Vec3::NEG_Y));
    let right = upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, reach.normalize());
    // With a dagger the arm hangs loose, and swings with the leg of the other side.
    let running = m.running * m.moving * (1.0 - m.tuck);
    let loose = |side: f32| {
        let reach = Vec3::new(0.38 * side, -0.86, -0.3)
            .lerp(Vec3::new(0.46 * side, -0.82, 0.12), running)
            .lerp(Vec3::new(0.2 * side, -0.5, -0.8), m.tuck)
            + Vec3::new((up * 0.1 + top * 0.35 + down * 0.7) * side, top * 0.3 + down * 0.5, sin * -side * mix(0.32, 0.72) * step - breath * 0.015);
        upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, reach.normalize())
    };
    let knight = m.knight > 0.5;
    // The sword is held low and a little out, the point ahead.
    let ready = upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::new(0.55, -0.75, -0.28 + sin * 0.2 * step).normalize());
    let right = if knight { loose(1.0).slerp(ready, m.drawn) } else { right.slerp(loose(1.0), m.pair) };
    let right = joint(shoulder, right.slerp(swung, m.armed));
    let hand = right.transform_point(Vec3::new(0.0, -9.0, 0.0));
    let upright = Quat::from_rotation_z(-0.1) * Quat::from_rotation_x(-0.08 + sin * 0.14 * step) * Quat::from_rotation_y(-0.6);
    let carried = Quat::from_rotation_z(-0.12) * Quat::from_rotation_x(-1.2 + sin * 0.12 * step);
    // Curled up, the staff lies along the axis of the roll, so it never hits the ground.
    let across = Quat::from_rotation_z(1.5);
    let held = upright.slerp(carried, (m.running * m.moving).max(m.air * 0.5)).slerp(across, m.tuck);
    let point = |around: f32, up: f32| Quat::from_rotation_y(around) * Quat::from_rotation_x(up - PI / 2.0);
    let aimed = point(m.stance.around, m.stance.up);
    let held = held.slerp(aimed, m.armed);
    // Blades point ahead and out. They dip as the arm goes back, and rise as it comes forward.
    let blade = |side: f32| point(side * mix(-0.35, -0.5), mix(-0.25, -0.45) + sin * side * mix(0.2, 0.6) * step).slerp(across, m.tuck);

    // The other hand helps to hold the staff in a blow.
    let shoulder = above(-5.0, SHOULDERS, 0.0);
    let free = upper.rotation * Quat::from_rotation_z(left_out) * Quat::from_rotation_x(left_swing);
    let grip = hand + held * Vec3::NEG_Y * 4.0 - shoulder;
    let holding = Quat::from_rotation_arc(Vec3::NEG_Y, grip.normalize_or(Vec3::NEG_Y));
    let left = if m.pair > 0.5 {
        let cutting = Quat::from_rotation_arc(Vec3::NEG_Y, (m.stance.left - shoulder).normalize_or(Vec3::NEG_Y));
        loose(-1.0).slerp(cutting, m.armed)
    } else if knight {
        // The shield arm is bent before the side, and goes where a blow or a guard takes it.
        let bearing = upper.rotation * Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::new(-0.3, -0.72, -0.62 + sin * -0.12 * step).normalize());
        let towards = Quat::from_rotation_arc(Vec3::NEG_Y, (m.stance.left - shoulder).normalize_or(Vec3::NEG_Y));
        loose(-1.0).slerp(bearing, m.drawn).slerp(towards, m.armed)
    } else {
        free.slerp(holding, m.armed * 0.9)
    };
    // Drinking, the free hand brings the gourd to the mouth.
    let mouth = above(-1.0, NECK + 0.5, -5.0);
    let raised = Quat::from_rotation_arc(Vec3::NEG_Y, (mouth - shoulder).normalize_or(Vec3::NEG_Y));
    let left = joint(shoulder, left.slerp(raised, m.drink));
    let left_hand = left.transform_point(Vec3::new(0.0, -9.0, 0.0));

    // The head stays level while the body moves under it.
    // Thrown back to drink.
    let look = tilt.slerp(Quat::IDENTITY, 0.6) * Quat::from_rotation_x(lean * 0.25 - m.tuck * 0.75 + m.drink * 0.3);
    // Sword and shield: on the back, or in the hands, or on their way over the shoulders.
    let moved = ramp(0.0, 1.0, m.drawn);
    let over = (moved * PI).sin();
    let (staff_at, staff_turn) = if knight {
        let slung = upper.rotation * Quat::from_rotation_z(2.5) * Quat::from_rotation_y(PI / 2.0);
        let trails = point(-0.25, -0.45 + sin * 0.12 * step).slerp(point(-0.85, -0.7 + sin * 0.2), running);
        let in_hand = trails.slerp(across, m.tuck).slerp(aimed, m.armed);
        (above(5.5, 20.0, 8.6).lerp(hand, moved) + Vec3::new(3.0, 4.0, 0.0) * over, slung.slerp(in_hand, moved))
    } else {
        (hand, held)
    };
    let facing = upper.rotation
        * Quat::from_rotation_y(0.55 + (m.stance.left_around - 0.55) * m.armed)
        * Quat::from_rotation_x(m.stance.left_up * m.armed);
    let slung = above(0.0, 14.2, 7.0);
    let borne = left_hand + facing * Vec3::new(0.0, 0.5, -1.2);
    let shield = joint(slung.lerp(borne, moved) + Vec3::new(-7.0, 1.0, 0.0) * over, (upper.rotation * Quat::from_rotation_y(PI)).slerp(facing, moved))
        .with_scale(Vec3::splat(m.knight));
    Pose {
        shield,
        torso: joint(above(0.0, HIPS, 0.0), upper.rotation).with_scale(Vec3::new(1.0, curl, 1.0 + m.tuck * 0.15)),
        thighs,
        shins,
        arms: [left, right],
        cloak: joint(above(0.0, SHOULDERS + 0.8, 0.0), upper.rotation)
            .with_scale(Vec3::new(1.0, 1.0 - m.tuck * 0.4, 1.0)),
        head: joint(above(0.0, NECK + breath * 0.1 - m.tuck * 1.5, -0.3 - m.tuck * 2.5), look).with_scale(Vec3::splat(1.0 - m.tuck * 0.2)),
        staff: joint(staff_at, staff_turn).with_scale(Vec3::splat(1.0 - ramp(0.0, 0.6, m.pair))),
        blades: [
            joint(hand, blade(1.0).slerp(aimed, m.armed)).with_scale(Vec3::splat(ramp(0.4, 1.0, m.pair))),
            joint(left_hand, blade(-1.0).slerp(point(m.stance.left_around, m.stance.left_up), m.armed)).with_scale(Vec3::splat(ramp(0.4, 1.0, m.pair) * (1.0 - m.drink))),
        ],
        // Bottom up, its neck to the lips.
        gourd: joint(left_hand, upper.rotation * Quat::from_rotation_x(-0.6 - m.drink * 1.5)).with_scale(Vec3::splat(ramp(0.2, 0.6, m.drink))),
    }
}

/// Metres from the feet to the tip of a staff held up.
pub const STANDS: f32 = 2.6;

/// The hero standing still, in what is given: all the limbs as one shape, around its middle, for
/// the boards to show. A metre of it is `1.0 / STANDS`.
pub fn figure(gear: &Gear, outfit: &Outfit) -> Assembly {
    let daggers = gear.kind == Weapon::Daggers;
    let knight = (gear.kind == Weapon::Sword) as i32 as f32;
    let pose = pose(&Motion {
        time: 0.0, stride: 0.0, moving: 0.0, running: 0.0, bank: 0.0, air: 0.0, rising: 0.0, crouch: 0.0, tuck: 0.0, way: Vec2::Y,
        stance: Stance::default(), armed: 0.0, pair: if daggers { 1.0 } else { 0.0 }, knight, drawn: knight, flinch: 0.0, drink: 0.0, strides: 0.0,
    });
    let [hat, cloak, boots] = Spot::ALL.map(|spot| outfit.at(spot));
    let mut limbs = vec![
        (torso(), pose.torso),
        (thigh(), pose.thighs[0]),
        (thigh(), pose.thighs[1]),
        (clothes::shin(boots), pose.shins[0]),
        (clothes::shin(boots), pose.shins[1]),
        (arm(0.45), pose.arms[0]),
        (arm(0.0), pose.arms[1]),
        (scarf(), pose.cloak),
        (clothes::cloak(cloak), pose.cloak),
        (head(hat), pose.head),
    ];
    if daggers {
        limbs.extend(pose.blades.map(|at| (dagger(gear), at)));
    } else if knight > 0.0 {
        limbs.push((sword(gear), pose.staff));
        limbs.push((shield(gear), pose.shield));
    } else {
        limbs.push((staff(gear), pose.staff));
    }
    let mut out = Assembly::default();
    let down = Affine3A::from_translation(Vec3::new(0.0, -STANDS / 2.0, 0.0));
    let small = Affine3A::from_scale(Vec3::splat(1.0 / STANDS));
    for (shape, mut at) in limbs {
        at.translation *= UNIT;
        out.parts.extend(shape.transformed(small * down * at.compute_affine()));
    }
    out
}

/// Lowest point of the body once turned, so that a roll follows the ground.
fn lowest(pose: &Pose, turn: Quat) -> f32 {
    let feet = pose.shins.iter().flat_map(|shin| [-3.0, 1.5].map(|z| shin.transform_point(Vec3::new(0.0, -SHIN, z))));
    let back = [(0.0, -3.5), (0.0, 3.5), (11.0, -3.0), (11.0, 3.0)]
        .map(|(y, z)| pose.torso.transform_point(Vec3::new(0.0, y, z)));
    let hat = [(6.0, -9.0), (6.0, 9.0), (10.0, 0.0)].map(|(y, z)| pose.head.transform_point(Vec3::new(0.0, y, z)));
    // A shield on the back is what touches the ground first.
    let slung = [-5.0, 0.0, 5.0].map(|y| pose.shield.transform_point(Vec3::new(0.0, y, 2.0) * pose.shield.scale.x.min(1.0)));
    feet.chain(back).chain(hat).chain(slung).map(|p| (turn * p).y).fold(f32::MAX, f32::min)
}

pub fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Share of a roll's full turn done after `t` of its time: it leans into the turn, then keeps
/// an even pace, as fast as the ground passes under it.
fn turned_over(t: f32) -> f32 {
    let t = ((t - 0.04) / 0.8).clamp(0.0, 1.0);
    let even = t + (t * TAU).sin() * -0.05;
    even.clamp(0.0, 1.0)
}

/// A dive goes up this long, then comes down. In seconds.
const RISES: f32 = 0.34;
/// Seconds without a blow before sword and shield go back on the back.
const SHEATHES: f32 = 4.0;
/// How high a leap back hops, for the eyes only, in metres.
const HOPS: f32 = 0.75;
const HOP_LASTS: f32 = 0.35;

/// Draws the staff back, strikes, then lets go. The simulation keeps the time.
fn take_stance(hero: &mut Hero, fighter: &Fighter, weapon: Weapon, ease: f32) {
    if let Some(flight) = &fighter.flight {
        hero.stance = hero.stance.lerp(Stance::flying(flight), (ease * 3.0).min(1.0));
        hero.armed = 1.0;
        return;
    }
    if fighter.swing.is_none() && fighter.shield.up {
        let up = (ease * 2.5).min(1.0);
        hero.stance = hero.stance.lerp(Stance::guard(), up);
        hero.armed += (1.0 - hero.armed) * up;
        hero.since = f32::MAX;
        return;
    }
    let Some(attack) = fighter.swing else {
        hero.armed -= hero.armed * ease;
        hero.since = f32::MAX;
        return;
    };
    let casting = attack == Attack::Spell;
    let [ready, through] = if casting { Stance::casting(weapon, fighter.casting.map_or(Seed::Frost, |spell| spell.seed())) } else { Stance::of(attack) };
    if fighter.since < hero.since {
        let stance = if hero.armed < 0.15 { ready } else { hero.stance };
        hero.came_from = (stance, hero.armed);
    }
    hero.since = fighter.since;
    let blow = attack.blow();
    let (from, armed) = hero.came_from;
    let since = fighter.since;
    if since < blow.windup {
        let t = 1.0 - (1.0 - since / blow.windup).powi(3);
        hero.stance = from.lerp(ready, t);
        hero.armed = armed + (1.0 - armed) * t;
        // Holding back all that power is hard.
        hero.stance.twist += (fighter.charge * 90.0).sin() * 0.03 * fighter.charge;
        hero.stance.lean += fighter.charge * 0.08;
    } else {
        let t = ((since - blow.windup) / blow.strike).min(1.0);
        // A spell is thrown past its mark, and comes back to it.
        let along = if casting { 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2) } else { 1.0 - (1.0 - t).powi(2) };
        hero.stance = ready.lerp(through, along);
        let after = (since - blow.windup - blow.strike) / blow.recover;
        hero.armed = 1.0 - ramp(0.45, 1.0, after);
    }
}

pub fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut heroes: Query<(Entity, &Body, &mut Hero, &mut Transform, &mut Edge, &Fighter, &Vitals, &Arms, &Children, &Flasks)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Hero>>,
    mut guarded: MessageReader<Guarded>,
) {
    let stops: Vec<Guarded> = guarded.read().copied().collect();
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (who, body, mut hero, mut root, mut edge, fighter, vitals, arms, children, flasks) in &mut heroes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - hero.feet.y;
        // Voxel steps are smoothed, so they shake neither the hero nor the camera.
        let height = hero.feet.y + gap * if body.grounded && gap.abs() < 1.0 { ease(18.0) } else { 1.0 };
        hero.feet = at.with_y(height);

        hero.eye += (height - hero.eye) * ease(if body.grounded { 12.0 } else { 6.0 });

        let speed = body.velocity.xz().length();
        hero.pace += (speed - hero.pace) * ease(12.0);
        // Steps per second grow less than speed does: running also takes longer steps.
        let flat = body.velocity.xz();
        let forward = body.forward();
        let way = if speed > 0.3 { Vec2::new(flat.dot(Vec2::new(-forward.y, forward.x)), flat.dot(forward)) / speed } else { Vec2::Y };
        let backwards = if way.y < -0.3 { -1.0 } else { 1.0 };
        hero.stride = (hero.stride + backwards * (hero.pace * 0.43).min(0.95 + hero.pace * 0.21) * TAU * dt).rem_euclid(TAU);
        if hero.air > 0.8 {
            // Land on the leg that is in front.
            hero.stride = 0.75 * TAU;
        }
        let turned = (body.yaw - hero.yaw + PI).rem_euclid(TAU) - PI;
        hero.yaw = body.yaw;
        let opens = if body.gliding { 1.0 } else { -1.0 };
        hero.open = (hero.open + opens * dt / glider::UNFOLDS).clamp(0.0, 1.0);
        hero.glides += (body.gliding as i32 as f32 - hero.glides) * ease(14.0);
        let pitch = if body.gliding { glider::trail(speed) } else { 0.0 };
        hero.pitch += (pitch - hero.pitch) * ease(3.5);
        let banked = if body.gliding { (turned / dt.max(0.001) * 0.36).clamp(-0.62, 0.62) } else { 0.0 };
        hero.roll_in_air += (banked - hero.roll_in_air) * ease(6.0);
        let climbing = body.climbing.is_some() && body.mantle == 0.0;
        hero.climbs += (climbing as i32 as f32 - hero.climbs) * ease(14.0);
        hero.hands += body.velocity.length() * dt * 3.6;
        let strides = ((stride_pace(body) - 1.0) / (STRIDE - 1.0)).clamp(0.0, 1.0);
        hero.strides += (strides - hero.strides) * ease(8.0);
        let bank = (turned / dt.max(0.001) * hero.pace * 0.006).clamp(-0.22, 0.22);
        hero.bank += (bank - hero.bank) * ease(8.0);
        hero.air += (if body.grounded { 0.0 } else { 1.0 } - hero.air) * ease(24.0);
        if body.gliding || body.climbing.is_some() {
            // No hard landing after a soft flight.
            hero.fall = 0.0;
        }
        hero.rising += ((body.velocity.y / 7.0).clamp(-1.0, 1.0) - hero.rising) * ease(20.0);
        if body.grounded {
            hero.crouch = hero.crouch.max((-hero.fall - 3.0).max(0.0) / 7.0).min(1.0);
            hero.fall = 0.0;
        } else if !body.gliding && body.climbing.is_none() {
            hero.fall = hero.fall.min(body.velocity.y);
        }
        hero.crouch *= (-9.0 * dt).exp();

        let rolled = if body.roll > 0.0 { 1.0 - body.roll / ROLL_TIME } else { 0.0 };
        // Dive, roll over the back, then come up through a crouch.
        let tuck = ramp(0.02, 0.32, rolled) * (1.0 - ramp(0.6, 1.0, rolled));
        if rolled > 0.6 {
            hero.crouch = hero.crouch.max(ramp(0.6, 0.85, rolled) * 0.8);
        }
        let pair = (arms.weapon() == Weapon::Daggers) as i32 as f32;
        hero.pair += (pair - hero.pair).clamp(-dt * 3.2, dt * 3.2);
        take_stance(&mut hero, fighter, arms.weapon(), ease(9.0));
        // In hand during a fight and a little after, on the back to cross the world, roll or drink.
        let knight = arms.weapon() == Weapon::Sword;
        hero.slung = knight;
        let busy = body.climbing.is_some() || body.gliding || body.mantle > 0.0 || flasks.drinking.is_some() || body.roll > 0.0;
        let fights = fighter.shield.up || fighter.swing.is_some() || fighter.flight.is_some() || body.quiet < SHEATHES;
        let drawn = if knight && fights && !busy { 1.0 } else { 0.0 };
        hero.drawn += (drawn - hero.drawn).clamp(-dt * 4.0, dt * 6.0);
        for stop in stops.iter().filter(|stop| stop.by == who) {
            hero.jolt = if stop.how == Stopped::Parry { 1.0 } else { -0.7 };
        }
        hero.jolt *= (-10.0 * dt).exp();
        hero.drink += (flasks.drinking.is_some() as i32 as f32 - hero.drink) * ease(14.0);
        // Holding a charge back takes the whole body.
        let strain = if fighter.winding_up() { fighter.charge } else { 0.0 };
        let tremble = (time.elapsed_secs() * 44.0).sin() * 0.03 * strain;
        // The last blow throws the hero back. `shatter.rs` does the rest.
        let beaten = if vitals.is_down() { ramp(0.0, 0.3, vitals.down) } else { 0.0 };
        hero.crouch = hero.crouch.max(beaten * 0.3);
        let mut pose = pose(&Motion {
            time: time.elapsed_secs(),
            stride: hero.stride,
            moving: ramp(0.0, 3.0, hero.pace),
            running: ramp(4.4, 7.2, hero.pace),
            bank: hero.bank,
            air: hero.air,
            rising: hero.rising,
            crouch: hero.crouch,
            tuck,
            way,
            stance: Stance { left: hero.stance.left + Vec3::new(0.0, 0.3, -3.5) * hero.jolt, low: hero.stance.low + strain * 0.35, around: hero.stance.around + tremble, up: hero.stance.up + tremble * 0.6, ..hero.stance },
            armed: hero.armed,
            pair: hero.pair,
            knight: knight as i32 as f32,
            drawn: hero.drawn,
            flinch: ramp(0.0, FLINCH * 0.7, fighter.flinch).max(beaten),
            drink: hero.drink,
            strides: hero.strides,
        });
        if hero.climbs > 0.001 {
            glider::cling(&mut pose, hero.climbs, hero.hands);
        }
        if hero.glides > 0.001 {
            glider::hang(&mut pose, hero.glides, ramp(6.0, 20.0, speed), time.elapsed_secs());
        }

        hero.tuck = tuck;
        hero.shoulders = pose.cloak;
        hero.shoulders.translation *= UNIT;
        root.translation = hero.feet;
        // Leaping back from the ice is a hop: the rules only move along the ground.
        if let Some(flight) = fighter.flight.filter(|flight| flight.kind == Flies::Back) {
            root.translation.y += (flight.age / HOP_LASTS * PI).sin().max(0.0) * HOPS;
        }
        root.rotation = Quat::from_rotation_y(body.yaw);
        // Longer when fast in the air, flatter on impact.
        let stretch = hero.air * (body.velocity.y / 8.0).abs().min(1.0) * 0.1 - hero.crouch * 0.14;
        let stretch = stretch * (1.0 - hero.glides) * (1.0 - hero.climbs);
        root.scale = Vec3::new(1.0 - stretch * 0.5, 1.0 + stretch, 1.0 - stretch * 0.5);
        if hero.pitch.abs() > 0.001 || hero.roll_in_air.abs() > 0.001 {
            let (moved, turn) = glider::swing(body.yaw, hero.pitch * hero.glides, hero.roll_in_air * hero.glides);
            root.translation += moved;
            root.rotation = turn;
        }
        if rolled > 0.0 {
            let turn = Quat::from_rotation_x(-TAU * turned_over(rolled));
            let middle = Vec3::Y * 10.0;
            let along = root.rotation * (middle - turn * middle).with_y(0.0);
            root.translation += (along - Vec3::Y * lowest(&pose, turn)) * UNIT;
            root.rotation *= turn;
        }
        let along = |held: &Transform, far: f32| root.transform_point((held.translation + held.rotation * Vec3::Y * far) * UNIT);
        let cuts = fighter.striking() && fighter.swing.is_some_and(Attack::is_swing);
        let [right, left] = &pose.blades;
        edge.second = None;
        if arms.weapon() == Weapon::Daggers {
            (edge.at, edge.inner) = (along(right, DAGGER), along(right, 2.5));
            edge.second = Some((along(left, DAGGER), along(left, 2.5), cuts && fighter.swing != Some(Attack::Slash)));
            edge.cuts = cuts && fighter.swing != Some(Attack::BackSlash);
        } else if knight {
            (edge.at, edge.inner, edge.cuts) = (along(&pose.staff, SWORD), along(&pose.staff, 7.0), cuts && fighter.swing != Some(Attack::Bash));
        } else {
            (edge.at, edge.inner, edge.cuts) = (along(&pose.staff, 20.0), along(&pose.staff, 14.0), cuts);
        }

        for child in children.iter() {
            let Ok((limb, mut drawn)) = limbs.get_mut(child) else { continue };
            *drawn = match limb {
                Limb::Torso => pose.torso,
                Limb::LeftThigh => pose.thighs[0],
                Limb::RightThigh => pose.thighs[1],
                Limb::LeftShin => pose.shins[0],
                Limb::RightShin => pose.shins[1],
                Limb::LeftArm => pose.arms[0],
                Limb::RightArm => pose.arms[1],
                Limb::Scarf => pose.cloak,
                Limb::Head => pose.head,
                Limb::Staff => pose.staff,
                Limb::RightBlade => pose.blades[0],
                Limb::LeftBlade => pose.blades[1],
                Limb::Gourd => pose.gourd,
                Limb::Shield => pose.shield,
            };
            drawn.translation *= UNIT;
        }
    }
}
