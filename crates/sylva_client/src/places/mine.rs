//! The abandoned mine on screen: the lamps, dark or lit, which give their light to what is around,
//! and the lizards that sleep under heaps of broken stone.

use crate::{
    effects::Chips,
    look::Ink,
    meshing::mesh_of,
};
use bevy::{platform::collections::HashMap, prelude::*};
use sylva_sim::{
    Body, Place, Player,
    foe::Foe,
    places::{Dormant, Shape, mine::Lamps},
};
use sylva_worldgen::{Assembly, Mat, Part, RegionId, VoxelModel, noise::hash};

/// Voxels of a lamp and of a heap.
const LAMP: f32 = 0.09;
const STONE: f32 = 0.11;
/// A heap stirs when a hero comes this close.
const STIRS: f32 = 8.0;

/// Where the lamps that are lit hang: the closest of them give the light (`stream.rs`).
#[derive(Resource, Default)]
pub struct Burning(pub Vec<Vec3>);

#[derive(Component)]
pub struct Lamp {
    region: RegionId,
    which: usize,
    lit: bool,
}

#[derive(Component)]
pub struct Mound;

#[derive(Resource)]
pub struct Shapes {
    dark: Handle<Mesh>,
    lit: Handle<Mesh>,
    mound: Handle<Mesh>,
}

/// A lantern of iron on a cord: its glass is dead, or it burns.
fn lantern(lit: bool) -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(5, 9, 5), |p| {
        let (x, z) = ((p.x - 2).abs(), (p.z - 2).abs());
        match p.y {
            7 | 8 => (x == 0 && z == 0).then_some(Mat::Ink),
            0 => (x + z <= 2).then_some(Mat::Ink),
            6 => (x + z <= 1).then_some(Mat::Ink),
            5 => Some(Mat::Bark),
            _ if x == 2 && z == 2 => Some(Mat::Ink),
            _ if x.max(z) <= 1 => Some(match (lit, x + z) {
                (true, 0) => Mat::Flame,
                (true, _) => Mat::Glow,
                (false, _) => Mat::RockDark,
            }),
            _ => None,
        }
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(2.5, 3.0, 2.5), Vec3::ZERO, Quat::IDENTITY, LAMP));
    out
}

/// Broken stone over something long: low, lopsided, with the end of a tail out of it.
fn mound() -> Assembly {
    let model = VoxelModel::from_fn(IVec3::new(17, 6, 17), |p| {
        let q = p.as_vec3() - Vec3::new(8.0, 0.0, 8.0);
        let tail = p.y == 0 && q.x.abs() <= 0.5 && q.z < -5.0;
        let r = (q.x / 6.0).powi(2) + (q.z / 7.5).powi(2) + (q.y / 5.0).powi(2);
        let torn = hash(p.x / 2, p.y / 2, p.z / 2);
        if tail {
            return Some(Mat::Ochre);
        }
        (r < 0.55 + 0.55 * torn).then_some(match hash(p.x / 2, p.y / 2 + 7, p.z / 2) {
            v if v > 0.8 => Mat::Rock,
            v if v > 0.25 => Mat::RockDark,
            _ => Mat::Bark,
        })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, Vec3::new(8.5, 0.0, 8.5), Vec3::ZERO, Quat::IDENTITY, STONE));
    out
}

pub(super) fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let [dark, lit, mound] = [lantern(false), lantern(true), mound()].map(|shape| meshes.add(mesh_of(&shape)));
    commands.insert_resource(Shapes { dark, lit, mound });
}

/// Hangs the lamps of each mine that is there, and shows which of them burn.
pub(super) fn hang(
    mut commands: Commands,
    place: Res<Place>,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
    mines: Query<&Lamps>,
    mut hung: Query<(Entity, &mut Lamp, &mut Mesh3d)>,
    mut burning: ResMut<Burning>,
) {
    let states: HashMap<RegionId, u32> = mines.iter().map(|lamps| (lamps.region, lamps.lit)).collect();
    let mut there: Vec<RegionId> = Vec::new();
    for (entity, mut lamp, mut mesh) in &mut hung {
        let Some(state) = states.get(&lamp.region) else {
            commands.entity(entity).despawn();
            continue;
        };
        there.push(lamp.region);
        let lit = state & (1 << lamp.which) != 0;
        if lit != lamp.lit {
            lamp.lit = lit;
            mesh.0 = if lit { shapes.lit.clone() } else { shapes.dark.clone() };
        }
    }
    let mut now = Vec::new();
    for lamps in &mines {
        let Some(great) = place.0.site(lamps.region).and_then(|site| site.great.as_ref()) else { continue };
        now.extend(great.lamps.iter().enumerate().filter(|(i, _)| lamps.is_lit(*i)).map(|(_, at)| *at));
        if there.contains(&lamps.region) {
            continue;
        }
        for (which, at) in great.lamps.iter().enumerate() {
            let lit = lamps.is_lit(which);
            let mesh = if lit { shapes.lit.clone() } else { shapes.dark.clone() };
            commands.spawn((Lamp { region: lamps.region, which, lit }, Mesh3d(mesh), MeshMaterial3d(ink.0.clone()), Transform::from_translation(*at), Visibility::default()));
        }
    }
    if burning.0 != now {
        burning.0 = now;
    }
}

/// A sleeping lizard is only its heap: the rest of it is hidden until it wakes.
pub(super) fn cover(
    mut commands: Commands,
    shapes: Res<Shapes>,
    ink: Res<Ink>,
    sleepers: Query<(Entity, &Dormant, &Children), With<Foe>>,
    mut parts: Query<(&mut Visibility, Has<Mound>)>,
) {
    for (entity, dormant, children) in &sleepers {
        if dormant.0 != Shape::Rubble {
            continue;
        }
        let mut covered = false;
        for child in children.iter() {
            if let Ok((mut shown, mound)) = parts.get_mut(child) {
                covered |= mound;
                *shown = if mound { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        if !covered {
            commands.entity(entity).with_child((Mound, Mesh3d(shapes.mound.clone()), MeshMaterial3d(ink.0.clone()), Transform::default(), Visibility::default()));
        }
    }
}

/// With a hero close and no lamp to hold it, what lies under shifts the stones now and then.
pub(super) fn stir(
    time: Res<Time>,
    place: Res<Place>,
    mines: Query<&Lamps>,
    heroes: Query<&Body, With<Player>>,
    sleepers: Query<(&Body, &Children), With<Dormant>>,
    mut mounds: Query<&mut Transform, With<Mound>>,
) {
    for (body, children) in &sleepers {
        for child in children.iter() {
            let Ok(mut drawn) = mounds.get_mut(child) else { continue };
            let lit = mines.iter().any(|lamps| place.0.site(lamps.region).and_then(|site| site.great.as_ref()).is_some_and(|great| lamps.lights(great, body.at)));
            let near = !lit && heroes.iter().any(|hero| hero.at.distance(body.at) < STIRS);
            let t = time.elapsed_secs() + child.index_u32() as f32 * 1.7;
            // Two short shudders, then still.
            let shudder = if near && (t * 0.45).fract() < 0.3 { (t * 38.0).sin() } else { 0.0 };
            drawn.translation = Vec3::new(shudder * 0.035, shudder.abs() * 0.05, 0.0);
        }
    }
}

/// Stones fly as one comes out, and its heap is gone.
pub(super) fn burst(
    mut commands: Commands,
    mut woken: RemovedComponents<Dormant>,
    ink: Res<Ink>,
    chips: Res<Chips>,
    foes: Query<(&Body, &Children)>,
    mounds: Query<(), With<Mound>>,
    mut parts: Query<&mut Visibility, Without<Mound>>,
) {
    for entity in woken.read() {
        let Ok((body, children)) = foes.get(entity) else { continue };
        if !children.iter().any(|child| mounds.contains(child)) {
            continue;
        }
        for child in children.iter() {
            if mounds.contains(child) {
                commands.entity(child).despawn();
            } else if let Ok(mut shown) = parts.get_mut(child) {
                *shown = Visibility::Inherited;
            }
        }
        super::nest::burst(&mut commands, &chips, &ink, body.at, 0.8, 30);
    }
}

/// Sets which lamps burn for the view of `--capture` that is being drawn.
pub(super) fn pose(posed: Option<Res<super::Posed>>, mut mines: Query<&mut Lamps>) {
    let Some(posed) = posed else { return };
    let lit = match posed.0 {
        "mine-road" | "mine-gate" | "mine-night" => 1,
        "mine-first" => 0b11,
        "mine-second" => 0b11000,
        "mine-third" => 0b100_0000,
        "mine-hall" => 0b1_0000_0000,
        // Two of the four of the great hall, so that its dark shows beside its light.
        "mine-lit" => 0b1001_0000_0000,
        "mine-hidden" | "mine-shaft" | "mine-high" => 0xfff,
        _ => return,
    };
    for mut lamps in &mut mines {
        if lamps.lit != lit {
            lamps.lit = lit;
        }
    }
}
