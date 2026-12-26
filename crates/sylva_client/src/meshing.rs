//! Turns voxels into triangles.

use bevy::{
    asset::RenderAssetUsages,
    math::Affine3A,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use sylva_worldgen::{
    Assembly, Mat, Part, Terrain,
    noise::{fbm, hash},
    terrain::{CLOUD_LEVEL, VOXEL, WATER_LEVEL},
};

/// Longest strip of voxels drawn as one face. Short strips read as brush strokes.
const STRIP: i32 = 4;
/// Ground below this lies under the clouds, and walls higher than this are stone.
const ABYSS: f32 = -5.0;
const CLIFF: f32 = 1.1;
/// Tone value that tells the shader to pick one per ground voxel.
const TONE_FROM_POSITION: f32 = -1.0;

#[derive(Default)]
pub struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// (material, occlusion)
    surface: Vec<[f32; 2]>,
    /// (tone, wind)
    motion: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

struct Corner {
    at: Vec3,
    open: f32,
    sway: f32,
}

impl MeshBuilder {
    fn quad(&mut self, corners: [Corner; 4], normal: Vec3, mat: u8, tone: f32) {
        let first = self.positions.len() as u32;
        // Split along the darker diagonal, otherwise occlusion shows a crease.
        let flip = corners[0].open + corners[2].open < corners[1].open + corners[3].open;
        for corner in corners {
            self.positions.push(corner.at.to_array());
            self.normals.push(normal.to_array());
            self.surface.push([mat as f32, corner.open]);
            self.motion.push([tone, corner.sway]);
        }
        let order = if flip { [1, 2, 3, 1, 3, 0] } else { [0, 1, 2, 0, 2, 3] };
        self.indices.extend(order.map(|i| first + i));
    }

    pub fn assembly(&mut self, assembly: &Assembly) {
        for part in &assembly.parts {
            self.part(part);
        }
    }

    pub fn part(&mut self, part: &Part) {
        let model = &part.model;
        let height = model.size.y as f32;
        let salt = (part.transform.translation.x * 57.0) as i32;
        let thin = model.size.x == 1 && model.size.z == 1;
        for axis in 0..3 {
            // Strips run along the longer side of the model: up a trunk, across a leaf cloud.
            let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
            let (along, across) = if model.size[one] > model.size[two] { (one, two) } else { (two, one) };
            for side in [1, -1] {
                let mut n = IVec3::ZERO;
                n[axis] = side;
                let (mut u, mut v) = (IVec3::ZERO, IVec3::ZERO);
                u[one] = 1;
                v[two] = 1;
                if side < 0 {
                    std::mem::swap(&mut u, &mut v);
                }
                let normal = part.transform.transform_vector3(n.as_vec3()).normalize();
                let face = |p: IVec3| {
                    let mat = model.get(p);
                    (mat != 0 && model.get(p + n) == 0).then_some(mat)
                };
                let open = |p: IVec3| {
                    [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                        let (du, dv) = (u * (a * 2 - 1), v * (b * 2 - 1));
                        let full = |q: IVec3| (model.get(p + n + q) != 0) as i32;
                        let (s, t) = (full(du), full(dv));
                        let hidden = if s + t == 2 { 3 } else { s + t + full(du + dv) };
                        1.0 - hidden as f32 / 3.0
                    })
                };
                for layer in 0..model.size[axis] {
                    for row in 0..model.size[across] {
                        let at = |i: i32| {
                            let mut p = IVec3::ZERO;
                            p[axis] = layer;
                            p[across] = row;
                            p[along] = i;
                            p
                        };
                        let mut i = 0;
                        while i < model.size[along] {
                            let p = at(i);
                            let Some(mat) = face(p) else {
                                i += 1;
                                continue;
                            };
                            let light = open(p);
                            let tone = hash(p.x + salt, p.y, p.z);
                            let longest = if thin { 9 } else { 1 + (tone * STRIP as f32) as i32 };
                            let mut end = i + 1;
                            while light == [1.0; 4]
                                && end < (i + longest).min(model.size[along])
                                && face(at(end)) == Some(mat)
                                && open(at(end)) == light
                            {
                                end += 1;
                            }
                            let mut size = IVec3::ONE;
                            size[along] = end - i;
                            let mut k = 0;
                            let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                                let local = (p + n.max(IVec3::ZERO) + (u * a + v * b) * size).as_vec3();
                                let bend = if part.rooted { (local.y / height).powi(2) } else { 1.0 };
                                k += 1;
                                Corner {
                                    at: part.transform.transform_point3(local),
                                    open: light[k - 1],
                                    sway: part.sway * bend,
                                }
                            });
                            self.quad(corners, normal, mat, hash(p.z, p.x + salt, p.y));
                            i = end;
                        }
                    }
                }
            }
        }
    }

    /// One square of ground, `cells` voxels of `step` metres wide.
    pub fn ground(&mut self, terrain: &Terrain, origin: Vec2, cells: i32, step: f32) {
        let side = cells + 2;
        let rise = VOXEL.max(step.min(1.0));
        let at = |i: i32, k: i32| ((k + 1) * side + i + 1) as usize;
        let centre = |i: i32, k: i32| origin + (Vec2::new(i as f32, k as f32) + 0.5) * step;
        let mut heights = vec![0.0f32; (side * side) as usize];
        let mut mats = vec![0u8; heights.len()];
        for k in -1..=cells {
            for i in -1..=cells {
                let c = centre(i, k);
                let (height, mat) = terrain.column(c.x, c.y, rise);
                heights[at(i, k)] = height;
                mats[at(i, k)] = mat as u8;
            }
        }
        let point = |i: i32, y: f32, k: i32| {
            Vec3::new(origin.x + i as f32 * step, y, origin.y + k as f32 * step)
        };
        // One sheet of water is enough: it shows wherever the ground is lower.
        if heights.iter().any(|h| (ABYSS..WATER_LEVEL).contains(h)) {
            self.sheet(origin, origin + cells as f32 * step, WATER_LEVEL, Mat::Water);
        }
        // Tops: cells in the open merge into long strips, cells near a ledge get occlusion.
        let ledge = |i: i32, k: i32| {
            let h = heights[at(i, k)];
            (-1..=1).any(|b| (-1..=1).any(|a| heights[at(i + a, k + b)] > h + 0.01))
        };
        for k in 0..cells {
            let mut i = 0;
            while i < cells {
                let (h, mat) = (heights[at(i, k)], mats[at(i, k)]);
                if h < ABYSS {
                    i += 1;
                    continue;
                }
                let shaded = ledge(i, k);
                let mut end = i + 1;
                while !shaded
                    && end < cells
                    && heights[at(end, k)] == h
                    && mats[at(end, k)] == mat
                    && !ledge(end, k)
                {
                    end += 1;
                }
                let corner = |x: i32, z: i32, a: i32, b: i32| {
                    let up = |a: i32, b: i32| (heights[at(i + a, k + b)] > h + 0.01) as i32;
                    let hidden = match (shaded, up(a, 0), up(0, b)) {
                        (false, ..) => 0,
                        (_, 1, 1) => 3,
                        (_, s, t) => s + t + up(a, b),
                    };
                    Corner { at: point(x, h, z), open: 1.0 - hidden as f32 / 3.0, sway: 0.0 }
                };
                let corners = [
                    corner(i, k, -1, -1),
                    corner(i, k + 1, -1, 1),
                    corner(end, k + 1, 1, 1),
                    corner(end, k, 1, -1),
                ];
                self.quad(corners, Vec3::Y, mat, TONE_FROM_POSITION);
                i = end;
            }
        }
        // Sides: one voxel of moss, then earth. Edges of the square reach lower, to hide
        // the seam with a neighbour drawn at another resolution.
        for k in 0..cells {
            for i in 0..cells {
                let h = heights[at(i, k)];
                let sides = [
                    (IVec2::X, [(1, 1), (1, 0)]),
                    (IVec2::NEG_X, [(0, 0), (0, 1)]),
                    (IVec2::Y, [(0, 1), (1, 1)]),
                    (IVec2::NEG_Y, [(1, 0), (0, 0)]),
                ];
                for (n, [a, b]) in sides {
                    let next = IVec2::new(i, k) + n;
                    let outside = next.cmplt(IVec2::ZERO).any() || next.cmpge(IVec2::splat(cells)).any();
                    let below = heights[at(next.x, next.y)];
                    // Clouds hide the foot of a cliff.
                    let low = if below < ABYSS { CLOUD_LEVEL - 9.0 } else { below.min(h) - if outside { 1.0 + step } else { 0.0 } };
                    if low >= h - 0.01 || h < ABYSS {
                        continue;
                    }
                    let lip = (h - rise).max(low);
                    let normal = Vec3::new(n.x as f32, 0.0, n.y as f32);
                    let mut wall = |top: f32, bottom: f32, mat: u8| {
                        let open = |y: f32| if y <= low + 0.01 { 0.45 } else { 1.0 };
                        let corner = |(dx, dz): (i32, i32), y: f32| Corner {
                            at: point(i + dx, y, k + dz),
                            open: open(y),
                            sway: 0.0,
                        };
                        let corners = [corner(a, bottom), corner(b, bottom), corner(b, top), corner(a, top)];
                        self.quad(corners, normal, mat, TONE_FROM_POSITION);
                    };
                    wall(h, lip, mats[at(i, k)]);
                    if lip - low > CLIFF {
                        // Tall blocks of split stone.
                        let foot = centre(i, k) + n.as_vec2() * step * 0.4;
                        let mut top = lip;
                        while top > low + 0.01 {
                            let layer = (top / 1.75).ceil() as i32 - 1;
                            let bottom = (layer as f32 * 1.75).max(low);
                            let dark = hash((foot.x * 0.8).floor() as i32, layer / 2, (foot.y * 0.8).floor() as i32) > 0.6;
                            wall(top, bottom, if dark { Mat::RockDark } else { Mat::Rock } as u8);
                            top = bottom;
                        }
                    } else if lip > low + 0.01 {
                        wall(lip, low, Mat::Earth as u8);
                    }
                }
            }
        }
    }

    /// The sea of clouds: blocks at slightly different heights that drift a little.
    pub fn clouds(&mut self, terrain: &Terrain, origin: Vec2, side: f32, step: f32) {
        let cells = (side / step) as i32;
        let centre = |i: i32, k: i32| origin + (Vec2::new(i as f32, k as f32) + 0.5) * step;
        if [(0, 0), (cells, 0), (0, cells), (cells, cells), (cells / 2, cells / 2)].iter().all(|(i, k)| terrain.shape(centre(*i, *k).x, centre(*i, *k).y).clouds < 0.25) {
            return;
        }
        let top = |i: i32, k: i32| {
            let c = centre(i, k);
            let swell = fbm(c.x * 0.035, c.y * 0.035, 88) * 8.0 + hash((c.x / 8.0).floor() as i32, 9, (c.y / 8.0).floor() as i32) * 1.4 + hash(c.x as i32, 9, c.y as i32) * 0.7 - 5.6;
            CLOUD_LEVEL + swell.round()
        };
        for k in 0..cells {
            for i in 0..cells {
                let c = centre(i, k);
                let shape = terrain.shape(c.x, c.y);
                if shape.clouds < 0.5 || shape.height > CLOUD_LEVEL + 3.0 {
                    continue;
                }
                let high = top(i, k);
                let (a, b) = (c - step / 2.0, c + step / 2.0);
                let tone = hash(c.x as i32, 4, c.y as i32);
                let corner = |x: f32, y: f32, z: f32, open: f32| Corner { at: Vec3::new(x, y, z), open, sway: 0.0 };
                self.quad([corner(a.x, high, a.y, 1.0), corner(a.x, high, b.y, 1.0), corner(b.x, high, b.y, 1.0), corner(b.x, high, a.y, 1.0)], Vec3::Y, Mat::Cloud as u8, tone);
                for (n, from, to) in [
                    (IVec2::X, Vec2::new(b.x, b.y), Vec2::new(b.x, a.y)),
                    (IVec2::NEG_X, Vec2::new(a.x, a.y), Vec2::new(a.x, b.y)),
                    (IVec2::Y, Vec2::new(a.x, b.y), Vec2::new(b.x, b.y)),
                    (IVec2::NEG_Y, Vec2::new(b.x, a.y), Vec2::new(a.x, a.y)),
                ] {
                    let next = IVec2::new(i, k) + n;
                    let outside = next.min_element() < 0 || next.max_element() >= cells;
                    let low = if outside { high - 4.0 } else { top(next.x, next.y) };
                    if low < high {
                        self.quad([corner(from.x, low, from.y, 0.6), corner(to.x, low, to.y, 0.6), corner(to.x, high, to.y, 1.0), corner(from.x, high, from.y, 1.0)], n.as_vec2().extend(0.0).xzy(), Mat::Cloud as u8, tone);
                    }
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// A flat square facing up.
    pub fn sheet(&mut self, min: Vec2, max: Vec2, y: f32, mat: Mat) {
        let corners = [(min.x, min.y), (min.x, max.y), (max.x, max.y), (max.x, min.y)]
            .map(|(x, z)| Corner { at: Vec3::new(x, y, z), open: 1.0, sway: 0.0 });
        self.quad(corners, Vec3::Y, mat as u8, 0.5);
    }

    pub fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.surface)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.motion)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

pub fn mesh_of(assembly: &Assembly) -> Mesh {
    let mut builder = MeshBuilder::default();
    builder.assembly(assembly);
    builder.build()
}

pub fn placed(at: Vec3, yaw: f32, scale: f32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(yaw), at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sylva_worldgen::VoxelModel;

    fn faces_match_normals(builder: &MeshBuilder) {
        for t in builder.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(builder.positions[i as usize]));
            let normal = Vec3::from(builder.normals[t[0] as usize]);
            assert!((b - a).cross(c - a).dot(normal) > 0.0, "a triangle faces the wrong way");
        }
    }

    #[test]
    fn a_single_voxel_is_a_cube() {
        let mut model = VoxelModel::new(1, 1, 1);
        model.set(IVec3::ZERO, Mat::Rock);
        let mut builder = MeshBuilder::default();
        builder.part(&Part::new(model, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, 1.0));
        assert_eq!(builder.indices.len(), 36);
        faces_match_normals(&builder);
    }

    #[test]
    fn ground_faces_outwards() {
        let mut builder = MeshBuilder::default();
        builder.ground(&Terrain { seed: 7 }, Vec2::new(-8.0, -24.0), 64, 0.25);
        faces_match_normals(&builder);
    }
}
