//! Death and return. A body comes apart into the voxels it is made of. The local hero's fly
//! into the camera until they fill the view, then go back and build the hero again. Everyone
//! else's crumble into a heap.

use crate::{
    camera::{self, Orbit},
    effects::Chips,
    gardenerfolk::Unbroken,
    hud::view_size,
    look::{HudInk, HudMaterial, Ink},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::{f32::consts::TAU, sync::Arc};
use sylva_sim::{
    Body, Place, Player,
    fight::{ARRIVAL, Vitals},
};
use sylva_worldgen::{Assembly, Mat, noise::hash};

pub struct ShatterPlugin;

impl Plugin for ShatterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, crumble)
            .add_systems(PostUpdate, (part, fly).chain().after(camera::follow).before(TransformSystems::Propagate));
    }
}

/// Voxels per side of one piece: whole bodies hold too many to move each one.
const COARSE: i32 = 2;
/// The body stands this long after the last blow.
const HERO_HOLDS: f32 = 0.35;
const FOE_HOLDS: f32 = 0.16;
/// Distance from the camera of the wall the hero's pieces make.
const WALL: f32 = 0.42;

#[derive(Clone, Copy)]
struct Crumb {
    at: Vec3,
    turn: Quat,
    size: f32,
    mat: Mat,
}

/// The pieces a limb breaks into, in the limb's own space.
#[derive(Component, Clone)]
pub struct Crumbs(Arc<Vec<Crumb>>);

impl Crumbs {
    pub fn of(shape: &Assembly) -> Self {
        let mut out = Vec::new();
        for part in &shape.parts {
            let (scale, turn, _) = part.transform.to_scale_rotation_translation();
            let model = &part.model;
            let blocks = (model.size + COARSE - 1) / COARSE;
            for i in 0..blocks.x * blocks.y * blocks.z {
                let block = IVec3::new(i % blocks.x, i / blocks.x % blocks.y, i / (blocks.x * blocks.y)) * COARSE;
                let (mut middle, mut count, mut hidden, mut mat) = (Vec3::ZERO, 0, true, 0);
                for k in 0..COARSE.pow(3) {
                    let p = block + IVec3::new(k % COARSE, k / COARSE % COARSE, k / (COARSE * COARSE));
                    if model.get(p) == 0 {
                        continue;
                    }
                    middle += p.as_vec3() + 0.5;
                    count += 1;
                    if [IVec3::X, IVec3::Y, IVec3::Z].iter().any(|n| model.get(p + *n) == 0 || model.get(p - *n) == 0) {
                        hidden = false;
                        mat = model.get(p);
                    }
                }
                // Loose specks would only add to the count.
                if count < 2 || hidden {
                    continue;
                }
                let at = part.transform.transform_point3(middle / count as f32);
                out.push(Crumb { at, turn, size: scale.x * COARSE as f32, mat: Mat::ALL[mat as usize - 1] });
            }
        }
        Self(Arc::new(out))
    }

    /// Where its pieces are and how large, to draw an image of the body.
    pub fn pieces(&self) -> impl Iterator<Item = (Vec3, f32)> {
        self.0.iter().map(|crumb| (crumb.at, crumb.size))
    }

    /// Shares the pieces of a shape between points, each taking those closest to it.
    pub fn shared(shape: &Assembly, points: &[Vec3]) -> Vec<Self> {
        let mut out = vec![Vec::new(); points.len()];
        for crumb in Self::of(shape).0.iter() {
            let away = |p: &Vec3| p.distance_squared(crumb.at);
            let closest = (0..points.len()).min_by(|a, b| away(&points[*a]).total_cmp(&away(&points[*b])));
            if let Some(i) = closest {
                out[i].push(Crumb { at: crumb.at - points[i], ..*crumb });
            }
        }
        out.into_iter().map(|crumbs| Self(Arc::new(crumbs))).collect()
    }
}

/// On a body whose pieces are out.
#[derive(Component)]
struct Broken {
    gathering: bool,
}

/// A piece that belongs to a place on a body, and goes there or comes from there.
#[derive(Component, Clone)]
struct Piece {
    owner: Entity,
    limb: Entity,
    crumb: Crumb,
    away: Away,
    /// 0 to 1, when it leaves and when it comes back compared to the others.
    leaves: f32,
    returns: f32,
    spin: Vec3,
}

#[derive(Clone)]
enum Away {
    /// Place in the wall in front of the camera, from its middle, and its size, one metre away.
    Wall(Vec2, f32),
    Ground(Vec3),
}

/// A piece left to its weight.
#[derive(Component)]
struct Rubble {
    waits: f32,
    speed: Vec3,
    spin: Vec3,
    age: f32,
    life: f32,
    size: f32,
    /// Embers rise instead of falling.
    ember: bool,
}

type Bodies<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Body, &'static Vitals, Option<&'static Player>, &'static Children, Option<&'static mut Broken>, &'static mut Visibility),
    Without<Unbroken>,
>;

fn part(
    me: Res<crate::Me>,
    mut commands: Commands,
    mut bodies: Bodies,
    limbs: Query<(&Crumbs, &GlobalTransform)>,
    pieces: Query<(Entity, &Piece)>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    place: Res<Place>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    mut count: Local<i32>,
) {
    let (eye, projection) = *camera;
    for (owner, body, vitals, player, children, broken, mut shown) in &mut bodies {
        let mine = player == Some(&me.0);
        // Whoever a friend may still help up lies there whole for as long.
        let holds = if mine { HERO_HOLDS + vitals.waits() } else { FOE_HOLDS };
        let falls = vitals.is_down() && vitals.down > holds && broken.is_none();
        let gathers = !vitals.is_down() && vitals.arriving > 0.0 && broken.as_ref().is_none_or(|b| !b.gathering);

        if !vitals.is_down() && broken.is_some() {
            // The real body takes over just before the pieces fade.
            if vitals.arriving < 0.2 {
                *shown = Visibility::Inherited;
            }
            if vitals.arriving == 0.0 {
                pieces.iter().filter(|(_, piece)| piece.owner == owner).for_each(|(entity, _)| commands.entity(entity).despawn());
                commands.entity(owner).remove::<Broken>();
            }
        }
        if !falls && !gathers {
            continue;
        }
        if gathers && mine {
            // Everyone wakes up looking at the road ahead.
            *orbit = Orbit { yaw: body.yaw + 0.12, distance: orbit.distance, ..default() };
        }
        *shown = Visibility::Hidden;
        let was_broken = broken.is_some();
        if let Some(mut broken) = broken {
            broken.gathering = gathers;
        } else {
            commands.entity(owner).insert(Broken { gathering: gathers });
        }
        // The hero's pieces are still there, waiting in front of the camera.
        if gathers && mine && was_broken {
            continue;
        }

        *count = (*count + 1) % 1000;
        let salt = *count * 7;
        let mut all: Vec<(Entity, Crumb, Transform)> = Vec::new();
        for child in children.iter() {
            let Ok((crumbs, limb)) = limbs.get(child) else { continue };
            let limb = limb.compute_transform();
            // The weapon left at the heart-tree.
            if limb.scale.x < 0.1 {
                continue;
            }
            all.extend(crumbs.0.iter().map(|crumb| (child, *crumb, home(&limb, crumb))));
        }
        let chip = |crumb: &Crumb, at: Transform| (chips.of(crumb.mat), MeshMaterial3d(ink.0.clone()), at, NotShadowCaster);
        let dice = |i: usize, which: i32| hash(i as i32, salt, which);
        let spin = |i: usize| (Vec3::new(dice(i, 1), dice(i, 2), dice(i, 3)) - 0.5) * 2.0;

        if falls && !mine {
            for (i, (_, crumb, at)) in all.iter().enumerate() {
                let out = (at.translation - body.at - Vec3::Y * 0.8).normalize_or_zero();
                let ember = crumb.mat == Mat::Ember;
                let speed = Vec3::new(body.shove.x, 0.0, body.shove.y) * (0.1 + dice(i, 4) * 0.35) + out * (0.4 + dice(i, 5) * 1.3) + Vec3::Y * dice(i, 6) * 1.6;
                commands.spawn((
                    Rubble {
                        // It gives way from the top, and the legs last.
                        waits: (1.0 - (at.translation.y - body.at.y) / 1.9).clamp(0.0, 1.0) * 0.32 + dice(i, 7) * 0.1,
                        speed: if ember { Vec3::Y * (0.5 + dice(i, 8)) + spin(i) * 0.4 } else { speed },
                        spin: spin(i) * 9.0,
                        age: 0.0,
                        life: if ember { 1.4 + dice(i, 9) * 1.6 } else { 3.2 + dice(i, 9) * 2.6 },
                        size: at.scale.x,
                        ember,
                    },
                    chip(crumb, *at),
                ));
            }
            continue;
        }

        // Laid out on the view the way they are on the body, so the hero seems to swallow the screen.
        let half = view_size(projection) * 1.04;
        let columns = ((all.len() as f32 * half.x / half.y).sqrt().ceil() as usize).max(1);
        let rows = (all.len() / columns).max(1);
        let size = (half.x * 2.0 / columns as f32).max(half.y * 2.0 / rows as f32);
        if mine {
            let seen = eye.compute_affine().inverse();
            let across = |at: &Transform| seen.transform_point3(at.translation).x;
            all.sort_by(|a, b| b.2.translation.y.total_cmp(&a.2.translation.y));
            all.chunks_mut(columns).for_each(|row| row.sort_by(|a, b| across(&a.2).total_cmp(&across(&b.2))));
        }
        for (i, (limb, crumb, at)) in all.iter().enumerate() {
            let height = ((at.translation.y - body.at.y) / 2.2).clamp(0.0, 1.0);
            let away = if mine {
                // The few left over double some places.
                let slot = if i < columns * rows { i } else { (dice(i, 10) * (columns * rows - 1) as f32) as usize };
                let middle = Vec2::new((slot % columns) as f32 + 0.5 - columns as f32 / 2.0, rows as f32 / 2.0 - (slot / columns) as f32 - 0.5);
                Away::Wall(middle * size, size)
            } else {
                let around = Vec2::from_angle(dice(i, 11) * TAU) * (0.3 + dice(i, 12) * 1.5);
                let (x, z) = (body.at.x + around.x, body.at.z + around.y);
                Away::Ground(Vec3::new(x, place.0.floor(x, z, body.at.y) - 0.1, z))
            };
            commands.spawn((
                Piece {
                    owner,
                    limb: *limb,
                    crumb: *crumb,
                    away,
                    leaves: dice(i, 13),
                    returns: height * 0.8 + dice(i, 14) * 0.2,
                    spin: spin(i),
                },
                chip(crumb, *at),
            ));
        }
    }
}

fn home(limb: &Transform, crumb: &Crumb) -> Transform {
    Transform {
        translation: limb.transform_point(crumb.at),
        rotation: limb.rotation * crumb.turn,
        scale: Vec3::splat(crumb.size * limb.scale.y),
    }
}

/// Moves each piece between its place on the body (0) and its place away from it (1).
fn fly(
    bodies: Query<(&Body, &Vitals)>,
    limbs: Query<&GlobalTransform, Without<Piece>>,
    camera: Single<&Transform, (With<Camera3d>, Without<Piece>)>,
    ink: Res<Ink>,
    hud: Res<HudInk>,
    chips: Res<Chips>,
    mut commands: Commands,
    mut pieces: Query<(Entity, &Piece, &mut Transform, Has<MeshMaterial3d<HudMaterial>>)>,
) {
    for (entity, piece, mut drawn, on_wall) in &mut pieces {
        let (Ok((body, vitals)), Ok(limb)) = (bodies.get(piece.owner), limbs.get(piece.limb)) else {
            commands.entity(entity).despawn();
            continue;
        };
        let home = home(&limb.compute_transform(), &piece.crumb);
        let (t, along) = if vitals.is_down() {
            let t = ((vitals.down - HERO_HOLDS - vitals.waits() - piece.leaves * 0.5) / 1.05).clamp(0.0, 1.0);
            // Comes loose slowly, then rushes to the lens.
            (t, t * t * t * (4.0 - 3.0 * t))
        } else {
            let since = ARRIVAL - vitals.arriving;
            let t = 1.0 - ((since - piece.returns * 0.65) / 0.7).clamp(0.0, 1.0);
            (t, t * t * (3.0 - 2.0 * t))
        };
        let away = match piece.away {
            Away::Wall(at, size) => Transform {
                translation: camera.transform_point((at * WALL).extend(-WALL)),
                rotation: camera.rotation,
                // Flat, a little larger than its place, so that no gap shows.
                scale: Vec3::new(1.04, 1.04, 0.3) * size * WALL,
            },
            Away::Ground(at) => Transform::from_translation(at).with_scale(home.scale),
        };
        let bump = (t * std::f32::consts::PI).sin();
        let chest = body.at + Vec3::Y * 1.1;
        let out = (home.translation - chest) * 0.9 + Vec3::Y * 0.25 + piece.spin * 0.35;
        drawn.translation = home.translation.lerp(away.translation, along) + out * bump;
        drawn.rotation = home.rotation.slerp(away.rotation, along) * Quat::from_scaled_axis(piece.spin * bump * 2.5);
        // Growing late keeps the pieces small until they are close to the lens.
        drawn.scale = home.scale.lerp(away.scale, along * along);
        if !vitals.is_down() && vitals.arriving < 0.2 {
            drawn.scale *= vitals.arriving / 0.2;
        }

        // Close to the camera the forest's shadows would stain them.
        let near = matches!(piece.away, Away::Wall(..)) && along > 0.7;
        if near != on_wall {
            // Another voxel takes its place. One that changes from one type of material to another
            // is drawn for a frame with the settings of the first and the shader of the second,
            // and the graphics card stops the game.
            let twin = (piece.clone(), chips.of(piece.crumb.mat), *drawn, NotShadowCaster);
            if near {
                commands.spawn((twin, MeshMaterial3d(hud.0.clone())));
            } else {
                commands.spawn((twin, MeshMaterial3d(ink.0.clone())));
            }
            commands.entity(entity).despawn();
        }
    }
}

fn crumble(mut commands: Commands, time: Res<Time>, place: Res<Place>, mut heap: Query<(Entity, &mut Rubble, &mut Transform)>) {
    let dt = time.delta_secs();
    for (entity, mut bit, mut drawn) in &mut heap {
        bit.waits -= dt;
        if bit.waits > 0.0 {
            continue;
        }
        bit.age += dt;
        let left = (bit.life - bit.age) / 0.6;
        if left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        drawn.scale = Vec3::splat(bit.size * left.min(1.0));
        if bit.ember {
            let t = bit.age * 3.0 + bit.spin.x;
            drawn.translation += (bit.speed + Vec3::new(t.sin(), 0.0, t.cos()) * 0.35) * dt;
            drawn.rotate_local(Quat::from_scaled_axis(bit.spin * dt * 0.3));
            drawn.scale *= 0.7;
            continue;
        }
        if bit.speed == Vec3::ZERO {
            continue;
        }
        bit.speed.y -= 15.0 * dt;
        drawn.translation += bit.speed * dt;
        drawn.rotate(Quat::from_scaled_axis(bit.spin * dt));
        let p = drawn.translation;
        let floor = place.0.floor(p.x, p.z, p.y + 0.2) + bit.size * 0.45;
        if p.y < floor {
            drawn.translation.y = floor;
            bit.speed *= Vec3::new(0.45, -0.28, 0.45);
            bit.spin *= 0.45;
            if bit.speed.length() < 0.35 {
                bit.speed = Vec3::ZERO;
            }
        }
    }
}
