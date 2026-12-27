//! Turns voxels into triangles.

use bevy::{
    asset::RenderAssetUsages,
    math::Affine3A,
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use sylva_worldgen::{
    Assembly, Mat, Part, Terrain, stratum,
    noise::{fbm, hash},
    terrain::{CLOUD_LEVEL, VOXEL, WATER_LEVEL, Wall},
};

/// Longest strip of voxels drawn as one face. Short strips read as brush strokes.
const STRIP: i32 = 4;
/// Ground below this lies under the clouds, and walls higher than this are stone.
const ABYSS: f32 = -5.0;
const CLIFF: f32 = 1.1;
/// Tone value that tells the shader to pick one per ground voxel.
const TONE_FROM_POSITION: f32 = -1.0;

/// All that a corner of the land carries besides its place: normal, material, occlusion, tone, wind.
pub const FACE: MeshVertexAttribute = MeshVertexAttribute::new("Face", 0x5117a, VertexFormat::Uint32x2);

/// How faces of the same colour are joined.
#[derive(Clone, Copy, PartialEq)]
pub enum Strokes {
    /// Short strips, each of its own tone. For what is seen up close.
    Short,
    /// The same, longer: from far away nobody can tell strips apart.
    Long,
    /// As few faces as possible, of any colour. For what only casts shadows.
    None,
}

#[derive(Clone, Default)]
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

    /// The same without the faces that lie inside another part, where nobody can see them. Not for
    /// shapes whose parts move apart later.
    pub fn standing(&mut self, assembly: &Assembly, strokes: Strokes) {
        let around: Vec<Around> = assembly.parts.iter().map(Around::of).collect();
        for (i, part) in assembly.parts.iter().enumerate() {
            let others: Vec<&Around> = around.iter().enumerate().filter(|(j, other)| *j != i && other.touches(&around[i])).map(|(_, other)| other).collect();
            self.faces(part, strokes, &others);
        }
    }

    /// Adds a copy of something that is already made of faces.
    pub fn stamp(&mut self, shape: &MeshBuilder, by: Affine3A) {
        let first = self.positions.len() as u32;
        self.positions.extend(shape.positions.iter().map(|p| by.transform_point3((*p).into()).to_array()));
        self.normals.extend(shape.normals.iter().map(|n| by.transform_vector3((*n).into()).normalize().to_array()));
        self.surface.extend_from_slice(&shape.surface);
        self.motion.extend_from_slice(&shape.motion);
        self.indices.extend(shape.indices.iter().map(|i| first + i));
    }

    pub fn part(&mut self, part: &Part) {
        self.faces(part, Strokes::Short, &[]);
    }

    fn faces(&mut self, part: &Part, strokes: Strokes, others: &[&Around]) {
        let model = &part.model;
        for axis in 0..3 {
            for side in [1, -1] {
                // The foot of a blade of grass is in the ground.
                if part.rooted && axis == 1 && side < 0 {
                    continue;
                }
                let mut n = IVec3::ZERO;
                n[axis] = side;
                // Strips run along the longer side of the model: up a trunk, across a leaf cloud.
                let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
                let (along, across) = if model.size[one] > model.size[two] { (one, two) } else { (two, one) };
                let normal = part.transform.transform_vector3(n.as_vec3()).normalize();
                let start = (self.positions.len(), self.indices.len());
                self.side(part, strokes, others, normal, n, along, across);
                if strokes == Strokes::Long {
                    // Whichever way takes fewer.
                    let longways = self.split_off(start);
                    self.side(part, strokes, others, normal, n, across, along);
                    if longways.positions.len() < self.positions.len() - start.0 {
                        self.split_off(start);
                        self.stamp(&longways, Affine3A::IDENTITY);
                    }
                }
            }
        }
    }

    /// Takes back what was added since there were so many corners and indices.
    fn split_off(&mut self, (corners, indices): (usize, usize)) -> Self {
        Self {
            positions: self.positions.split_off(corners),
            normals: self.normals.split_off(corners),
            surface: self.surface.split_off(corners),
            motion: self.motion.split_off(corners),
            indices: self.indices.split_off(indices).into_iter().map(|i| i - corners as u32).collect(),
        }
    }

    /// All faces of a part that look along `n`.
    fn side(&mut self, part: &Part, strokes: Strokes, others: &[&Around], normal: Vec3, n: IVec3, along: usize, across: usize) {
        let model = &part.model;
        let height = model.size.y as f32;
        let salt = (part.transform.translation.x * 57.0) as i32;
        let thin = model.size.x == 1 && model.size.z == 1;
        let axis = 3 - along - across;
        let (mut u, mut v) = (IVec3::ZERO, IVec3::ZERO);
        u[(axis + 1) % 3] = 1;
        v[(axis + 2) % 3] = 1;
        if n[axis] < 0 {
            std::mem::swap(&mut u, &mut v);
        }
        let covered = |p: IVec3| {
            let middle = p.as_vec3() + 0.5 + n.as_vec3() * 0.5;
            others.iter().any(|other| {
                // What the wind moves on its own must cover it all the time.
                let loose = if other.part.sway == part.sway { 0.0 } else { other.part.sway + part.sway };
                [(-1, -1), (1, -1), (1, 1), (-1, 1)].iter().all(|(a, b)| {
                    let corner = part.transform.transform_point3(middle + (u * *a + v * *b).as_vec3() * 0.49);
                    other.holds(corner + normal * 0.004) && (loose == 0.0 || other.holds(corner + normal * loose))
                })
            })
        };
        let face = |p: IVec3| {
            let mat = model.get(p);
            let seen = mat != 0 && model.get(p + n) == 0 && (others.is_empty() || !covered(p));
            seen.then_some(if strokes == Strokes::None { Mat::Moss as u8 } else { mat })
        };
        let open = |p: IVec3| {
            if strokes == Strokes::None {
                return [1.0; 4];
            }
            [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                let (du, dv) = (u * (a * 2 - 1), v * (b * 2 - 1));
                let full = |q: IVec3| (model.get(p + n + q) != 0) as i32;
                let (s, t) = (full(du), full(dv));
                let hidden = if s + t == 2 { 3 } else { s + t + full(du + dv) };
                1.0 - hidden as f32 / 3.0
            })
        };
        let (rows, cells) = (model.size[across], model.size[along]);
        let mut found = vec![None; (rows * cells) as usize];
        for layer in 0..model.size[axis] {
            let at = |row: i32, i: i32| {
                let mut p = IVec3::ZERO;
                p[axis] = layer;
                p[across] = row;
                p[along] = i;
                p
            };
            for row in 0..rows {
                for i in 0..cells {
                    found[(row * cells + i) as usize] = face(at(row, i)).map(|mat| (mat, open(at(row, i))));
                }
            }
            for row in 0..rows {
                let mut i = 0;
                while i < cells {
                    let Some((mat, light)) = found[(row * cells + i) as usize] else {
                        i += 1;
                        continue;
                    };
                    let p = at(row, i);
                    let tone = hash(p.x + salt, p.y, p.z);
                    let longest = match strokes {
                        _ if thin => 16,
                        Strokes::Short => 1 + (tone * STRIP as f32) as i32,
                        Strokes::Long => 2 + (tone * STRIP as f32 * 3.0) as i32,
                        Strokes::None => cells,
                    };
                    let flat = light == [1.0; 4];
                    let mut end = i + 1;
                    while flat && end < (i + longest).min(cells) && found[(row * cells + end) as usize] == Some((mat, light)) {
                        end += 1;
                    }
                    // Shadows have no strokes, so whole rows join as well.
                    let mut deep = 1;
                    while strokes == Strokes::None && row + deep < rows && (i..end).all(|i| found[((row + deep) * cells + i) as usize].is_some()) {
                        (i..end).for_each(|i| found[((row + deep) * cells + i) as usize] = None);
                        deep += 1;
                    }
                    let mut size = IVec3::ONE;
                    size[along] = end - i;
                    size[across] = deep;
                    let mut k = 0;
                    let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| {
                        let local = (p + n.max(IVec3::ZERO) + (u * a + v * b) * size).as_vec3();
                        let bend = if part.rooted { (local.y / height).powi(2) } else { 1.0 };
                        k += 1;
                        Corner { at: part.transform.transform_point3(local), open: light[k - 1], sway: part.sway * bend }
                    });
                    self.quad(corners, normal, mat, hash(p.z, p.x + salt, p.y));
                    i = end;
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
        let mut walls = vec![Wall::Earth; heights.len()];
        for k in -1..=cells {
            for i in -1..=cells {
                let c = centre(i, k);
                let (height, mat, wall) = terrain.column(c.x, c.y, rise);
                walls[at(i, k)] = wall;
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
                    if walls[at(i, k)] == Wall::Stone {
                        // All stone, in tall blocks, pale under each terrace.
                        let foot = centre(i, k) + n.as_vec2() * step * 0.4;
                        let mut top = h;
                        while top > low + 0.01 {
                            let layer = (top / 1.5).ceil() as i32 - 1;
                            let bottom = (layer as f32 * 1.5).max(low);
                            let dark = hash((foot.x * 0.8).floor() as i32, layer, (foot.y * 0.8).floor() as i32) > 0.68;
                            wall(top, bottom, if dark { Mat::RockDark } else { Mat::Rock } as u8);
                            top = bottom;
                        }
                        continue;
                    }
                    if walls[at(i, k)] == Wall::Crag {
                        // A lip of moss that drips, then flutes of rock that run up the whole face.
                        let foot = centre(i, k) + n.as_vec2() * step * 0.4;
                        let flute = (foot.x * 0.45).floor() as i32 * 31 + (foot.y * 0.45).floor() as i32;
                        let drip = (h - 0.4 - hash(flute, 1, (foot.x * 1.3 + foot.y) as i32) * 1.8).max(low);
                        wall(h, drip, mats[at(i, k)]);
                        // Blocks start at whole quarters of a metre, which are exact: the loop always goes down.
                        let shift = (hash(flute, 2, 0) * 24.0).floor() * 0.25;
                        let mut top = drip;
                        while top > low + 0.01 {
                            let layer = ((top - shift) / 6.0).ceil() as i32 - 1;
                            let bottom = (layer as f32 * 6.0 + shift).max(low);
                            let tone = hash(flute, layer, 7);
                            let mat = match () {
                                _ if tone > 0.9 => Mat::LeafDark,
                                _ if tone > 0.58 => Mat::RockDark,
                                _ => Mat::Rock,
                            };
                            wall(top, bottom, mat as u8);
                            top = bottom;
                        }
                        continue;
                    }
                    // A pool has banks of sand.
                    wall(h, lip, if mats[at(i, k)] == Mat::Water as u8 { Mat::Path as u8 } else { mats[at(i, k)] });
                    if walls[at(i, k)] == Wall::Strata {
                        // Layers of rock, at the same heights all over the canyon.
                        let foot = centre(i, k);
                        let mut top = lip;
                        while top > low + 0.01 {
                            let (bottom, mat) = stratum(top, foot);
                            let bottom = bottom.max(low);
                            wall(top, bottom, mat as u8);
                            top = bottom;
                        }
                    } else if lip - low > CLIFF {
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
                // Before the sea opens, low ground is land like the rest: no clouds lie on it.
                if shape.clouds < 0.5 || shape.height > CLOUD_LEVEL + 3.0 || shape.clouds < 0.85 && shape.height > 0.0 {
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

    /// Half the size, and only the graphics card keeps it. For the land, of which there is a lot.
    pub fn packed(self) -> Mesh {
        let byte = |value: f32, most: f32| (value * most).round() as i32 as u32 & 255;
        let faces: Vec<[u32; 2]> = (0..self.positions.len())
            .map(|i| {
                let [x, y, z] = self.normals[i].map(|n| byte(n, 127.0));
                let ([mat, open], [tone, sway]) = (self.surface[i], self.motion[i]);
                // The last tone tells the shader to pick one per ground voxel.
                let tone = if tone < 0.0 { 255 } else { byte(tone, 254.0) };
                [x | y << 8 | z << 16, mat as u32 | byte(open, 255.0) << 8 | tone << 16 | byte(sway * 4.0, 255.0) << 24]
            })
            .collect();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(FACE, VertexAttributeValues::Uint32x2(faces))
            .with_inserted_indices(Indices::U32(self.indices));
        mesh.compress_indices();
        mesh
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

/// A part, ready to be asked what is inside it.
struct Around<'a> {
    part: &'a Part,
    into: Affine3A,
    min: Vec3,
    max: Vec3,
}

impl<'a> Around<'a> {
    fn of(part: &'a Part) -> Self {
        let size = part.model.size.as_vec3();
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| part.transform.transform_point3(size * Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32)));
        let (min, max) = corners.iter().fold((Vec3::MAX, Vec3::MIN), |(min, max), corner| (min.min(*corner), max.max(*corner)));
        Self { part, into: part.transform.inverse(), min, max }
    }

    fn touches(&self, other: &Around) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    fn holds(&self, at: Vec3) -> bool {
        at.cmpge(self.min).all() && at.cmple(self.max).all() && self.part.model.get(self.into.transform_point3(at).floor().as_ivec3()) != 0
    }
}

/// A shape that stands still, with nothing drawn that nobody can see.
pub fn standing(assembly: &Assembly, strokes: Strokes) -> MeshBuilder {
    let mut builder = MeshBuilder::default();
    builder.standing(assembly, strokes);
    builder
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
    fn nothing_that_can_be_seen_is_left_out() {
        let block = |size: i32, at: Vec3| {
            let model = VoxelModel::from_fn(IVec3::splat(size), |_| Some(Mat::Rock));
            Part::new(model, Vec3::ZERO, at, Quat::IDENTITY, 0.5)
        };
        // Alone, both ways of joining faces give the same area.
        let one = Assembly { parts: vec![block(4, Vec3::ZERO)] };
        let area = |builder: &MeshBuilder| -> f32 {
            let at = |i: u32| Vec3::from(builder.positions[i as usize]);
            builder.indices.chunks(3).map(|t| (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length() / 2.0).sum()
        };
        for strokes in [Strokes::Short, Strokes::Long, Strokes::None] {
            let builder = standing(&one, strokes);
            faces_match_normals(&builder);
            assert!((area(&builder) - 24.0).abs() < 1e-3);
        }
        assert_eq!(standing(&one, Strokes::None).indices.len(), 36);
        // A small block inside of it is not drawn, one that comes out is, and what it covers is not.
        let inside = Assembly { parts: vec![block(4, Vec3::ZERO), block(1, Vec3::splat(0.75))] };
        assert!((area(&standing(&inside, Strokes::Short)) - 24.0).abs() < 1e-3);
        let out = Assembly { parts: vec![block(4, Vec3::ZERO), block(2, Vec3::new(1.5, 0.75, 0.75))] };
        assert!((area(&standing(&out, Strokes::Short)) - 26.75).abs() < 1e-3);
    }

    #[test]
    fn ground_faces_outwards() {
        let mut builder = MeshBuilder::default();
        builder.ground(&Terrain { seed: 7 }, Vec2::new(-8.0, -24.0), 64, 0.25);
        faces_match_normals(&builder);
    }
}
