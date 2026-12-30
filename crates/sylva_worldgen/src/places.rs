//! The great places: one in each region of some characters, but not in the first. A place is a
//! list of solid blocks in a frame of its own, turned towards the road it is seen from. What is
//! stood on and what is drawn both come from that list (`Great::columns`, `Great::assembly`), so
//! they cannot disagree.
//!
//! A place is laid last, over what the region already had: nothing there changes place or number.
//! Its own enemies come after those of the region (see `Site::lay_great`).

use crate::character::Character;
use crate::drafts::Draft;
use crate::noise::{Rng, hash};
use crate::temple::{self, Hall};
use crate::site::{Dweller, Site, Walked};
use crate::terrain::{Biome, CENTRE, HOME, RegionId, Terrain, WATER_LEVEL, stratum};
use crate::world::HEADROOM;
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::RANGE;
use glam::{IVec3, Quat, Vec2, Vec3, Vec3Swizzles, ivec2, vec2, vec3};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Mutex, OnceLock},
};

macro_rules! great_places {
    ($($kind:ident => $module:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum GreatKind {
            $($kind),+
        }

        impl GreatKind {
            pub const ALL: &[Self] = &[$(Self::$kind),+];

            pub fn design(self) -> &'static Design {
                match self {
                    $(Self::$kind => &crate::$module::DESIGN),+
                }
            }
        }
    };
}

// Every great place there is, and the file that says its plan.
great_places!(Fort => fort, Temple => temple, Nest => nest, Mine => mine, Bridge => bridge, Mushroom => mushroom);

/// Where an enemy of a place stands, in its frame, and who it is if not any of the region.
pub(crate) type Post = (Vec2, Option<Dweller>);

/// All that makes one great place unlike another, but for the rules of its own.
pub struct Design {
    /// The character of the regions that have one.
    pub character: Character,
    pub name: &'static str,
    /// What `--try` and the views of `--capture` call it.
    pub short: &'static str,
    /// What is said on coming into it, and again once it is won.
    pub says: [&'static str; 2],
    /// Its sign on the map, row by row from the top: `#` in the first colour, `o` in the second.
    pub sign: [&'static str; 9],
    pub inks: [Mat; 2],
    /// How far around its ground nothing grows.
    pub clearing: f32,
    /// How much the ground it takes may rise and fall.
    pub rugged: f32,
    /// Height that must be in sight of the road at `seen_from`, if the land could hide it.
    pub crown: Option<f32>,
    /// Half the size of the ground it takes, and without its outer stairs.
    pub(crate) room: fn(u32) -> (Vec2, Vec2),
    /// Whether it is only turned by quarters.
    pub(crate) quarters: bool,
    /// Puts up its blocks, ways and keep, once `at` and `low` are known.
    pub(crate) raise: fn(&Terrain, &mut Great),
    /// Where its enemies stand, one list for each group.
    pub(crate) posts: fn(&Great, &mut Rng) -> Vec<Vec<Post>>,
    /// Who keeps it, if somebody does. One walks to the keeper by both ways.
    pub keeper: Option<Dweller>,
    /// The floors its groups of enemies stand on, one for each, over its ground. Where there are
    /// none, they stand on the top of whatever is there.
    pub levels: &'static [f32],
    /// Its walls give no hold higher than this over its ground, nor does a balcony.
    pub sheer: Option<f32>,
    /// Its hidden way ends in a drop: it is not walked, and whoever tries it is not stopped by it.
    pub drops: bool,
    /// For a place that spans nothing: what bears it, in place of the ground. Says the foot of
    /// what goes down from it and the height everything is measured from.
    pub(crate) over: Option<fn(&Terrain, &Great, RegionId) -> Option<(f32, f32)>>,
    /// Its way has gaps to jump or glide over: only its start is walked when it is laid.
    pub gaps: bool,
    /// How far along the road it is first looked at, in the view `road`.
    pub seen_from: f32,
    /// Height of what tells the way in, if some road in front of it must show it (`shows_mouth`).
    pub mouth: Option<f32>,
    /// The views of `--capture`: name, pitch and how far the camera hangs.
    pub views: &'static [(&'static str, f32, f32)],
    /// Where a view of its own stands and what it looks at. `road`, `gate`, `night`, `hidden` and
    /// `high` are known to all places.
    pub spot: fn(&Great, &str) -> Option<(Vec3, Vec3)>,
}

impl GreatKind {
    pub fn of(character: Character) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.design().character == character)
    }

    pub fn name(self) -> &'static str {
        self.design().name
    }
}

/// What a block is made of, which is only how it is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// Courses of the canyon's striped rock, with a walkable top of pale stone.
    Wall,
    /// Rough rock: talus, rubble, the screen before the hidden way.
    Rock,
    /// The mesa a place stands on where the ground is uneven: sand on top, striped rock below.
    Court,
    /// One step of a stair.
    Step,
    /// A tooth of a parapet, or a broken pillar.
    Tooth,
    /// Beams over a way in.
    Wood,
    /// A banner. Drawn, never stood on.
    Banner,
    /// The pole that carries it, drawn only.
    Pole,
    /// The pale stone of a great bridge in courses and bands, the flags of its deck, its roofs of
    /// tiles and the banded rock that carries a tower.
    Span,
    Paved,
    Tile,
    Crag,
    /// Gold of bells and finials, the stumps of a parapet and fallen stones, drawn only.
    Gilt,
    Baluster,
    Chip,
    /// Courses of pale garden stone, marked where the water stood.
    Garden,
    /// The stone above a round opening.
    Arch,
    /// A walk of flat stones at the water.
    Walk,
    /// A garden laid high, with moss on it.
    Terrace,
    /// The thin floor that juts over the water.
    Balcony,
    /// The post a wheel is turned on.
    Post,
    /// The light in a stone lantern, drawn only.
    Lamp,
    /// The ring of another stone round a gate, on the face of its wall, drawn only.
    Ring,
    /// The great ring of stone behind a balcony.
    Moon,
    /// An old pillar.
    Pillar,
    /// What is left of a roof.
    Roof,
    /// The crown of a small tree, drawn only.
    Leaf,
    /// Woven branches, the straw bedding they hold, and twigs, straw and fluff that are drawn
    /// only.
    Weave,
    Bedding,
    Twig,
    Straw,
    Fluff,
    /// An egg, which is cover.
    Egg,
    /// A giant root, and one that is walked up.
    Root,
    Ramp,
    /// The rock of a mine, striped outside and dim within.
    Lode,
    /// Broken stone thrown out of a mine, paler than the cliffs.
    Spoil,
    /// Timber overhead, the sleepers, rails and iron of a mine, and a glint of ore: drawn only
    /// but for the iron and the stone in a cart.
    Beam,
    Track,
    Rail,
    Iron,
    Ore,
    Glint,
    /// The giant mushroom: its stem, its cap, the floor inside it, the shelves of fungus, the soft
    /// caps (drawn by the client, which squashes them), the small caps of the hidden way and their
    /// stalks, and the drops of light that hang from its rim.
    Stipe,
    Crown,
    Mould,
    Shelving,
    Soft,
    Bonnet,
    Stalk,
    Drip,
    Drop,
    /// Little brackets and small glowing caps on the inside of the stem, drawn only.
    Bracket,
    Glowcap,
}

/// A cap that throws up whoever lands on it: the top of its middle, its radius, and the spot on the
/// next floor that a push of the stick comes down on.
#[derive(Clone, Copy, Debug)]
pub struct Soft {
    pub at: Vec3,
    pub radius: f32,
    pub to: Vec3,
}

/// A box, or an upright round, from `bottom` to `top`, in the frame of its place.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub min: Vec2,
    pub max: Vec2,
    pub bottom: f32,
    pub top: f32,
    pub round: bool,
    pub stuff: Stuff,
}

impl Block {
    pub fn holds(&self, q: Vec2) -> bool {
        if q.x < self.min.x || q.y < self.min.y || q.x >= self.max.x || q.y >= self.max.y {
            return false;
        }
        !self.round || {
            let half = (self.max - self.min) / 2.0;
            ((q - self.min - half) / half).length_squared() < 1.0
        }
    }

    pub fn solid(&self) -> bool {
        !matches!(self.stuff, Stuff::Banner | Stuff::Pole | Stuff::Gilt | Stuff::Baluster | Stuff::Chip | Stuff::Lamp | Stuff::Leaf | Stuff::Ring | Stuff::Twig | Stuff::Straw | Stuff::Fluff | Stuff::Beam | Stuff::Track | Stuff::Rail | Stuff::Glint | Stuff::Drip | Stuff::Drop | Stuff::Bracket | Stuff::Glowcap)
    }
}

/// Which way the enemies of a place stand, and where the keeper waits.
#[derive(Clone, Debug)]
pub struct Great {
    pub kind: GreatKind,
    /// Its middle. `y` is the height everything is measured from: the highest ground under it.
    pub at: Vec3,
    /// Local -v (the way in) looks this way.
    pub yaw: f32,
    /// Half its size across and in depth, towers, talus and outer stairs included, and the same
    /// without the stairs: that is the ground it asks for.
    pub half: Vec2,
    pub core: Vec2,
    /// The lowest ground under it.
    pub low: f32,
    pub seed: u32,
    pub blocks: Vec<Block>,
    /// The ways in, from outside to where the keeper stands: the gate, then the hidden one.
    pub way: Vec<Vec3>,
    pub hidden: Vec<Vec3>,
    /// Where the keeper waits.
    pub keep: Vec3,
    /// Where the enemies of the place are among those of the region: after all the others.
    pub garrison: Range<usize>,
    /// The halls of water of a temple, in order.
    pub halls: Vec<Hall>,
    /// Whether it stands in the red canyon, whose walls and rock are striped.
    pub striped: bool,
    /// What a mass of rock is hollow with: corners, floor and ceiling in the world.
    pub hollow: Vec<(Vec2, Vec2, f32, f32)>,
    /// Where the lamps of a mine hang.
    pub lamps: Vec<Vec3>,
    /// Columns of rising air of its own, which come after those of the region.
    pub drafts: Vec<Draft>,
    /// The soft caps of the giant mushroom.
    pub softs: Vec<Soft>,
}

impl Great {
    /// Whether this lair is of a place that stands over gaps: its enemies are over the void, and
    /// are reached by jumping.
    pub fn aloft(&self, lair: usize) -> bool {
        self.kind.design().gaps && self.garrison.contains(&lair)
    }

    /// The ground it asks for, with nothing on it yet.
    fn plan(kind: GreatKind, seed: u32, middle: Vec2, yaw: f32) -> Self {
        let design = kind.design();
        let quarter = std::f32::consts::FRAC_PI_2;
        let (half, core) = (design.room)(seed);
        Great {
            kind,
            at: vec3(middle.x, 0.0, middle.y),
            yaw: if design.quarters { (yaw / quarter).round() * quarter } else { yaw },
            half,
            core,
            low: 0.0,
            seed,
            blocks: Vec::new(),
            way: Vec::new(),
            hidden: Vec::new(),
            keep: Vec3::ZERO,
            garrison: 0..0,
            halls: Vec::new(),
            striped: false,
            hollow: Vec::new(),
            lamps: Vec::new(),
            drafts: Vec::new(),
            softs: Vec::new(),
        }
    }

    /// A point of the world in its frame: across, and from the way in to the back.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        let gap = p - self.at.xz();
        vec2(gap.x * cos - gap.y * sin, gap.x * sin + gap.y * cos)
    }

    pub fn world(&self, q: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        self.at.xz() + vec2(q.x * cos + q.y * sin, -q.x * sin + q.y * cos)
    }

    /// Whether the way in shows from this point of a road: in front of it, and no land between.
    pub fn shows_mouth(&self, terrain: &Terrain, from: Vec2, high: f32) -> bool {
        let mouth = self.world(Vec2::new(0.0, -16.0));
        let front = (self.world(Vec2::new(0.0, -10.0)) - self.at.xz()).normalize_or_zero();
        let far = from.distance(mouth);
        if !(20.0..80.0).contains(&far) || (from - mouth).normalize_or_zero().dot(front) < 0.7 {
            return false;
        }
        let (eye, head) = (terrain.surface(from.x, from.y) + 2.5, self.at.y + high);
        (1..(far / 3.0) as i32).all(|i| {
            let share = i as f32 * 3.0 / far;
            let p = from.lerp(mouth, share);
            terrain.surface(p.x, p.y) < eye + (head - eye) * share
        })
    }

    /// Whether this point is within `margin` of the ground it takes.
    pub fn covers(&self, p: Vec2, margin: f32) -> bool {
        let q = self.local(p).abs();
        q.x < self.half.x + margin && q.y < self.half.y + margin
    }

    /// Whether nothing grows at a point, for this place.
    pub fn clears(&self, p: Vec2) -> bool {
        self.covers(p, self.kind.design().clearing)
    }

    /// Whether a point is within so many metres of the ground it takes or of one of its ways in,
    /// which both begin outside it.
    pub fn comes_within(&self, p: Vec2, margin: f32) -> bool {
        let off = |a: Vec2, b: Vec2| {
            let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a.lerp(b, along))
        };
        self.covers(p, margin) || [&self.way, &self.hidden].iter().any(|line| line.windows(2).any(|pair| off(pair[0].xz(), pair[1].xz()) < margin))
    }

    /// The solid blocks over a point, bottom and top.
    pub fn columns(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        let p = vec2(x, z);
        let q = self.local(p);
        let near = q.x.abs() <= self.half.x && q.y.abs() <= self.half.y;
        self.blocks.iter().filter(move |block| near && block.solid() && block.holds(q)).map(|block| (block.bottom, block.top))
    }

    /// What offers no hold at a point (`World::sheer`).
    pub(crate) fn sheer(&self, p: Vec2) -> bool {
        let Some(over) = self.kind.design().sheer else { return false };
        let q = self.local(p);
        self.blocks.iter().any(|block| block.solid() && block.holds(q) && (block.stuff == Stuff::Balcony || block.top > self.at.y + over))
    }

    /// The highest solid top over a point of its frame.
    pub fn top_at(&self, q: Vec2) -> Option<f32> {
        self.blocks.iter().filter(|block| block.solid() && block.holds(q)).map(|block| block.top).max_by(f32::total_cmp)
    }

    /// Whether anything solid is within this of a point of the world.
    pub fn crowds(&self, p: Vec2, room: f32) -> bool {
        let q = self.local(p);
        // The head of a great mushroom is far over whatever stands on the ground.
        let stands = |q: Vec2| self.blocks.iter().any(|block| block.solid() && block.stuff != Stuff::Crown && block.holds(q));
        [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().any(|way| stands(q + way * room))
    }

    /// Whether a body gets from point to point in straight lines: no step too high, nothing low
    /// overhead and never a drop. The ways in are tried before a place is kept.
    fn walks(&self, terrain: &Terrain, points: &[Vec3]) -> bool {
        let floor = |p: Vec2, feet: f32| {
            [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().fold(f32::MIN, |most, way| {
                let q = p + way * 0.25;
                let ground = terrain.surface(q.x, q.y);
                self.columns(q.x, q.y).filter(|(bottom, _)| feet + HEADROOM > *bottom).fold(most.max(ground), |most, (_, top)| most.max(top))
            })
        };
        let Some(first) = points.first() else { return false };
        let mut feet = floor(first.xz(), first.y);
        points.windows(2).all(|pair| {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            let count = (a.distance(b) / 0.2).ceil() as i32;
            (1..=count).all(|i| {
                let p = a.lerp(b, i as f32 / count as f32);
                let next = floor(p, feet);
                let fits = next - feet <= 0.55 && feet - next <= 1.0 && self.columns(p.x, p.y).all(|(bottom, _)| bottom <= next || bottom >= next + HEADROOM);
                feet = next;
                fits
            })
        })
    }

    /// Its shape in voxels of this many metres, standing in the world.
    pub fn assembly(&self, voxel: f32) -> Assembly {
        let half = self.half;
        let side = (half * 2.0 / voxel).ceil().as_ivec2();
        let floor = self.low - 1.0;
        let high = self.blocks.iter().map(|block| block.top).fold(floor, f32::max);
        let tall = ((high - floor) / voxel).ceil() as i32;
        // For each column, the blocks that cover it.
        let columns: Vec<Vec<usize>> = (0..side.x * side.y)
            .map(|i| {
                let q = -half + (vec2((i % side.x) as f32, (i / side.x) as f32) + 0.5) * voxel;
                (0..self.blocks.len()).filter(|&b| self.blocks[b].stuff != Stuff::Soft && self.blocks[b].holds(q)).collect()
            })
            .collect();
        let salt = self.seed as i32;
        let model = VoxelModel::from_fn(IVec3::new(side.x, tall, side.y), |p| {
            let y = floor + (p.y as f32 + 0.5) * voxel;
            let column = &columns[(p.z * side.x + p.x) as usize];
            // The last block laid over this place gives its colour.
            let block = column.iter().rev().map(|&b| &self.blocks[b]).find(|block| y > block.bottom && y < block.top)?;
            let q = -half + (vec2(p.x as f32, p.z as f32) + 0.5) * voxel;
            Some(self.paint(block, q, y, voxel, salt))
        });
        let corner = vec3(-half.x, floor, -half.y);
        let mut out = Assembly::default();
        out.push(Part::new(model, -vec3(corner.x, 0.0, corner.z) / voxel, vec3(self.at.x, floor, self.at.z), Quat::from_rotation_y(self.yaw), voxel));
        out
    }

    /// The face of rock at this height: the courses of the canyon where it stands, else plain stone.
    fn layer(&self, y: f32, world: Vec2, speck: f32) -> Mat {
        match () {
            _ if self.striped => stratum(y, world).1,
            _ if speck > 0.7 => Mat::RockDark,
            _ => Mat::Rock,
        }
    }

    /// Whether this point of a floor inside the rock is within a step of where the rock rises.
    fn by_a_wall(&self, q: Vec2, floor: f32) -> bool {
        [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().any(|way| {
            let p = q + *way * 0.7;
            !self.hollow.iter().any(|(min, max, level, _)| p.cmpge(*min).all() && p.cmplt(*max).all() && (floor - level).abs() < 0.8)
        })
    }

    fn paint(&self, block: &Block, q: Vec2, y: f32, voxel: f32, salt: i32) -> Mat {
        let world = self.world(q);
        let top = y + voxel > block.top;
        let speck = |scale: f32, salt: i32| hash((q.x * scale).floor() as i32, salt + (y * scale).floor() as i32, (q.y * scale).floor() as i32);
        match block.stuff {
            // Great courses of stone, their joints in shadow, striped as the cliffs are.
            Stuff::Wall | Stuff::Tooth => {
                if top && block.stuff == Stuff::Wall {
                    return if speck(1.1, salt + 3) > 0.82 { Mat::Ochre } else { Mat::Path };
                }
                let course = (y / 0.75).floor();
                let along = q.x + q.y + course * 0.9;
                let joint = (y / 0.75).fract() < 0.3 * voxel / 0.25 || (along / 1.6).rem_euclid(1.0) < 0.12 * voxel / 0.25;
                let lip = y + 0.5 > block.top;
                match () {
                    _ if block.stuff == Stuff::Tooth && top => Mat::Path,
                    _ if joint => Mat::RockDark,
                    _ if lip => Mat::Ochre,
                    _ if speck(0.55, salt + 5) > 0.93 => Mat::Earth,
                    _ => self.layer(y, world, speck(0.4, salt + 41)),
                }
            }
            Stuff::Court => match () {
                _ if top && speck(0.45, salt + 17) > 0.8 => Mat::MossDark,
                _ if top && speck(0.9, salt + 19) > 0.78 => Mat::Path,
                _ if top => Mat::Moss,
                _ => self.layer(y, world, speck(0.4, salt + 43)),
            },
            Stuff::Rock => match () {
                _ if top && speck(0.9, salt + 7) > 0.75 => Mat::MossDark,
                _ if speck(0.8, salt + 9) > 0.62 => Mat::RockDark,
                _ => self.layer(y, world, speck(0.4, salt + 45)),
            },
            Stuff::Step => {
                if top && self.kind == GreatKind::Mine { Mat::MossDark } else if top { Mat::Path } else if speck(0.9, salt + 11) > 0.7 { Mat::RockDark } else { Mat::Rock }
            }
            Stuff::Wood => {
                if speck(2.0, salt + 13) > 0.72 { Mat::BarkDark } else { Mat::Bark }
            }
            Stuff::Banner => {
                if y - block.bottom < 0.4 + speck(3.0, salt + 15) * 0.6 { Mat::Ochre } else { Mat::CinnabarDark }
            }
            Stuff::Pole => Mat::BarkDark,
            // Long blocks of pale stone, a darker band every few courses, moss where it is damp.
            Stuff::Span | Stuff::Baluster | Stuff::Chip => {
                let course = (y / 0.75).floor();
                let joint = (y / 0.75).rem_euclid(1.0) < 0.3 * voxel / 0.25 || ((q.x + q.y + course * 0.9) / 1.75).rem_euclid(1.0) < 0.12 * voxel / 0.25;
                match () {
                    _ if top && speck(0.9, salt + 87) > 0.82 => Mat::MossDark,
                    _ if top => Mat::Rock,
                    _ if (course as i32).rem_euclid(5) == 0 => Mat::RockDark,
                    _ if joint => Mat::RockDark,
                    _ if speck(0.45, salt + 89) > 0.93 => Mat::MossDark,
                    _ if speck(0.7, salt + 91) > 0.9 => Mat::Path,
                    _ => Mat::Rock,
                }
            }
            // Flags, worn, with moss in the joints and a kerb of paler stone at the edges.
            Stuff::Paved => {
                let row = (q.y / 1.25).floor();
                let joint = (q.y / 1.25).rem_euclid(1.0) < 0.14 * voxel / 0.25 || ((q.x + row * 0.8) / 1.5).rem_euclid(1.0) < 0.12 * voxel / 0.25;
                match () {
                    _ if top && speck(0.55, salt + 93) > 0.93 => Mat::MossDark,
                    _ if top && joint => Mat::RockDark,
                    _ if top && speck(0.5, salt + 95) > 0.62 => Mat::Rock,
                    _ if top => Mat::Path,
                    _ if (y / 0.5).rem_euclid(2.0) < 1.0 && speck(0.8, salt + 97) > 0.55 => Mat::RockDark,
                    _ => Mat::Rock,
                }
            }
            Stuff::Tile => {
                let row = ((q.x + q.y) / 0.5).floor();
                match () {
                    _ if top && row.rem_euclid(2.0) == 0.0 => Mat::LeafMid,
                    _ if top && speck(1.1, salt + 99) > 0.8 => Mat::LeafLight,
                    _ if top => Mat::LeafDark,
                    _ => Mat::LeafDark,
                }
            }
            // Banded as the rock of the isles is.
            Stuff::Crag => match () {
                _ if top && speck(0.45, salt + 101) > 0.72 => Mat::MossDark,
                _ if top => Mat::Moss,
                _ if block.top - y < 1.2 && speck(0.9, salt + 103) > 0.5 => Mat::MossDark,
                _ if ((y - self.at.y) * 0.45).floor().rem_euclid(4.0) == 1.0 => Mat::Path,
                _ if speck(0.5, salt + 105) > 0.62 => Mat::RockDark,
                _ => Mat::Rock,
            },
            Stuff::Gilt => if speck(2.0, salt + 107) > 0.7 { Mat::Path } else { Mat::Ochre },
            Stuff::Garden | Stuff::Arch | Stuff::Balcony => {
                let over = y - self.at.y;
                let course = (over / 1.5).floor();
                let along = q.x + q.y + course * 1.1;
                let joint = (over / 1.5).rem_euclid(1.0) < 0.17 * voxel / 0.25 || (along / 2.0).rem_euclid(1.0) < 0.1 * voxel / 0.25;
                // Where the water stands when it is low, and when it is high: a dark band the
                // water left on the walls of the halls, pale along its head.
                let inside = self.halls.iter().any(|hall| q.cmpgt(hall.min - 0.3).all() && q.cmplt(hall.max + 0.3).all());
                let band = |from: f32, to: f32| inside && (from..to).contains(&over);
                let line = |level: f32| band(level, level + 0.3);
                match () {
                    _ if line(temple::LOW) || line(temple::HIGH) => Mat::LeafDark,
                    _ if band(temple::LOW + 0.3, temple::LOW + 0.55) || band(temple::HIGH + 0.3, temple::HIGH + 0.55) => Mat::Path,
                    _ if top && speck(0.7, salt + 21) > 0.7 => Mat::Moss,
                    _ if top => Mat::Path,
                    _ if joint => Mat::RockDark,
                    _ if over < temple::HIGH && speck(1.3, salt + 23) > 0.8 => Mat::MossDark,
                    _ if speck(0.6, salt + 25) > 0.9 => Mat::Path,
                    _ => Mat::Rock,
                }
            }
            Stuff::Walk => {
                let slab = q.floor();
                match () {
                    _ if top && (q.x - slab.x < voxel || q.y - slab.y < voxel) => Mat::RockDark,
                    _ if top => Mat::Path,
                    _ if speck(0.8, salt + 27) > 0.6 => Mat::MossDark,
                    _ => Mat::Rock,
                }
            }
            Stuff::Terrace => match () {
                _ if top && speck(0.5, salt + 29) > 0.82 => Mat::Path,
                _ if top && speck(0.9, salt + 31) > 0.8 => Mat::MossDark,
                _ if top => Mat::Moss,
                _ if y + 0.5 > block.top => Mat::Path,
                _ if y.rem_euclid(1.0) < 0.25 => Mat::RockDark,
                _ => Mat::Rock,
            },
            Stuff::Post => if ((y - self.at.y) / 0.5).rem_euclid(2.0) < 1.0 { Mat::RockDark } else { Mat::Rock },
            Stuff::Lamp => Mat::Glow,
            // Carved stones laid round, gold where the light catches them.
            Stuff::Ring | Stuff::Moon => match () {
                _ if (q.x / 1.0).rem_euclid(1.0) < 0.2 && ((y - self.at.y) / 1.0).rem_euclid(1.0) < 0.5 => Mat::RockDark,
                _ if speck(1.6, salt + 35) > 0.82 => Mat::Path,
                _ => Mat::Ochre,
            },
            Stuff::Pillar => match () {
                _ if ((y - self.at.y) / 1.5).rem_euclid(1.0) < 0.17 => Mat::RockDark,
                _ if y - self.at.y < temple::UPPER + 1.5 && speck(1.3, salt + 37) > 0.7 => Mat::MossDark,
                _ => Mat::Rock,
            },
            Stuff::Roof => if y + voxel > block.top && speck(0.9, salt + 39) > 0.6 { Mat::MossDark } else if y + voxel > block.top { Mat::Path } else { Mat::RockDark },
            Stuff::Weave => {
                // Strands that cross: one way round, then the other.
                let arc = q.x.atan2(q.y) * 9.0;
                let strand = |way: f32| ((arc + way * (y - self.at.y) * 2.6) / 1.5).rem_euclid(1.0);
                let over = ((arc / 1.5).floor() + ((y - self.at.y) / 0.6).floor()).rem_euclid(2.0) < 1.0;
                let here = strand(if over { 1.0 } else { -1.0 });
                match () {
                    _ if here < 0.14 => Mat::BarkDark,
                    _ if here < 0.45 => Mat::Bark,
                    _ if speck(1.8, salt + 47) > 0.8 => Mat::Ochre,
                    _ if here < 0.75 => Mat::Bark,
                    _ => Mat::Earth,
                }
            }
            Stuff::Bedding => match () {
                _ if !top && y.rem_euclid(0.5) < 0.25 => Mat::Bark,
                _ if speck(2.2, salt + 49) > 0.66 => Mat::Path,
                _ if speck(1.3, salt + 51) > 0.7 => Mat::Ochre,
                _ => Mat::Earth,
            },
            Stuff::Twig => if speck(1.0, salt + 53) > 0.6 { Mat::BarkDark } else { Mat::Bark },
            Stuff::Straw => if speck(1.6, salt + 55) > 0.5 { Mat::Ochre } else { Mat::Path },
            Stuff::Fluff => Mat::Flower,
            Stuff::Egg => match () {
                _ if speck(2.4, salt + 57) > 0.86 => Mat::Path,
                _ => Mat::Flower,
            },
            Stuff::Root | Stuff::Ramp => {
                let grain = ((q.x * 0.8 + q.y * 0.5 + y * 0.35).sin() * 2.0 + q.x * 2.3 + q.y * 1.7).rem_euclid(1.0);
                match () {
                    _ if top && block.stuff == Stuff::Ramp && speck(0.9, salt + 59) > 0.66 => Mat::Path,
                    _ if top && speck(0.45, salt + 61) > 0.55 => Mat::Moss,
                    _ if top && speck(0.9, salt + 63) > 0.6 => Mat::MossDark,
                    _ if grain < 0.22 => Mat::BarkDark,
                    _ if speck(0.5, salt + 65) > 0.92 => Mat::MossDark,
                    _ => Mat::Bark,
                }
            }
            Stuff::Lode => {
                // Within a hand of a hall or gallery, it is the inside of the rock.
                let within = self.hollow.iter().any(|(min, max, floor, ceiling)| q.cmpgt(*min - 0.35).all() && q.cmplt(*max + 0.35).all() && y > floor - 0.35 && y < ceiling + 0.35);
                let layer = self.layer(y, world, speck(0.4, salt + 67));
                let floor = within && top && self.hollow.iter().any(|(min, max, floor, _)| q.cmpge(*min).all() && q.cmplt(*max).all() && (block.top - floor).abs() < 0.2);
                match () {
                    // One calm colour of trodden earth under foot, darker along the walls.
                    _ if floor && self.by_a_wall(q, block.top) => Mat::Earth,
                    _ if floor => Mat::MossDark,
                    // The stripes go on inside, softly.
                    _ if within => match layer {
                        Mat::Ochre | Mat::Path => Mat::Earth,
                        _ => Mat::RockDark,
                    },
                    _ if top && speck(0.5, salt + 75) > 0.6 => Mat::MossDark,
                    _ if top => Mat::Moss,
                    _ if speck(0.5, salt + 77) > 0.94 => Mat::RockDark,
                    _ => layer,
                }
            }
            Stuff::Spoil => match speck(1.8, salt + 87) {
                n if n > 0.7 => Mat::Ochre,
                n if n > 0.2 => Mat::Path,
                _ => Mat::Rock,
            },
            Stuff::Beam => if speck(2.0, salt + 79) > 0.7 { Mat::Bark } else { Mat::BarkDark },
            Stuff::Track => Mat::BarkDark,
            Stuff::Rail | Stuff::Iron => if speck(2.0, salt + 81) > 0.85 { Mat::Ochre } else { Mat::Ink },
            Stuff::Ore => match speck(2.2, salt + 83) {
                n if n > 0.85 => Mat::Ochre,
                n if n > 0.45 => Mat::Rock,
                _ => Mat::RockDark,
            },
            Stuff::Glint => if speck(2.0, salt + 85) > 0.5 { Mat::Ochre } else { Mat::Path },
            // Pale and fluted outside, mossed at the foot; dusk within, with seams of light.
            Stuff::Stipe => {
                let angle = q.y.atan2(q.x);
                let flute = (angle * 24.0 + (y * 0.45).sin() * 1.3).sin();
                let over = y - self.at.y;
                let within = q.length() < crate::mushroom::INNER + 0.3;
                let seam = (angle * 2.5 + (y * 0.35).sin() * 0.22).rem_euclid(1.0) < 0.016 && (y * 1.6).rem_euclid(1.0) < 0.55;
                match () {
                    _ if within && seam => Mat::Ice,
                    _ if within && flute < -0.7 => Mat::Ink,
                    _ if within && (over / 2.5).rem_euclid(1.0) < 0.1 => Mat::Rock,
                    _ if within && flute > 0.82 => Mat::BarkDark,
                    _ if within => if speck(0.45, salt + 113) > 0.8 { Mat::BarkDark } else { Mat::Earth },
                    _ if over < 2.5 && speck(0.9, salt + 115) > over * 0.35 => Mat::Moss,
                    _ if flute < -0.75 => Mat::Rock,
                    _ if flute < -0.45 => Mat::BarkDark,
                    _ if speck(0.45, salt + 117) > 0.95 => Mat::Flower,
                    _ => Mat::Bark,
                }
            }
            Stuff::Crown => {
                use crate::mushroom::{CAP, HOLE, TOP};
                let far = q.length();
                let angle = q.y.atan2(q.x);
                let under = y - voxel < block.bottom;
                let lip = q.distance(vec2(HOLE.0, HOLE.1)) - HOLE.2;
                // Pale patches strewn over the top, as on any cap, each with a ragged edge.
                let patch = (0..17).any(|i| {
                    let dice = |k: i32| hash(i, salt + k, 121);
                    let out = if i < 5 { 3.0 + dice(1) * 4.0 } else { 7.5 + dice(1) * 6.0 };
                    let at = Vec2::from_angle(i as f32 * 2.4 + dice(2)) * out;
                    let wide = 0.7 + dice(3) * 1.0;
                    let gap = q - at;
                    gap.length() < wide * (1.0 + 0.18 * (gap.y.atan2(gap.x) * 5.0 + i as f32).sin())
                });
                match () {
                    _ if under => {
                        let ray = (angle * 72.0 / std::f32::consts::TAU).rem_euclid(1.0);
                        match () {
                            _ if far > CAP - 0.5 => Mat::LeafLight,
                            _ if ray < 0.2 => Mat::Ice,
                            _ if ray < 0.55 => Mat::LeafDark,
                            _ => Mat::Flower,
                        }
                    }
                    _ if lip < 0.45 => if y + 0.5 > self.at.y + TOP { Mat::Sprout } else { Mat::LeafLight },
                    _ if far > CAP - 0.6 => Mat::LeafLight,
                    _ if top && patch => if speck(1.5, salt + 123) > 0.85 { Mat::Path } else { Mat::Flower },
                    _ if top && speck(1.4, salt + 125) > 0.965 => Mat::Sprout,
                    _ if speck(0.55, salt + 127) > 0.68 => Mat::LeafDark,
                    _ if speck(1.1, salt + 129) > 0.9 => Mat::LeafLight,
                    _ => Mat::LeafMid,
                }
            }
            Stuff::Mould => match () {
                _ if top && q.length() < crate::mushroom::INNER && speck(1.6, salt + 131) > 0.97 => Mat::Ice,
                _ if top && speck(0.45, salt + 133) > 0.6 => Mat::Path,
                _ if top && speck(0.8, salt + 135) > 0.7 => Mat::MossDark,
                _ if top => Mat::Moss,
                _ => Mat::Earth,
            },
            // Pale underfoot, in rings from the wall, with a thin lip that shines.
            Stuff::Shelving => {
                let far = q.length();
                // Its front is whichever side of the row is nearest the middle of the stem.
                let front = block.min.x.abs().min(block.max.x.abs());
                let edge = front < 4.0 && q.x.abs() - front < 0.25 && far < crate::mushroom::INNER;
                let under = y - voxel < block.bottom;
                match () {
                    _ if edge && top => Mat::Ice,
                    _ if under => if (q.y.atan2(q.x) * 9.0).rem_euclid(1.0) < 0.12 && far > 1.5 { Mat::Ice } else if (far / 0.8).rem_euclid(1.0) < 0.4 { Mat::Bark } else { Mat::BarkDark },
                    _ if top && (far / 1.1).rem_euclid(1.0) < 0.18 => Mat::Rock,
                    _ if top => if speck(0.9, salt + 137) > 0.85 { Mat::Flower } else { Mat::Path },
                    _ => if (y / 0.25).rem_euclid(2.0) < 1.0 { Mat::Ochre } else { Mat::Bark },
                }
            }
            Stuff::Bracket => match () {
                _ if y + voxel > block.top => if q.length() < crate::mushroom::INNER - 0.55 { Mat::Flower } else { Mat::Path },
                _ => Mat::LeafMid,
            },
            Stuff::Glowcap => if speck(3.0, salt + 145) > 0.7 { Mat::Flower } else if (self.seed + (q.x * 0.6).floor() as u32) % 2 == 0 { Mat::Sprout } else { Mat::Ice },
            Stuff::Bonnet => {
                let under = y - voxel < block.bottom;
                match () {
                    _ if under => Mat::Ice,
                    _ if top && speck(1.3, salt + 139) > 0.8 => Mat::Flower,
                    _ if top => if speck(0.8, salt + 141) > 0.6 { Mat::LeafMid } else { Mat::LeafDark },
                    _ => Mat::LeafLight,
                }
            }
            Stuff::Stalk => if speck(1.2, salt + 143) > 0.7 { Mat::Rock } else { Mat::Bark },
            Stuff::Drip => Mat::LeafLight,
            Stuff::Drop => Mat::Ice,
            Stuff::Soft => Mat::Petal,
            Stuff::Leaf => match speck(1.4, salt + 33) {
                n if n > 0.66 => Mat::LeafLight,
                n if n > 0.25 => Mat::LeafMid,
                _ => Mat::LeafDark,
            },
        }
    }
}

/// How uneven the ground under a place on its own mesa may be, in metres.
pub(crate) const RUGGED: f32 = 7.0;

/// Laid out once and kept: it costs a whole site, and several threads ask.
type Kept = HashMap<(i32, RegionId), Option<Arc<Great>>>;

fn kept() -> &'static Mutex<Kept> {
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    KEPT.get_or_init(Default::default)
}

impl Terrain {
    /// Notes what a site that was laid out for another reason found, so that nobody lays it again.
    pub(crate) fn keep_great(&self, id: RegionId, great: Option<Arc<Great>>) {
        let mut kept = kept().lock().expect("never poisoned");
        if kept.len() > 512 {
            kept.clear();
        }
        kept.insert((self.seed, id), great);
    }

    /// The great place of a region if it is known already: never waits.
    pub fn known_great(&self, id: RegionId) -> Option<Option<Arc<Great>>> {
        kept().lock().expect("never poisoned").get(&(self.seed, id)).cloned()
    }

    /// The great place of a region, if it has one.
    pub fn great(&self, id: RegionId) -> Option<Arc<Great>> {
        if id == HOME || id == self.first_tree() || self.character(id).and_then(GreatKind::of).is_none() {
            return None;
        }
        if let Some(known) = self.known_great(id) {
            return known;
        }
        let found = Site::new(*self, id).great;
        self.keep_great(id, found.clone());
        found
    }

    /// Whether a great place takes this ground, or close to it: nothing grows there.
    pub fn on_great(&self, p: Vec2) -> bool {
        let region = self.region(p);
        self.great(region).is_some_and(|great| great.clears(p))
    }
}

/// Where a place may stand, and what of the region it must keep clear of.
struct Ground<'a> {
    site: &'a Site,
    walked: &'a Walked,
}

impl Ground<'_> {
    /// Lowest and highest ground under a footprint, if it will bear a place.
    fn bears(&self, great: &Great) -> Option<(f32, f32)> {
        let terrain = self.site.terrain;
        let heart = self.site.heart_tree.xz();
        if great.at.xz().distance(heart) < 55.0 || great.at.xz().distance(CENTRE) < 200.0 {
            return None;
        }
        let mut range = (f32::MAX, f32::MIN);
        let steps = ((great.core + 0.5) / 3.0).ceil().as_ivec2();
        // The corners and the middle first: most places are refused there.
        let quick = [vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0)];
        let all = (-steps.x..=steps.x).flat_map(|i| (-steps.y..=steps.y).map(move |j| vec2(i as f32 / steps.x as f32, j as f32 / steps.y as f32)));
        for share in quick.into_iter().chain(all) {
                let p = great.world(share * (great.core + 0.5));
                let shape = terrain.shape(p.x, p.y);
                if terrain.region(p) != self.site.id || shape.road < 2.5 || shape.river < 6.0 || shape.pool || shape.crag > 0.5 || shape.clouds > 0.4 || shape.height < WATER_LEVEL + 0.4 {
                    return None;
                }
                range = (range.0.min(shape.height), range.1.max(shape.height));
                if range.1 - range.0 > great.kind.design().rugged {
                    return None;
                }
        }
        terrain.landmark(self.site.id).is_none_or(|sight| !great.covers(sight.at.xz(), 12.0)).then_some(range)
    }

    /// Whether the head of a place shows over the land from some road near `seen_from` away.
    fn seen(&self, great: &Great, crown: f32) -> bool {
        let (terrain, seen_from) = (self.site.terrain, great.kind.design().seen_from);
        let head = great.at.y + crown;
        let middle = great.at.xz();
        terrain.along_roads(self.site.id, 8.0).into_iter().any(|(from, _)| {
            let far = from.distance(middle);
            if (far - seen_from).abs() > 18.0 {
                return false;
            }
            let eye = terrain.surface(from.x, from.y) + 2.5;
            // As far as the place itself.
            let steps = ((far - great.half.x) / 3.0).floor() as i32;
            (1..=steps).all(|i| {
                let share = i as f32 * 3.0 / far;
                let p = from.lerp(middle, share);
                terrain.surface(p.x, p.y) < eye + (head - 4.0 - eye) * share
            })
        })
    }

    /// Whether what the region has leaves room for these blocks, and they can be walked to.
    fn free(&self, great: &Great) -> bool {
        let site = self.site;
        let points = site.chests.iter().map(|(at, _)| (at.xz(), 2.5))
            .chain(site.lairs.iter().map(|(_, at)| (at.xz(), 1.5)))
            .chain(site.sight.iter().map(|(at, _)| (at.xz(), 3.0)))
            .chain(site.wanted.iter().map(|at| (at.xz(), 3.0)))
            .chain([(site.spawn.xz(), 3.0), (site.rest.xz(), 3.0)]);
        if points.into_iter().any(|(p, room)| great.covers(p, room) && great.crowds(p, room)) {
            return false;
        }
        // Nor may a rock or a peak stand in it: unlike trees, they are not cleared away.
        let cell = (great.at.xz() / RANGE).floor().as_ivec2();
        let peaks = (-1..=1).flat_map(|x| (-1..=1).map(move |z| cell + ivec2(x, z))).filter_map(|cell| site.terrain.peak(cell)).filter_map(|peak| peak.solid());
        if site.solids.iter().copied().chain(peaks).any(|solid| great.crowds(solid.at, solid.radius)) {
            return false;
        }
        // A camp or a ring of gourds inside a fort would be two places at once.
        let finds = site.finds.iter().flat_map(|find| find.marks.iter().copied().chain([find.at]));
        if finds.into_iter().any(|at| great.covers(at.xz(), 4.0)) {
            return false;
        }
        let reached = |p: Vec3| (-1..=1).any(|x| (-1..=1).any(|z| self.walked.reaches(p.xz() + vec2(x as f32, z as f32) * 2.0)));
        let ways = [&great.way, &great.hidden];
        ways.into_iter().enumerate().all(|(i, way)| {
            if i == 1 && great.kind.design().drops {
                return way.first().is_some_and(|p| reached(*p));
            }
            let mut points = way.clone();
            if great.kind.design().gaps {
                points.truncate(3);
                return way.first().is_some_and(|p| reached(*p)) && great.walks(&site.terrain, &points);
            }
            // Where nobody keeps it, the last stretch may be no walk: the water of a temple.
            if great.kind.design().keeper.is_some() {
                points.push(great.keep);
            }
            way.first().is_some_and(|p| reached(*p)) && great.walks(&site.terrain, &points)
        })
    }
}

impl Site {
    /// Lays the great place of this region over what is there, and its enemies after the others.
    pub(crate) fn lay_great(&mut self, walked: &Walked) {
        let Some(kind) = self.terrain.character(self.id).and_then(GreatKind::of) else { return };
        let found = self.seek(kind, walked);
        let Some(mut great) = found else { return };
        let first = self.lairs.len();
        let folk = self.terrain.character(self.id).map_or(&[Dweller::Scorpion][..], Character::folk);
        let mut rng = Rng::new(great.seed + 71);
        for (group, band) in (kind.design().posts)(&great, &mut rng).into_iter().enumerate() {
            let from = self.lairs.len();
            for (q, who) in band {
                let who = who.unwrap_or_else(|| folk[rng.index(folk.len())]);
                let p = great.world(q);
                let floor = kind.design().levels.get(group).map(|level| great.at.y + level);
                let y = floor.or_else(|| great.top_at(q).filter(|top| *top > self.terrain.surface(p.x, p.y))).unwrap_or_else(|| self.terrain.surface(p.x, p.y));
                self.lairs.push((who, vec3(p.x, y, p.y)));
            }
            self.bands.push(from..self.lairs.len());
        }
        great.garrison = first..self.lairs.len();
        self.drafts.extend(great.drafts.iter().copied());
        self.great = Some(Arc::new(great));
    }

    /// A place for it, off the road and seen from it.
    fn seek(&self, kind: GreatKind, walked: &Walked) -> Option<Great> {
        let (terrain, id) = (self.terrain, self.id);
        let ground = Ground { site: self, walked };
        let heart = self.heart_tree.xz();
        let seed = (hash(id.x, terrain.seed + 960, id.y) * 16_000_000.0) as u32 + 1;
        let roads: Vec<Vec2> = terrain.along_roads(id, 6.0).into_iter().map(|(p, _)| p).collect();
        let nearest = |p: Vec2| roads.iter().copied().min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(heart);
        // A spot whose mouth shows, if the land has one: else one that only shows its head.
        let tries = if kind.design().mouth.is_some() { &[true, false][..] } else { &[false] };
        for &strict in tries {
            let mut rng = Rng::new(seed);
            for _ in 0..9000 {
                if roads.is_empty() {
                    break;
                }
                let from = roads[rng.index(roads.len())];
                let way = Vec2::from_angle(rng.angle());
                // One that spans nothing runs straight out from beside the road.
                let over = kind.design().over;
                let middle = from + way * if over.is_some() { rng.range(62.0, 78.0) } else { rng.range(20.0, 90.0) };
                let facing = if over.is_some() { -way } else { (nearest(middle) - middle).normalize_or(Vec2::Y) };
                let yaw = (-facing.x).atan2(-facing.y);
                let mut great = Great::plan(kind, seed, middle, yaw);
                great.striped = terrain.biome(id) == Biome::RedCanyon;
                let found = match over {
                    Some(over) => over(&terrain, &great, id),
                    None => ground.bears(&great),
                };
                let Some((low, high)) = found else { continue };
                // It is measured from the highest ground under it.
                great.at.y = (high * 2.0).ceil() / 2.0;
                great.low = (low * 2.0).floor() / 2.0;
                if kind.design().crown.is_some_and(|crown| !ground.seen(&great, crown)) {
                    continue;
                }
                if strict && kind.design().mouth.is_some_and(|high| !roads.iter().any(|from| great.shows_mouth(&terrain, *from, high))) {
                    continue;
                }
                (kind.design().raise)(&terrain, &mut great);
                if ground.free(&great) {
                    return Some(great);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finds::FindKind;
    use crate::world::World;

    /// The first regions of this character from the start, for each of so many worlds.
    fn places(kind: GreatKind, seeds: i32, each: usize) -> impl Iterator<Item = (Terrain, RegionId)> {
        (0..seeds).flat_map(move |seed| {
            let terrain = Terrain { seed };
            let near = (-4..=4).flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y)));
            let mut ids: Vec<RegionId> = near.filter(|id| *id != HOME && *id != terrain.first_tree() && terrain.character(*id).and_then(GreatKind::of) == Some(kind)).collect();
            ids.sort_by_key(|id| (id.abs().max_element(), id.x, id.y));
            ids.truncate(each);
            ids.into_iter().map(move |id| (terrain, id))
        })
    }

    /// Walks in straight lines from point to point, as a body does: no step too high, nothing
    /// overhead and nothing in the way. Says where it was stopped.
    fn walk(world: &World, points: &[Vec3]) -> Result<f32, String> {
        let floor = |p: Vec2, feet: f32| [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().map(|way| world.floor(p.x + way.x * 0.25, p.y + way.y * 0.25, feet)).fold(f32::MIN, f32::max);
        let mut feet = floor(points[0].xz(), points[0].y);
        for (leg, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            let count = (a.distance(b) / 0.1).ceil() as i32;
            for i in 1..=count {
                let p = a.lerp(b, i as f32 / count as f32);
                let next = floor(p, feet);
                if next - feet > 0.55 || world.ceiling(p.x, p.y, next).is_some_and(|over| over < next + HEADROOM) {
                    return Err(format!("leg {leg}, at {p}: from {feet} to {next}"));
                }
                if world.blocked(p, 0.35) {
                    return Err(format!("leg {leg}, at {p}: something stands in the way"));
                }
                if next < feet - 1.0 {
                    return Err(format!("leg {leg}, at [{}, {}]: dropped from {feet} to {next}", p.x, p.y));
                }
                feet = next;
            }
        }
        Ok(feet)
    }

    /// Both ways lead from outside to the keeper, the hidden one without the court.
    #[test]
    fn the_keeper_is_reached_by_both_ways() {
        for &kind in GreatKind::ALL {
            let mut seen = 0;
            for (terrain, id) in places(kind, 12, 2) {
                let Some(great) = terrain.great(id) else { continue };
                let mut world = World::new(terrain.seed);
                world.follow(&[great.at.xz(), terrain.heart(id)]);
                // A way with gaps is crossed by its own tests (`bridge.rs` of the rules).
                for (name, way) in [("way", &great.way), ("hidden", &great.hidden)] {
                    if kind.design().gaps {
                        break;
                    }
                    if name == "hidden" && kind.design().drops {
                        continue;
                    }
                    let mut points = way.clone();
                    if kind.design().keeper.is_some() {
                        points.push(great.keep);
                    }
                    let end = great.keep.y;
                    let top = walk(&world, &points).unwrap_or_else(|why| panic!("seed {}, {id}, {name}: {why} (local {:?}, base {}, way {:?})", terrain.seed, why.split_once('[').and_then(|(_, at)| at.split_once(']')).map(|(at, _)| { let (x, z) = at.split_once(", ").expect("two"); great.local(vec2(x.parse().expect("x"), z.parse().expect("z"))) }), great.at.y, points.iter().map(|p| (great.local(p.xz()), p.y)).collect::<Vec<_>>()));
                    assert!((top - end).abs() < 0.1, "seed {}, {id}, {name}: ends at {top}, not {end}", terrain.seed);
                }
                seen += 1;
            }
            assert!(seen > 5, "{kind:?}: only {seen}");
        }
    }

    #[test]
    fn two_forts_differ_and_each_is_in_its_place() {
        let (mut all, mut placed, mut shapes) = (0, 0, std::collections::HashSet::new());
        for (terrain, id) in places(GreatKind::Fort, 100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            shapes.insert((great.half.x as i32, great.half.y as i32, great.garrison.len(), great.way.len(), (great.local(great.keep.xz()).x > 0.0), great.blocks.len()));
            let site = Site::new(terrain, id);
            assert_eq!(terrain.region(great.at.xz()), id, "seed {}", terrain.seed);
            for q in [vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                let p = great.world(q * great.core);
                let shape = terrain.shape(p.x, p.y);
                assert!(shape.road > 1.0 && shape.height > WATER_LEVEL, "seed {}, {id}: a road or water at {p}", terrain.seed);
            }
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the fort stands on what was there at {at}", terrain.seed);
            }
            // Only the guards of a caravan, or those who wait on a trail, come after those of the fort.
            let guards = site.finds.iter().find(|find| find.kind == FindKind::Caravan).map_or(0, |find| find.lairs.len());
            let after = guards + site.tracks.as_ref().map_or(0, |tracks| tracks.ambush.len());
            assert!(great.garrison.len() >= 6 && great.garrison.end + after == site.lairs.len(), "seed {}, {id}", terrain.seed);
        }
        assert!(placed * 100 >= all * 75, "only {placed} of {all} have a fort");
        assert!(shapes.len() > placed / 3, "{} shapes for {placed} forts", shapes.len());
        println!("{placed} of {all} mesa regions have a fort, {} shapes", shapes.len());
    }

    #[test]
    fn the_nests_are_found_and_nothing_of_what_was_there_moves() {
        let (mut all, mut placed) = (0, 0);
        for (terrain, id) in places(GreatKind::Nest, 100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            let site = Site::new(terrain, id);
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the nest stands on what was there at {at}", terrain.seed);
            }
            assert!(great.garrison.len() >= 7, "seed {}, {id}", terrain.seed);
        }
        println!("{placed} of {all} giant roots regions have a nest");
        assert!(placed * 100 >= all * 60, "only {placed} of {all}");
    }

    #[test]
    fn the_mines_are_found_and_nothing_of_what_was_there_moves() {
        let (mut all, mut placed) = (0, 0);
        for (terrain, id) in places(GreatKind::Mine, 100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            let site = Site::new(terrain, id);
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the mine stands on what was there at {at}", terrain.seed);
            }
            assert!(great.garrison.len() >= 7 && great.lamps.len() == 12, "seed {}, {id}", terrain.seed);
            // A hall is under its roof: rock stands over every lamp.
            for lamp in &great.lamps {
                assert!(great.columns(lamp.x, lamp.z).any(|(bottom, _)| bottom > lamp.y), "seed {}, {id}: a lamp with no roof at {lamp}", terrain.seed);
            }
        }
        println!("{placed} of {all} deep gorge regions have a mine");
        assert!(placed * 100 >= all * 60, "only {placed} of {all}");
    }

    #[test]
    fn the_mushrooms_are_found_and_nothing_of_what_was_there_moves() {
        let (mut all, mut placed) = (0, 0);
        for (terrain, id) in places(GreatKind::Mushroom, 100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            let site = Site::new(terrain, id);
            assert_eq!(terrain.region(great.at.xz()), id, "seed {}", terrain.seed);
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the mushroom stands on what was there at {at}", terrain.seed);
            }
            assert!(great.garrison.len() == 7 && great.softs.len() == 5, "seed {}, {id}", terrain.seed);
            // Nothing is over a soft cap before the throw from it has risen past the next floor.
            for soft in &great.softs {
                let clear = great.columns(soft.at.x, soft.at.z).filter(|(bottom, _)| *bottom > soft.at.y).all(|(bottom, _)| bottom - soft.at.y > 5.8);
                assert!(clear, "seed {}, {id}: a soft cap under something low at {}", terrain.seed, soft.at);
            }
            assert!(great.top_at(great.local(great.keep.xz())).is_some_and(|top| (top - great.keep.y).abs() < 0.1), "seed {}", terrain.seed);
        }
        println!("{placed} of {all} great caps regions have a giant mushroom");
        assert!(placed * 100 >= all * 70, "only {placed} of {all}");
    }

    #[test]
    fn the_temples_are_laid_over_what_was_there() {
        let (mut all, mut placed) = (0, 0);
        for (terrain, id) in places(GreatKind::Temple, 100, 1) {
            all += 1;
            let Some(great) = terrain.great(id) else { continue };
            placed += 1;
            let site = Site::new(terrain, id);
            assert_eq!(terrain.region(great.at.xz()), id, "seed {}", terrain.seed);
            for q in [vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(1.0, -1.0), vec2(-1.0, -1.0)] {
                let p = great.world(q * great.core);
                let shape = terrain.shape(p.x, p.y);
                assert!(shape.road > 1.0 && shape.height > WATER_LEVEL, "seed {}, {id}: a road or water at {p}", terrain.seed);
            }
            let old = &site.lairs[..great.garrison.start];
            let others = site.chests.iter().map(|(at, _)| *at).chain(old.iter().map(|(_, at)| *at)).chain(site.finds.iter().map(|find| find.at)).chain([site.spawn, site.rest]);
            for at in others {
                assert!(!great.crowds(at.xz(), 1.0), "seed {}, {id}: the temple stands on what was there at {at}", terrain.seed);
            }
        }
        println!("{placed} of {all} lake regions have a temple");
        assert!(placed * 100 >= all * 50, "only {placed} of {all}");
    }
}
