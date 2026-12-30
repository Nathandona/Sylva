//! What one sees of the puzzle of a temple: the water of its halls, the lily pads on it, the stone
//! wheels and the fireflies, and what one hears when they move.

use crate::{
    places::Posed,
    look::Ink,
    meshing::mesh_of,
    stream::{Triangles, sent},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Place,
    places::temple::{Flow, Sluice},
    region::Regions,
};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, temple::{HIGH, LOW, UPPER}};

/// The voxels of the pads and the wheels, and of the water.
const FINE: f32 = 0.125;
const WATER: f32 = 0.5;
/// Fireflies over what they show.
const FLIES: usize = 14;

/// Sets the water and the pads for the view of `--capture` that is being drawn.
pub(super) fn pose(mut commands: Commands, posed: Option<Res<Posed>>, mut temples: Query<(Entity, &mut Sluice)>) {
    let Some(posed) = posed.filter(|posed| posed.0.starts_with("temple")) else { return };
    for (entity, mut sluice) in &mut temples {
        let (high, pads) = match posed.0 {
            "temple-first-high" => ([true, false], [1, 0]),
            "temple-second-high" | "temple-trap" => ([true, true], [1, 0]),
            "temple-gate-clear" => ([true, false], [1, 1]),
            "temple-balcony" => ([true, true], [1, 2]),
            _ => ([true, false], [1, 0]),
        };
        let high = if matches!(posed.0, "temple-first-low") { [false, false] } else { high };
        if (sluice.high, sluice.pads) != (high, pads) {
            (sluice.high, sluice.pads) = (high, pads);
            // Come upon as it is, without waiting for the water.
            commands.entity(entity).remove::<Flow>();
        }
    }
    commands.remove_resource::<Posed>();
}

/// What stands for one temple: a part of it, and which.
#[derive(Component, Clone, Copy)]
pub(super) enum Shown {
    Water(Entity, usize),
    Pad(Entity, usize),
    /// The rime on a pad that frost holds.
    Rime(Entity, usize),
    Wheel(Entity, usize),
    Fly(Entity, usize),
    Prize(Entity),
}

impl Shown {
    fn of(self) -> Entity {
        match self {
            Shown::Water(of, _) | Shown::Pad(of, _) | Shown::Rime(of, _) | Shown::Wheel(of, _) | Shown::Fly(of, _) | Shown::Prize(of) => of,
        }
    }
}

fn shape(size: IVec3, voxel: f32, pivot: Vec3, fill: impl Fn(IVec3) -> Option<Mat>) -> Mesh {
    let model = VoxelModel::from_fn(size, fill);
    let mut out = Assembly::default();
    out.push(Part::new(model, pivot, Vec3::ZERO, Quat::IDENTITY, voxel));
    mesh_of(&out)
}

/// The sheet of the water of a hall, whose top is at the origin.
fn water(wide: Vec2) -> Mesh {
    let cells = (wide / WATER).round().as_ivec2();
    shape(IVec3::new(cells.x, 1, cells.y), WATER, Vec3::new(cells.x as f32 / 2.0, 1.0, cells.y as f32 / 2.0), |_| Some(Mat::Water))
}

/// A lily pad that fills its square, round at the corners and split on one side. Its top, which
/// one stands on, is a quarter of a metre over the water.
fn pad() -> Mesh {
    let side = 30;
    let voxel = 3.75 / side as f32;
    shape(IVec3::new(side, 2, side), voxel, Vec3::new(side as f32 / 2.0, 0.0, side as f32 / 2.0), move |p| {
        let at = (Vec2::new(p.x as f32, p.z as f32) + 0.5) / side as f32 * 2.0 - 1.0;
        let round = at.x.abs().powf(3.2) + at.y.abs().powf(3.2);
        let split = at.y > 0.45 && at.x.abs() < (at.y - 0.45) * 0.22;
        let vein = (at.to_angle() / TAU * 9.0).rem_euclid(1.0) < 0.08 / (at.length() + 0.2);
        let rim = round > 0.72;
        // The rim stands a little proud.
        (round < 1.0 && !split && (p.y == 0 || rim)).then_some(match () {
            _ if rim => Mat::LeafDark,
            _ if vein => Mat::LeafLight,
            _ => Mat::LeafMid,
        })
    })
}

/// Frost round the rim of a pad.
fn rime() -> Mesh {
    let side = 30;
    let voxel = 3.75 / side as f32;
    shape(IVec3::new(side, 1, side), voxel, Vec3::new(side as f32 / 2.0, -1.5, side as f32 / 2.0), move |p| {
        let at = (Vec2::new(p.x as f32, p.z as f32) + 0.5) / side as f32 * 2.0 - 1.0;
        let round = at.x.abs().powf(3.2) + at.y.abs().powf(3.2);
        let split = at.y > 0.45 && at.x.abs() < (at.y - 0.45) * 0.22;
        let spoke = (at.to_angle() / TAU * 8.0).rem_euclid(1.0) < 0.12 && round > 0.2;
        (round < 1.0 && !split && (round > 0.6 || spoke)).then_some(Mat::Ice)
    })
}

/// A stone wheel that lies flat on its post, with four pegs to take it by.
fn wheel() -> Mesh {
    let side = 17;
    shape(IVec3::new(side, 4, side), FINE, Vec3::new(8.5, 0.0, 8.5), |p| {
        let at = Vec2::new(p.x as f32 - 8.0, p.z as f32 - 8.0);
        let r = at.length();
        let spoke = at.x.abs() < 1.0 || at.y.abs() < 1.0;
        let ring = (4.5..7.0).contains(&r);
        let peg = r > 6.0 && r < 8.4 && (at.x.abs() < 0.6 || at.y.abs() < 0.6);
        match p.y {
            0 | 1 if ring || spoke && r < 5.0 => Some(if ring && (at.to_angle() / TAU * 12.0).rem_euclid(1.0) < 0.2 { Mat::RockDark } else { Mat::Rock }),
            2 | 3 if peg => Some(Mat::Bark),
            2 if r < 2.0 => Some(Mat::Ochre),
            _ => None,
        }
    })
}

/// What waits on the balcony: a gold lotus open on a stone, seen from the way in of its hall.
fn prize() -> Mesh {
    let side = 11;
    shape(IVec3::new(side, 13, side), FINE * 1.5, Vec3::new(5.5, 0.0, 5.5), |p| {
        let at = Vec2::new(p.x as f32 - 5.0, p.z as f32 - 5.0);
        let r = at.length();
        let petal = (at.to_angle() / TAU * 8.0).rem_euclid(1.0) < 0.6;
        match p.y {
            0 => (r < 4.5).then_some(Mat::RockDark),
            1..=4 => (r < 2.0).then_some(Mat::Rock),
            5 => (r < 4.5).then_some(Mat::Rock),
            6 => (r < 3.5).then_some(Mat::Ochre),
            7..=9 => (petal && (p.y as f32 - 4.0..p.y as f32 - 2.5).contains(&r) || r < 1.5).then_some(if r < 1.5 { Mat::Glow } else { Mat::Ochre }),
            10..=12 => (r < 0.5 || p.y == 11 && r < 1.5).then_some(Mat::Glow),
            _ => None,
        }
    })
}

/// Gives each temple what it shows, and takes it away with it.
pub(super) fn show(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, new: Query<(Entity, &Sluice), Added<Flow>>, temples: Query<(), With<Flow>>, shown: Query<(Entity, &Shown)>) {
    for (entity, part) in &shown {
        if !temples.contains(part.of()) {
            commands.entity(entity).despawn();
        }
    }
    for (entity, sluice) in &new {
        let Some(great) = place.0.site(sluice.region).and_then(|site| site.great.as_deref()) else { continue };
        if shown.iter().any(|(_, part)| part.of() == entity) {
            continue;
        }
        let mut put = |part: Shown, mesh: Mesh, at: Transform| {
            let (mesh, count): (_, Triangles) = sent(&mut meshes, mesh);
            commands.spawn((part, Mesh3d(mesh), count, MeshMaterial3d(ink.0.clone()), at, NotShadowCaster));
        };
        for (i, hall) in great.halls.iter().enumerate() {
            let (a, b) = (great.world(hall.min), great.world(hall.max));
            let middle = (a + b) / 2.0;
            put(Shown::Water(entity, i), water((a - b).abs()), Transform::from_xyz(middle.x, great.at.y + LOW, middle.y));
            put(Shown::Pad(entity, i), pad(), Transform::from_xyz(middle.x, great.at.y + LOW, middle.y));
            put(Shown::Rime(entity, i), rime(), Transform::from_scale(Vec3::ZERO));
            for post in &hall.wheels {
                let at = great.world(*post);
                put(Shown::Wheel(entity, i), wheel(), Transform::from_xyz(at.x, great.at.y + UPPER + 0.75, at.y));
            }
        }
        put(Shown::Prize(entity), prize(), Transform::from_xyz(great.keep.x, great.at.y + UPPER, great.keep.z));
        for fly in 0..FLIES {
            let spark = shape(IVec3::ONE, 0.09, Vec3::splat(0.5), |_| Some(Mat::Glow));
            put(Shown::Fly(entity, fly), spark, Transform::from_scale(Vec3::ZERO));
        }
    }
}

/// Everything where it is now.
pub(super) fn follow(time: Res<Time>, place: Res<Place>, regions: Res<Regions>, temples: Query<(&Sluice, &Flow)>, mut shown: Query<(&Shown, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (part, mut at) in &mut shown {
        let Ok((sluice, flow)) = temples.get(part.of()) else { continue };
        let Some(great) = place.0.site(sluice.region).and_then(|site| site.great.as_deref()) else { continue };
        match *part {
            Shown::Water(_, i) => at.translation.y = great.at.y + flow.level[i],
            Shown::Pad(_, i) => {
                // It rocks a little, never enough to be seen under the feet.
                let bob = (t * 1.7 + i as f32 * 2.0).sin() * 0.015;
                at.translation = Vec3::new(flow.pads[i].x, great.at.y + flow.level[i] + bob, flow.pads[i].y);
            }
            Shown::Rime(_, i) => {
                at.translation = Vec3::new(flow.pads[i].x, great.at.y + flow.level[i], flow.pads[i].y);
                at.scale = if sluice.held[i] { Vec3::ONE } else { Vec3::ZERO };
            }
            Shown::Wheel(_, i) => {
                let rise = if sluice.high[i] { HIGH } else { LOW } - flow.level[i];
                if rise.abs() > 0.001 {
                    at.rotate_y(rise.signum() * time.delta_secs() * 1.6);
                }
            }
            // Gone once somebody has stood by it, for this world.
            Shown::Prize(_) => at.scale = Vec3::splat(if regions.conquered.contains(&(sluice.region.x, sluice.region.y)) { 0.0 } else { 1.0 }),
            Shown::Fly(_, fly) => {
                let Some((hall, wheel)) = sluice.hint else {
                    at.scale = Vec3::ZERO;
                    continue;
                };
                let hall = hall as usize;
                let target = if wheel {
                    let posts = &great.halls[hall].wheels;
                    let near = posts.iter().map(|post| great.world(*post)).min_by(|a, b| a.distance(flow.pads[hall]).total_cmp(&b.distance(flow.pads[hall])));
                    near.map(|p| Vec3::new(p.x, great.at.y + UPPER + 1.6, p.y))
                } else {
                    Some(Vec3::new(flow.pads[hall].x, great.at.y + flow.level[hall] + 1.4, flow.pads[hall].y))
                };
                let Some(target) = target else { continue };
                let k = fly as f32;
                let turn = t * (0.6 + (k * 0.37).fract()) + k * 2.4;
                let wide = 0.35 + (k * 0.61).fract() * 0.75;
                at.translation = target + Vec3::new(turn.cos() * wide, (turn * 1.7 + k).sin() * 0.4, turn.sin() * wide);
                at.scale = Vec3::splat(0.7 + 0.3 * (t * 5.0 + k * 1.9).sin());
            }
        }
    }
}
