//! The broken bridge on screen: the rope bridge of its second gap, rolled up under the far deck
//! until it is let down, then a row of planks on two great ropes, with a rail on each side.

use crate::{look::Ink, meshing::mesh_of};
use bevy::{platform::collections::HashMap, prelude::*};
use sylva_sim::{Place, region::Regions};
use sylva_worldgen::{Assembly, Great, GreatKind, Mat, Part, RegionId, VoxelModel, bridge, noise::hash};

/// Voxels of the planks, and of what is rope.
const PLANK: f32 = 0.125;
/// A plank and the gap after it, in metres.
const STEP: f32 = 0.5;

#[derive(Component)]
pub struct Hung {
    region: RegionId,
    down: bool,
}

/// A box of one material, `size` across, high and long, round its middle, tipped along the way.
fn bar(out: &mut Assembly, mat: Mat, size: Vec3, at: Vec3, tip: f32) {
    let voxels = (size / PLANK).round().as_ivec3().max(IVec3::ONE);
    let model = VoxelModel::from_fn(voxels, |_| Some(mat));
    out.push(Part::new(model, voxels.as_vec3() / 2.0, at, Quat::from_rotation_x(tip), PLANK));
}

/// A bar from one point to another, both at the same `u`.
fn rope(out: &mut Assembly, mat: Mat, thick: f32, from: Vec3, to: Vec3) {
    let way = to - from;
    let size = Vec3::new(thick, thick, way.length() + PLANK);
    bar(out, mat, size, (from + to) / 2.0, -way.y.atan2(way.z));
}

/// The bridge let down, in the frame of its place: `x` across, `z` along, heights over `at`.
fn planks(great: &Great) -> Assembly {
    let (from, to, half) = bridge::rope_span();
    let height = |v: f32| bridge::rope_height(great, v) - great.at.y;
    let slope = |v: f32| (height(v + 0.25) - height(v - 0.25)) / 0.5;
    let mut out = Assembly::default();
    let count = ((to - from) / STEP).round() as i32;
    for i in 0..count {
        let v = from + (i as f32 + 0.5) * STEP;
        let worn = hash(i, 3, great.seed as i32);
        let mat = if worn > 0.7 { Mat::BarkDark } else if worn < 0.12 { Mat::Path } else { Mat::Bark };
        // None quite as wide as its neighbour.
        let wide = half * 2.0 - if worn > 0.45 { 0.0 } else { 0.25 };
        bar(&mut out, mat, Vec3::new(wide, 0.125, 0.375), Vec3::new(0.0, height(v) - 0.07, v), -slope(v).atan());
    }
    let lengths = ((to - from) / 2.0).round() as i32;
    let long = (to - from) / lengths as f32;
    for i in 0..lengths {
        let (a, b) = (from + i as f32 * long, from + (i + 1) as f32 * long);
        for way in [-1.0, 1.0] {
            let at = |v: f32, over: f32| Vec3::new(way * (half - 0.2), height(v) + over, v);
            rope(&mut out, Mat::Path, 0.25, at(a, -0.25), at(b, -0.25));
            let rail = |v: f32, over: f32| Vec3::new(way * (half + 0.2), height(v) + over, v);
            rope(&mut out, Mat::Ochre, 0.125, rail(a, 1.05), rail(b, 1.05));
            // The cords that tie the rail to the planks, two to a length.
            for v in [a, (a + b) / 2.0] {
                bar(&mut out, Mat::Path, Vec3::new(0.125, 1.2, 0.125), rail(v, 0.45), 0.0);
                bar(&mut out, Mat::Path, Vec3::new(0.375, 0.125, 0.125), Vec3::new(way * (half + 0.05), height(v) - 0.12, v), 0.0);
            }
        }
    }
    out
}

/// Rolled up and tied under the lip of the far deck, where it is seen from the pier.
fn bundle(great: &Great) -> Assembly {
    let (_, to, half) = bridge::rope_span();
    let top = bridge::rope_height(great, to) - great.at.y;
    let mut out = Assembly::default();
    for i in 0..5 {
        for k in 0..3 {
            let mat = if (i + k) % 3 == 0 { Mat::BarkDark } else { Mat::Bark };
            let at = Vec3::new(0.0, top - 0.45 - i as f32 * 0.19, to - 0.2 - k as f32 * 0.17 + (i % 2) as f32 * 0.05);
            bar(&mut out, mat, Vec3::new(half * 2.0 - 0.25, 0.125, 0.125), at, 0.0);
        }
    }
    for way in [-1.0, 1.0] {
        bar(&mut out, Mat::Path, Vec3::new(0.125, 1.25, 0.625), Vec3::new(way * 0.9, top - 0.8, to - 0.37), 0.0);
        bar(&mut out, Mat::Ochre, Vec3::new(0.125, 0.125, 1.0), Vec3::new(way * 0.9, top + 0.06, to + 0.35), 0.0);
    }
    out
}

/// For the views of `--capture` that show the rope bridge: it has been let down.
pub(super) fn pose(posed: Option<Res<super::Posed>>, place: Res<Place>, mut regions: ResMut<Regions>) {
    if !posed.is_some_and(|posed| posed.0 == "bridge-rope") {
        return;
    }
    for site in place.0.sites().filter(|site| site.great.as_ref().is_some_and(|great| great.kind == GreatKind::Bridge)) {
        if !regions.roped.contains(&(site.id.x, site.id.y)) {
            regions.roped.insert((site.id.x, site.id.y));
        }
    }
}

/// Hangs what each broken bridge that is there has to show, and changes it when it is let down.
pub(super) fn hang(
    mut commands: Commands,
    place: Res<Place>,
    regions: Res<Regions>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    hung: Query<(Entity, &Hung)>,
) {
    let there: HashMap<RegionId, (&Great, bool)> = place
        .0
        .sites()
        .filter_map(|site| Some((site.id, site.great.as_deref().filter(|great| great.kind == GreatKind::Bridge)?)))
        .map(|(id, great)| (id, (great, regions.roped.contains(&(id.x, id.y)))))
        .collect();
    let mut shown = Vec::new();
    for (entity, hung) in &hung {
        match there.get(&hung.region) {
            Some((_, down)) if *down == hung.down => shown.push(hung.region),
            _ => commands.entity(entity).despawn(),
        }
    }
    for (region, (great, down)) in there {
        if shown.contains(&region) {
            continue;
        }
        let shape = if down { planks(great) } else { bundle(great) };
        let at = Transform::from_translation(great.at).with_rotation(Quat::from_rotation_y(great.yaw));
        commands.spawn((Hung { region, down }, Mesh3d(meshes.add(mesh_of(&shape))), MeshMaterial3d(ink.0.clone()), at, Visibility::default()));
    }
}
