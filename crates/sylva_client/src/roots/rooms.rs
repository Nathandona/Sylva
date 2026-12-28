//! A room of the Roots as it is seen: the floor in columns, the wall of old roots around it, the
//! roots that arch overhead, the gourds that light it and what each shape has of its own. Where
//! one stands and what stops them is `roots.rs` of the world: this only dresses it.

use crate::{
    firsttree::{limb, put},
    look::Ink,
    meshing::{Strokes, standing},
    stream::{Landmark, Lights, sent},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{Place, region::Regions, roots::mouth_of};
use sylva_worldgen::{
    Assembly, Mat,
    noise::{fbm, hash},
    roots::{self, BASE, PIT, Room, Shape, WALL, WATER},
};

/// The size of a voxel of the floor, and of the roots.
const VOXEL: f32 = 0.25;
const ROOT: f32 = 0.35;
/// How thick the wall of earth behind the roots is, and how far apart the roots stand.
const BEHIND: f32 = 1.4;
const BETWEEN_ROOTS: f32 = 1.9;
/// How far out from the edge the earth begins, so that the roots stand clear before it, and how far
/// the floor reaches under them.
const CLEAR: f32 = 0.9;
/// How many small things lie about, for each metre of edge.
const STREWN: f32 = 0.9;
/// How high the roots arch over one's head: above any camera.
const OVER: f32 = 16.0;
/// How many gourds light a room.
const LAMPS: usize = 8;

/// The room that is drawn.
#[derive(Component)]
pub struct Drawn(Shape, u32);

/// Draws the room that is laid, and takes it down once another one is.
pub fn draw(mut commands: Commands, place: Res<Place>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, drawn: Query<(Entity, &Drawn)>) {
    let room = place.0.room();
    let now = room.map(|room| (room.shape, room.salt));
    if drawn.iter().any(|(_, drawn)| now == Some((drawn.0, drawn.1))) {
        return;
    }
    for (entity, _) in &drawn {
        commands.entity(entity).despawn();
    }
    let Some(room) = room else { return };
    let (ground, around, lamps) = dress(room);
    let origin = Vec3::new(roots::ORIGIN.x, BASE, roots::ORIGIN.y);
    let lamps: Vec<Vec3> = lamps.into_iter().map(|at| origin + at).collect();
    let mut spawned = commands.spawn((Drawn(room.shape, room.salt), Transform::from_translation(origin), Visibility::default(), Lights(lamps)));
    spawned.with_children(|children| {
        let (mesh, triangles) = sent(&mut meshes, standing(&ground, Strokes::Short).packed());
        children.spawn((Mesh3d(mesh), triangles, MeshMaterial3d(ink.0.clone()), Transform::default()));
        // What stands around and above would only shade the whole room.
        let (mesh, triangles) = sent(&mut meshes, standing(&around, Strokes::Long).packed());
        children.spawn((Mesh3d(mesh), triangles, MeshMaterial3d(ink.0.clone()), Transform::default(), NotShadowCaster));
    });
}

/// What is walked on, what stands around it, and where the gourds hang.
fn dress(room: &Room) -> (Assembly, Assembly, Vec<Vec3>) {
    let mut ground = Assembly::default();
    let mut around = Assembly::default();
    floor(&mut ground, room);
    wall(&mut around, room);
    overhead(&mut around, room);
    strewn(&mut ground, room);
    let lamps = lamps(&mut around, room);
    match room.shape {
        Shape::Nest => nest(&mut ground, room),
        Shape::Flood => flood(&mut ground, room),
        Shape::Bridge => bridges(&mut around, room),
        Shape::Hall => pillars(&mut ground, room),
        Shape::Shaft => shaft(&mut ground, room),
        Shape::Hollow => hanging(&mut around, room),
    }
    (ground, around, lamps)
}

fn salt(room: &Room) -> i32 {
    (room.salt % 9973) as i32
}

/// The place of a column of the floor, by its cell.
fn cell(half: Vec2, i: i32, k: i32) -> Vec2 {
    Vec2::new(i as f32 + 0.5, k as f32 + 0.5) * VOXEL - half
}

/// Trodden earth, with old roots running under it that show as long ridges, and moss where nobody
/// walks.
fn grain(p: Vec2, salt: i32) -> Mat {
    let bent = p + Vec2::new(fbm(p.x * 0.09, p.y * 0.09, salt), fbm(p.x * 0.09, p.y * 0.09, salt + 1)) * 16.0;
    // Where two slow lumps of noise meet there is a root: they wind, fork and end.
    let ridge = (fbm(bent.x * 0.13, bent.y * 0.13, salt + 4) - 0.5).abs() * 5.0;
    let patch = fbm(p.x * 0.16, p.y * 0.16, salt + 2);
    let speck = hash((p.x * 4.0).floor() as i32, salt, (p.y * 4.0).floor() as i32);
    if ridge < 0.07 {
        Mat::Bark
    } else if ridge < 0.13 {
        Mat::BarkDark
    } else if patch > 0.66 + speck * 0.05 {
        if patch > 0.74 { Mat::Moss } else { Mat::MossDark }
    } else if speck > 0.985 {
        Mat::Rock
    } else {
        Mat::Earth
    }
}

/// The height of the floor under a column, which reaches a little past the edge so that the roots
/// stand on something.
fn ground(room: &Room, p: Vec2) -> f32 {
    let h = room.floor(p);
    if h < WALL - 0.1 {
        return h;
    }
    [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().map(|way| room.floor(p + way * CLEAR)).filter(|h| *h > PIT + 0.1).fold(h, f32::min)
}

/// Columns of earth and wood. Over a chasm they end in ragged points, elsewhere a little below the
/// lowest floor beside them.
fn floor(out: &mut Assembly, room: &Room) {
    let half = room.half();
    let salt = salt(room);
    let (wide, long) = ((half.x * 2.0 / VOXEL).ceil() as i32, (half.y * 2.0 / VOXEL).ceil() as i32);
    let chasm = matches!(room.shape, Shape::Bridge | Shape::Hollow);
    // The lowest voxel kept, and how high the highest reaches.
    let (low, high) = (if chasm { -22 } else { -5 }, ((WALL - 1.0) / VOXEL) as i32);
    let columns: Vec<Option<(i32, i32)>> = (0..long)
        .flat_map(|k| (0..wide).map(move |i| (i, k)))
        .map(|(i, k)| {
            let p = cell(half, i, k);
            let h = ground(room, p);
            if h >= WALL - 0.1 || h <= PIT + 0.1 {
                return None;
            }
            let top = (h / VOXEL).round() as i32 - 1;
            let beside = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|way| room.floor(p + way * VOXEL)).into_iter().fold(h, f32::min);
            let bottom = if chasm {
                // Deeper towards the middle of an island, and never twice the same.
                let deep = room.discs.iter().map(|disc| (1.0 - p.distance(disc.at) / disc.radius).max(0.0) * disc.radius * 1.5).fold(0.8, f32::max);
                top - ((deep + hash(i / 2, salt + 3, k / 2) * 1.6) / VOXEL) as i32
            } else {
                (beside.max(-1.0) / VOXEL).round() as i32 - 2
            };
            Some((bottom.max(low), top))
        })
        .collect();
    put(out, [wide, high - low, long], [wide as f32 / 2.0, -low as f32, long as f32 / 2.0], Vec3::ZERO, Quat::IDENTITY, VOXEL, |at| {
        let (bottom, top) = columns[(at.z * wide + at.x) as usize]?;
        let y = at.y + low;
        if y < bottom || y > top {
            return None;
        }
        let p = cell(half, at.x, at.z);
        Some(if y == top {
            grain(p, salt)
        } else {
            match hash((at.x + at.z) / 3, y / 2 + salt, 5) {
                v if v > 0.7 => Mat::Bark,
                v if v > 0.3 => Mat::BarkDark,
                _ => Mat::RockDark,
            }
        })
    });
}

/// How large the way down is drawn.
const MOUTH_WIDE: f32 = 1.35;

/// The way down, at the way in of the First Tree, once it has opened.
#[derive(Component)]
pub struct Mouth(i32);

pub fn mouth(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, ink: Res<Ink>, mut meshes: ResMut<Assets<Mesh>>, drawn: Query<(Entity, &Mouth)>) {
    let terrain = place.0.terrain;
    let open = regions.tamed.contains(&terrain.first_tree());
    let there = drawn.iter().any(|(_, mouth)| mouth.0 == terrain.seed);
    if open == there && (open || drawn.is_empty()) {
        return;
    }
    for (entity, _) in &drawn {
        commands.entity(entity).despawn();
    }
    if !open {
        return;
    }
    let (mesh, triangles) = sent(&mut meshes, standing(&way_down(), Strokes::Short).packed());
    commands.spawn((Mouth(terrain.seed), Transform::from_translation(mouth_of(&terrain)).with_scale(Vec3::splat(MOUTH_WIDE)), Visibility::default(), Landmark)).with_children(|children| {
        children.spawn((Mesh3d(mesh), triangles, MeshMaterial3d(ink.0.clone()), Transform::default(), Landmark));
    });
}

/// A dark hole in a crown of roots that rose around it, two of them bent into an arch, and the
/// gourds of those who went down before.
fn way_down() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [20, 1, 20], [10.0, 0.0, 10.0], Vec3::Y * 0.06, Quat::IDENTITY, 0.22, |p| {
        let q = Vec2::new(p.x as f32 - 9.5, p.z as f32 - 9.5);
        let far = q.length() + hash(p.x, 3, p.z) * 1.2;
        (far < 10.0).then_some(if far > 8.0 { Mat::Earth } else if far > 6.2 { Mat::BarkDark } else { Mat::RockDark })
    });
    for i in 0..11 {
        let angle = i as f32 / 11.0 * TAU;
        let p = |turn: f32, out_of: f32, y: f32| Vec3::new((angle + turn).cos() * out_of, y, (angle + turn).sin() * out_of);
        let high = 0.5 + hash(i, 1, 91) * 0.9;
        limb(&mut out, p(-0.2, 3.1, -0.3), p(0.25, 2.3, high), 0.42, 0.28, ROOT * 0.6, i + 90, bark);
        limb(&mut out, p(0.25, 2.3, high), p(0.6, 1.8, 0.1), 0.28, 0.1, ROOT * 0.6, i + 120, pale);
    }
    for side in [-1.0f32, 1.0] {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
        limb(&mut out, p(2.9, -0.4, 0.6), p(2.3, 2.6, 0.1), 0.55, 0.36, ROOT * 0.6, 150, bark);
        limb(&mut out, p(2.3, 2.6, 0.1), p(0.9, 4.2, -0.1), 0.36, 0.3, ROOT * 0.6, 151, bark);
        limb(&mut out, p(0.9, 4.2, -0.1), p(-0.5, 4.4, -0.2), 0.3, 0.16, ROOT * 0.6, 152, pale);
        gourd(&mut out, p(1.55, 2.7, 0.2), 0.27, side as i32 + 2);
    }
    out
}

/// The points of the edge of a room, each with the way out of it.
fn edge(room: &Room, apart: f32) -> Vec<(Vec2, Vec2)> {
    // Where a ray from the middle leaves the room.
    let many = (room.half().element_sum() * std::f32::consts::PI / apart) as usize;
    (0..many)
        .map(|i| {
            let way = Vec2::from_angle(i as f32 / many as f32 * TAU);
            let (mut near, mut far) = (0.0, room.half().length() + 1.0);
            for _ in 0..12 {
                let middle = (near + far) / 2.0;
                if room.inside(way * middle) { near = middle } else { far = middle }
            }
            (way * near, way)
        })
        .collect()
}

fn bark(p: IVec3, salt: i32) -> Mat {
    match hash((p.x + p.z * 2) / 2, p.y / 8, salt) {
        v if v > 0.7 => Mat::Bark,
        v if v < 0.08 => Mat::MossDark,
        _ => Mat::BarkDark,
    }
}

fn pale(p: IVec3, salt: i32) -> Mat {
    match hash((p.x + p.z * 2) / 2, p.y / 8, salt) {
        v if v > 0.92 => Mat::Path,
        v if v < 0.3 => Mat::Earth,
        _ => Mat::Bark,
    }
}

/// A wall of dark earth, and before it the roots that came down through it.
fn wall(out: &mut Assembly, room: &Room) {
    let half = room.half() + Vec2::splat(CLEAR + BEHIND);
    let salt = salt(room);
    let step = 0.6;
    let (wide, long) = ((half.x * 2.0 / step).ceil() as i32, (half.y * 2.0 / step).ceil() as i32);
    let around = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::splat(0.7), Vec2::splat(-0.7), Vec2::new(0.7, -0.7), Vec2::new(-0.7, 0.7)];
    let column = |i: i32, k: i32| {
        let p = Vec2::new(i as f32 + 0.5, k as f32 + 0.5) * step - half;
        let near = |far: f32| around.into_iter().any(|way| room.inside(p + way * far));
        let close = !room.inside(p) && !near(CLEAR) && near(CLEAR + BEHIND);
        close.then(|| ((WALL + 0.5 + fbm(p.x * 0.3, p.y * 0.3, salt + 7) * 5.0) / step) as i32)
    };
    let columns: Vec<Option<i32>> = (0..long).flat_map(|k| (0..wide).map(move |i| (i, k))).map(|(i, k)| column(i, k)).collect();
    let low = -(if matches!(room.shape, Shape::Bridge | Shape::Hollow) { 18 } else { 4 });
    put(out, [wide, 26 - low, long], [wide as f32 / 2.0, -low as f32, long as f32 / 2.0], Vec3::ZERO, Quat::IDENTITY, step, |at| {
        let top = columns[(at.z * wide + at.x) as usize]?;
        let y = at.y + low;
        // Layers of the earth, that heave along the wall.
        let heave = fbm(at.x as f32 * 0.09, at.z as f32 * 0.09, salt + 9) * 7.0;
        let layer = ((y as f32 + heave) / 3.0).floor() as i32;
        (y < top).then(|| if y == top - 1 {
            Mat::MossDark
        } else {
            match hash(layer, salt, 19) {
                v if v > 0.72 => Mat::BarkDark,
                _ => Mat::RockDark,
            }
        })
    });
    let foot = if low < -3 { -9.0 } else { -1.0 };
    for (i, (at, way)) in edge(room, BETWEEN_ROOTS).into_iter().enumerate() {
        let i = i as i32;
        let dice = |k: i32| hash(i, salt + k, 17);
        let aside = Vec2::new(-way.y, way.x) * (dice(1) - 0.5) * 3.0;
        let (thick, high) = (0.22 + dice(2) * dice(2) * 0.6, WALL - 1.0 + dice(3) * 5.0);
        let p = |out: f32, along: f32, y: f32| {
            let q = at + way * out + aside * along;
            Vec3::new(q.x, y, q.y)
        };
        let knee = p(0.55 + dice(4) * 0.3, -0.4, 2.0 + dice(5) * 3.0);
        limb(out, p(0.3, 0.0, foot), knee, thick * 1.4, thick, ROOT, i + salt, bark);
        limb(out, knee, p(0.9, 0.8, high), thick, thick * 0.6, ROOT, i + salt + 1, bark);
        // Some reach out over the floor's edge at its foot.
        if dice(6) > 0.6 && low == -4 {
            limb(out, p(0.4, 0.0, 1.2), p(-0.7 - dice(7) * 1.6, 0.6, -0.25), thick * 0.6, 0.12, ROOT * 0.6, i + salt + 2, pale);
        }
    }
}

/// What grows and lies at the foot of the walls: mushrooms that give a little light, ferns and
/// stones.
fn strewn(out: &mut Assembly, room: &Room) {
    let salt = salt(room);
    for (i, (at, way)) in edge(room, 1.0 / STREWN).into_iter().enumerate() {
        let i = i as i32;
        let dice = |k: i32| hash(i, salt + k, 59);
        let q = at - way * (0.1 + dice(1) * dice(1) * 2.4) + Vec2::new(-way.y, way.x) * (dice(2) - 0.5);
        let h = room.floor(q);
        if !(PIT + 1.0..WALL - 1.0).contains(&h) {
            continue;
        }
        let foot = Vec3::new(q.x, h, q.y);
        match (dice(3) * 9.0) as u32 {
            0 => mushrooms(out, foot, i + salt),
            1..=3 => fern(out, foot, 0.35 + dice(4) * 0.4, i + salt),
            4 | 5 => stone(out, foot, 0.14 + dice(4) * dice(4) * 0.5, i + salt),
            _ => {}
        }
    }
}

fn mushrooms(out: &mut Assembly, at: Vec3, salt: i32) {
    for k in 0..3 {
        let dice = |s: i32| hash(k, salt + s, 61);
        let q = at + Vec3::new(dice(1) - 0.5, 0.0, dice(2) - 0.5) * 0.7;
        let high = 0.12 + dice(3) * 0.28;
        put(out, [1, 4, 1], [0.5, 0.0, 0.5], q, Quat::from_rotation_y(dice(4) * TAU), high / 4.0, |_| Some(Mat::Path));
        put(out, [5, 2, 5], [2.5, 0.0, 2.5], q + Vec3::Y * high, Quat::from_rotation_y(dice(4) * TAU), 0.06, |p| {
            let far = IVec2::new(p.x - 2, p.z - 2).length_squared();
            (far <= if p.y == 0 { 6 } else { 2 }).then_some(if p.y == 0 { Mat::Flower } else { Mat::Glow })
        });
    }
}

fn fern(out: &mut Assembly, at: Vec3, long: f32, salt: i32) {
    for k in 0..6 {
        let angle = (k as f32 + hash(k, salt, 67)) / 6.0 * TAU;
        let way = Vec3::new(angle.cos(), 0.0, angle.sin());
        let bend = at + way * long * 0.5 + Vec3::Y * long * 0.6;
        limb(out, at, bend, 0.06, 0.05, 0.08, salt + k, leaf);
        limb(out, bend, at + way * long * 1.1 + Vec3::Y * long * 0.35, 0.05, 0.03, 0.08, salt + k, leaf);
    }
}

fn leaf(p: IVec3, salt: i32) -> Mat {
    if hash(p.y / 2, salt, 71) > 0.6 { Mat::LeafMid } else { Mat::LeafDark }
}

fn stone(out: &mut Assembly, at: Vec3, wide: f32, salt: i32) {
    let voxel = wide / 3.0;
    put(out, [8, 5, 8], [4.0, 1.0, 4.0], at, Quat::from_rotation_y(salt as f32), voxel, |p| {
        let q = p.as_vec3() + 0.5 - Vec3::new(4.0, 1.0, 4.0);
        let lump = hash(p.x / 2, p.y / 2 + salt, p.z / 2) * 1.2;
        ((q * Vec3::new(1.0, 1.5, 1.2)).length() < 2.6 + lump).then_some(if p.y > 2 && lump > 0.6 { Mat::MossDark } else { Mat::Rock })
    });
}

/// Great roots that cross the dark overhead, high enough to hide nothing.
fn overhead(out: &mut Assembly, room: &Room) {
    let salt = salt(room);
    let reach = room.half().max_element() + 1.0;
    for i in 0..5 {
        let dice = |k: i32| hash(i, salt + k, 23);
        let angle = (i as f32 + dice(1) * 0.6) / 5.0 * std::f32::consts::PI;
        let way = Vec2::from_angle(angle);
        let off = Vec2::new(-way.y, way.x) * (dice(2) - 0.5) * reach;
        let p = |along: f32, y: f32| {
            let q = (way * along * reach + off).clamp(-room.half() - Vec2::ONE, room.half() + Vec2::ONE);
            Vec3::new(q.x, y, q.y)
        };
        let thick = 0.35 + dice(3) * 0.5;
        let middle = OVER + dice(4) * 4.0;
        limb(out, p(-1.0, WALL + 1.0), p(-0.35, middle), thick * 1.6, thick, ROOT * 1.5, i + 31, bark);
        limb(out, p(-0.35, middle), p(0.4, middle + (dice(5) - 0.5) * 3.0), thick, thick * 0.8, ROOT * 1.5, i + 41, bark);
        limb(out, p(0.4, middle + (dice(5) - 0.5) * 3.0), p(1.0, WALL + 1.0), thick * 0.8, thick * 1.4, ROOT * 1.5, i + 51, bark);
    }
}

/// A gourd of light on its stalk.
fn gourd(out: &mut Assembly, at: Vec3, wide: f32, salt: i32) {
    let voxel = 0.16;
    let r = (wide / voxel).ceil() as i32;
    put(out, [r * 2, r * 3, r * 2], [r as f32, r as f32, r as f32], at, Quat::from_rotation_y(salt as f32), voxel, |p| {
        let q = (p.as_vec3() + 0.5 - Vec3::splat(r as f32)) * voxel;
        let belly = q.length() < wide;
        let neck = (q - Vec3::Y * wide * 1.1).length() < wide * 0.55;
        let stalk = q.y > wide * 1.4 && q.x.abs() < voxel && q.z.abs() < voxel;
        if belly || neck { Some(Mat::Glow) } else { stalk.then_some(Mat::BarkDark) }
    });
}

/// Gourds of light that hang around the room. Says where they are.
fn lamps(out: &mut Assembly, room: &Room) -> Vec<Vec3> {
    let salt = salt(room);
    let around = edge(room, 1.0);
    (0..LAMPS)
        .map(|i| {
            let (at, way) = around[(i * around.len() / LAMPS + salt as usize) % around.len()];
            let q = at - way * 0.7;
            let ground = room.floor(q);
            let ground = if ground < WALL - 1.0 && ground > PIT + 1.0 { ground } else { 0.0 };
            let p = Vec3::new(q.x, ground + 2.8 + hash(i as i32, salt, 29) * 1.2, q.y);
            let back = at + way * 0.8;
            limb(out, Vec3::new(back.x, p.y + 2.2, back.y), p + Vec3::Y * 0.9, 0.3, 0.1, ROOT * 0.6, i as i32 + 61, bark);
            gourd(out, p, 0.32, i as i32);
            p
        })
        .collect()
}

/// A pale egg, lit from within at its crown.
fn egg(out: &mut Assembly, at: Vec3, wide: f32, turn: f32, salt: i32) {
    let voxel = 0.18;
    let (r, h) = ((wide / voxel).ceil() as i32, (wide * 1.5 / voxel).ceil() as i32);
    put(out, [r * 2, h * 2, r * 2], [r as f32, 0.0, r as f32], at, Quat::from_euler(EulerRot::YXZ, turn, 0.22, 0.0), voxel, |p| {
        let q = (p.as_vec3() - Vec3::new(r as f32 - 0.5, h as f32 * 0.8, r as f32 - 0.5)) * voxel;
        let tall = if q.y > 0.0 { wide * 1.6 } else { wide * 1.15 };
        let inside = (q.x * q.x + q.z * q.z) / (wide * wide) + (q.y / tall).powi(2) < 1.0;
        inside.then(|| match hash(p.x / 2 + salt, p.y / 2, p.z / 2) {
            v if q.y > wide * 0.9 && v > 0.45 => Mat::Glow,
            v if v > 0.85 => Mat::MossDark,
            v if v > 0.6 => Mat::Path,
            _ => Mat::Flower,
        })
    });
}

/// Clutches of eggs where the world stops the feet, and shells underfoot.
fn nest(out: &mut Assembly, room: &Room) {
    let salt = salt(room);
    for (i, solid) in room.solids.iter().enumerate() {
        let at = solid.at - roots::ORIGIN;
        let wide = solid.radius;
        for k in 0..4 {
            let dice = |s: i32| hash(i as i32 * 7 + k, salt + s, 31);
            let aside = Vec2::from_angle(dice(1) * TAU) * if k == 0 { 0.0 } else { wide * 0.75 };
            let size = if k == 0 { wide * 0.62 } else { wide * (0.3 + dice(2) * 0.2) };
            egg(out, Vec3::new(at.x + aside.x, 0.0, at.y + aside.y), size, dice(3) * TAU, k);
        }
    }
    // A woven rim around the mound.
    for i in 0..11 {
        let (a, b) = (i as f32 / 11.0 * TAU, (i as f32 + 1.6) / 11.0 * TAU);
        let p = |angle: f32, y: f32| Vec3::new(angle.cos() * 5.1, y, angle.sin() * 5.1);
        limb(out, p(a, 0.15), p(b, 0.45), 0.24, 0.16, ROOT * 0.6, i + 71, pale);
    }
}

/// Still water over the floor, broken by pads of leaves, and the stumps that stand in it.
fn flood(out: &mut Assembly, room: &Room) {
    let half = room.half();
    let salt = salt(room);
    let step = VOXEL * 2.0;
    let (wide, long) = ((half.x * 2.0 / step).ceil() as i32, (half.y * 2.0 / step).ceil() as i32);
    put(out, [wide, 1, long], [wide as f32 / 2.0, 0.0, long as f32 / 2.0], Vec3::Y * (WATER - 0.55), Quat::IDENTITY, step, |at| {
        let p = Vec2::new(at.x as f32 + 0.5, at.z as f32 + 0.5) * step - half;
        (room.floor(p) < 0.0).then_some(Mat::Water)
    });
    for i in 0..26 {
        let dice = |s: i32| hash(i, salt + s, 37);
        let p = (Vec2::new(dice(1), dice(2)) - 0.5) * half * 1.9;
        if room.floor(p) < 0.0 && room.floor(p + Vec2::X) < 0.0 && room.floor(p - Vec2::X) < 0.0 {
            put(out, [5, 1, 5], [2.5, 0.0, 2.5], Vec3::new(p.x, WATER + 0.22, p.y), Quat::from_rotation_y(dice(3) * TAU), 0.14, |at| {
                let q = IVec2::new(at.x - 2, at.z - 2);
                (q.length_squared() < 7 && !(q.x > 0 && q.y == 0)).then_some(if i % 7 == 0 && q == IVec2::ZERO { Mat::Flower } else { Mat::LeafMid })
            });
        }
    }
    stumps(out, room, 3.5);
}

/// What stands where the world stops the feet: the stumps of roots cut long ago.
fn stumps(out: &mut Assembly, room: &Room, high: f32) {
    for (i, solid) in room.solids.iter().enumerate() {
        let at = solid.at - roots::ORIGIN;
        let foot = Vec3::new(at.x, -0.8, at.y);
        let lean = Vec3::new(hash(i as i32, 1, 41) - 0.5, 0.0, hash(i as i32, 2, 41) - 0.5);
        for k in 0..3 {
            let angle = k as f32 / 3.0 * TAU + i as f32;
            let off = Vec3::new(angle.cos(), 0.0, angle.sin()) * solid.radius * 0.4;
            let tall = high * (0.6 + 0.4 * hash(i as i32, k, 43));
            limb(out, foot + off * 1.4, foot + lean - off * 0.5 + Vec3::Y * tall, solid.radius * 0.7, 0.2, ROOT * 0.7, i as i32 * 3 + k, pale);
        }
    }
}

/// The pillars of a guardian's hall, up into the dark, and a ring worn into its floor.
fn pillars(out: &mut Assembly, room: &Room) {
    for (i, solid) in room.solids.iter().enumerate() {
        let at = solid.at - roots::ORIGIN;
        for k in 0..3 {
            // Three roots wound around one another.
            let turn = |y: f32| {
                let angle = k as f32 / 3.0 * TAU + y * 0.22 + i as f32;
                Vec3::new(at.x + angle.cos() * 0.6, y, at.y + angle.sin() * 0.6)
            };
            for piece in 0..4 {
                let (a, b) = (-0.6 + piece as f32 * 3.4, -0.6 + (piece + 1) as f32 * 3.4);
                limb(out, turn(a), turn(b), 0.55, 0.5, ROOT, i as i32 * 5 + k, bark);
            }
        }
    }
    let r = 6.0;
    for i in 0..48 {
        let angle = i as f32 / 48.0 * TAU;
        let at = Vec3::new(angle.cos() * r, -0.3, angle.sin() * r - 2.0);
        if i % 6 != 0 {
            put(out, [3, 2, 2], [1.5, 0.0, 1.0], at, Quat::from_rotation_y(-angle + TAU / 4.0), 0.18, |_| Some(if i % 6 == 3 { Mat::Ochre } else { Mat::Rock }));
        }
    }
}

/// Gourds on the ledges, so that the way up is read from below, and roots across its heart.
fn shaft(out: &mut Assembly, room: &Room) {
    let path = room.path();
    for (i, p) in path.iter().enumerate().skip(1) {
        let out_of = p.normalize_or_zero();
        let q = *p + out_of * 1.6;
        let y = room.floor(q);
        if y < WALL - 1.0 {
            gourd(out, Vec3::new(q.x, y + 0.3, q.y), 0.2, i as i32);
        }
    }
    for i in 0..5 {
        let angle = i as f32 / 5.0 * TAU + 0.4;
        let (a, b) = (Vec2::from_angle(angle) * 4.6, Vec2::from_angle(angle + 0.7) * 1.2);
        limb(out, Vec3::new(a.x, 0.05, a.y), Vec3::new(b.x, -0.25, b.y), 0.32, 0.12, ROOT * 0.6, i + 81, pale);
    }
}

/// Under each bridge, the round root it is.
fn bridges(out: &mut Assembly, room: &Room) {
    for (i, bridge) in room.bridges.iter().enumerate() {
        for (k, pair) in bridge.windows(2).enumerate() {
            let at = |p: Vec2| Vec3::new(p.x, -1.75, p.y);
            let salt = (i * 10 + k) as i32;
            limb(out, at(pair[0]), at(pair[1]), 1.35, 1.35, ROOT, salt, bark);
            // A thinner one winds beside it.
            let side = Vec3::new(1.5, 0.5, 0.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
            limb(out, at(pair[0]) + side, at(pair[1]) - side, 0.28, 0.28, ROOT * 0.7, salt + 40, pale);
        }
    }
}

/// Roots that hang from under the islands into the dark.
fn hanging(out: &mut Assembly, room: &Room) {
    let salt = salt(room);
    for (i, disc) in room.discs.iter().enumerate() {
        for k in 0..6 {
            let dice = |s: i32| hash(i as i32 * 9 + k, salt + s, 47);
            let q = disc.at + Vec2::from_angle(dice(1) * TAU) * disc.radius * (0.3 + 0.6 * dice(2));
            let top = Vec3::new(q.x, disc.high - 1.0, q.y);
            let end = top + Vec3::new(dice(3) - 0.5, -(4.0 + dice(4) * 7.0), dice(5) - 0.5);
            limb(out, top, end, 0.34, 0.08, ROOT * 0.7, i as i32 * 9 + k, if k % 2 == 0 { bark } else { pale });
        }
        gourd(out, Vec3::new(disc.at.x, disc.high - 0.2 - disc.radius * 0.9, disc.at.y + disc.radius * 0.95), 0.3, i as i32);
    }
}
