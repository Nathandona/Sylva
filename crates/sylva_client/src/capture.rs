//! `sylva --capture <folder>`: draws a few fixed views to image files without opening a
//! window, then measures the frame rate. Used to check the look after a change. Named views are
//! drawn alone: `sylva --capture <folder> frost 1-spawn 6-stream`.

use crate::{
    chart::Chart,
    camera::{AWAY, Lock, Orbit},
    menu::{Held, Menu, Page},
    notice::{Notice, Notices},
    settings::Settings,
    stream::{Stream, Triangles},
    tips,
    fauna::Tame,
    stage,
};
use bevy::{
    app::ScheduleRunnerPlugin,
    camera::{RenderTarget, visibility::VisibleEntities},
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{
        diagnostic::RenderDiagnosticsPlugin,
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::f32::consts::{PI, TAU};
use std::{any::TypeId, path::PathBuf, time::Duration};
use sylva_net::{Identity, Line};
use sylva_worldgen::{Dweller, FindKind, HOME, RegionId, Terrain, World, woods::{Kind, RANGE}};
use sylva_sim::{
    skills::{Skill, Skills, Spell},
    book::{Book, Combo},
    mastery::{Feat, Mastery},
    Body, Intent, Place, Player,
    arms::{Arms, Attack, Gear, Knack, Own, Rank, Seed, Temper, Weapon},
    fight::Vitals,
    foe::{Brain, Foe, foe},
    risk::{Flasks, Remnant, Remnants},
    ground::Sprout,
    hours::Clock,
    loot::{Fallen, Gift, Luck},
    region::Regions,
    wear::{Charm, Outfit, Piece, Wear},
    wild,
    spell::SAP_MOST,
};

const SIZE: UVec2 = UVec2::new(1920, 1080);
const SETTLE: u32 = 45;
const MEASURE: u32 = 150;

pub struct View {
    pub name: &'static str,
    /// Where the hero stands (x, z). From the root that keeps weapons or the first chest,
    /// for the views named after them.
    pub at: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub walk: Vec2,
}

/// Views far from the start: the region, then as above, from its heart-tree.
const AFAR: &[(IVec2, View)] = &[
    (IVec2::new(0, -1), View { name: "title-clouds", at: Vec2::new(0.4, 11.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(1, 0), View { name: "20-east", at: Vec2::new(1.0, 9.0), yaw: 0.1, pitch: 0.02, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(1, 0), View { name: "21-road", at: Vec2::new(4.0, 60.0), yaw: 0.05, pitch: -0.05, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "29-cloud-lion", at: Vec2::new(0.0, 14.0), yaw: 0.2, pitch: -1.0, distance: 24.0, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "22-clouds", at: Vec2::new(2.0, 12.0), yaw: 0.1, pitch: 0.04, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(-1, -1), View { name: "23-cloud-edge", at: Vec2::new(100.0, 8.0), yaw: -0.9, pitch: -0.12, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "24-cloud-border", at: Vec2::ZERO, yaw: 1.1, pitch: -0.06, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "26-border-dusk", at: Vec2::ZERO, yaw: 0.0, pitch: 0.05, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "27-border-night", at: Vec2::ZERO, yaw: 0.0, pitch: 0.05, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "28-border-rain", at: Vec2::ZERO, yaw: 0.0, pitch: 0.05, distance: AWAY, walk: Vec2::ZERO }),
    // The rising air over the void, from the glade and from far behind it.
    (IVec2::new(0, -1), View { name: "30-draft", at: Vec2::new(-14.0, -10.0), yaw: 0.93, pitch: 0.08, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "30-draft-far", at: Vec2::ZERO, yaw: 0.0, pitch: -0.12, distance: 13.0, walk: Vec2::ZERO }),
    // Out over the open side of the glade, from beside the heart-tree.
    (IVec2::new(0, -1), View { name: "29-cloud-void", at: Vec2::new(-5.0, -4.0), yaw: 0.93, pitch: -0.16, distance: AWAY, walk: Vec2::ZERO }),
    (IVec2::new(0, -1), View { name: "25-cloud-road", at: Vec2::new(-4.0, 70.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO }),
];

/// Views of the red canyon closest to the start. Where each one stands is found when it is drawn,
/// by its name: from the heart-tree, from an arch, from a tower of rock, or from a mesa.
const CANYON: &[View] = &[
    View { name: "title-canyon", at: Vec2::new(0.4, 11.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "70-canyon", at: Vec2::new(1.0, 14.0), yaw: 0.05, pitch: 0.08, distance: AWAY, walk: Vec2::ZERO },
    View { name: "71-arch", at: Vec2::new(2.0, 26.0), yaw: 0.0, pitch: 0.12, distance: AWAY, walk: Vec2::ZERO },
    View { name: "72-arch-far", at: Vec2::new(5.0, 52.0), yaw: 0.0, pitch: 0.0, distance: AWAY, walk: Vec2::ZERO },
    View { name: "73-butte", at: Vec2::new(4.0, 24.0), yaw: 0.0, pitch: 0.05, distance: AWAY, walk: Vec2::ZERO },
    View { name: "74-mesa", at: Vec2::ZERO, yaw: 0.0, pitch: -0.22, distance: AWAY, walk: Vec2::ZERO },
    View { name: "75-scorpion", at: Vec2::new(1.0, 22.0), yaw: 0.5, pitch: -0.25, distance: 4.5, walk: Vec2::ZERO },
    View { name: "76-lizard", at: Vec2::new(1.0, 22.0), yaw: 0.5, pitch: -0.25, distance: 4.2, walk: Vec2::ZERO },
    View { name: "77-whirl", at: Vec2::new(1.0, 22.0), yaw: 0.5, pitch: -0.2, distance: 4.5, walk: Vec2::ZERO },
    View { name: "78-mantis", at: Vec2::new(1.5, 18.0), yaw: 0.35, pitch: -0.02, distance: 5.5, walk: Vec2::ZERO },
    View { name: "79-vents", at: Vec2::new(1.5, 2.0), yaw: 0.2, pitch: -0.38, distance: 11.0, walk: Vec2::ZERO },
    View { name: "80-canyon-dusk", at: Vec2::new(1.0, 14.0), yaw: 0.05, pitch: 0.08, distance: AWAY, walk: Vec2::ZERO },
    View { name: "81-canyon-night", at: Vec2::new(1.0, 14.0), yaw: 0.05, pitch: 0.02, distance: AWAY, walk: Vec2::ZERO },
    View { name: "82-canyon-rain", at: Vec2::new(0.0, 40.0), yaw: 0.0, pitch: -0.05, distance: AWAY, walk: Vec2::ZERO },
    // Once a seed is planted in its heart-tree.
    View { name: "83-canyon-frost", at: Vec2::new(1.0, 22.0), yaw: 0.05, pitch: -0.04, distance: AWAY, walk: Vec2::ZERO },
    View { name: "84-canyon-thorn", at: Vec2::new(1.0, 22.0), yaw: 0.05, pitch: -0.04, distance: AWAY, walk: Vec2::ZERO },
    View { name: "85-canyon-bloom", at: Vec2::new(1.0, 22.0), yaw: 0.05, pitch: -0.04, distance: AWAY, walk: Vec2::ZERO },
    View { name: "86-canyon-ember", at: Vec2::new(1.0, 22.0), yaw: 0.05, pitch: -0.04, distance: AWAY, walk: Vec2::ZERO },
    View { name: "87-canyon-gale", at: Vec2::new(1.0, 22.0), yaw: 0.05, pitch: -0.04, distance: AWAY, walk: Vec2::ZERO },
    View { name: "88-canyon-map", at: Vec2::new(1.0, 14.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
];

/// Views in which the guardian fights for real, to show what it does to its ground.
fn fights(view: &str) -> bool {
    matches!(view, "79-vents" | "89-roots" | "29-cloud-lion" | "m-lure" | "m-spores" | "m-guardian-dark")
}

/// Where a view of the canyon stands, and which way it looks.
fn canyon_spot(land: &Terrain, view: &View) -> (Vec2, f32) {
    let heart = land.heart(land.first_canyon());
    let middle = (heart / RANGE).floor().as_ivec2();
    let nearest = |kind: Kind| {
        (-4..=4)
            .flat_map(|x| (-4..=4).map(move |z| middle + IVec2::new(x, z)))
            .filter_map(|cell| land.peak(cell))
            .filter(|peak| peak.kind == kind)
            .min_by(|a, b| a.at.xz().distance(heart).total_cmp(&b.at.xz().distance(heart)))
    };
    let back = |yaw: f32| Vec2::new(yaw.sin(), yaw.cos());
    match view.name {
        "71-arch" | "72-arch-far" => nearest(Kind::Arch).map_or((heart, 0.0), |arch| {
            let aside = back(arch.yaw).perp() * view.at.x;
            (arch.at.xz() + back(arch.yaw) * view.at.y + aside, arch.yaw)
        }),
        "73-butte" => nearest(Kind::Butte).map_or((heart, 0.0), |butte| {
            let way = (heart - butte.at.xz()).normalize_or(Vec2::Y);
            (butte.at.xz() + way * view.at.y + way.perp() * view.at.x, way.x.atan2(way.y))
        }),
        // The highest ground around, looking back to the heart-tree.
        "74-mesa" => {
            let spots = (0..48).flat_map(|i| [50.0, 80.0, 110.0].map(|far| heart + Vec2::from_angle(i as f32 * TAU / 48.0) * far));
            let at = spots.max_by(|a, b| land.surface(a.x, a.y).total_cmp(&land.surface(b.x, b.y))).unwrap_or(heart);
            let way = (at - heart).normalize_or(Vec2::Y);
            (at, way.x.atan2(way.y))
        }
        _ => (heart + view.at, view.yaw),
    }
}

/// The last view, in which frames are counted.
const HEAVIEST: &str = "18-notice-gear";

const VIEWS: &[View] = &[
    // The title screen and its pages, drawn by `title.rs` from where the hero rests.
    View { name: "title", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-heroes", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-new", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-newhero", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-worlds", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-join", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-reach", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "title-refused", at: Vec2::new(0.0, 0.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "1-spawn", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "2-bridge", at: Vec2::new(-2.0, -9.5), yaw: -0.25, pitch: -0.06, distance: AWAY, walk: Vec2::new(0.0, -1.0) },
    View { name: "3-heart-tree", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: 0.22, distance: 5.0, walk: Vec2::new(0.0, -0.6) },
    View { name: "4-face", at: Vec2::new(0.0, -4.0), yaw: 2.7, pitch: -0.12, distance: 3.2, walk: Vec2::new(0.0, 0.0) },
    View { name: "5-fight", at: Vec2::new(7.7, -6.0), yaw: 0.35, pitch: -0.12, distance: 4.4, walk: Vec2::ZERO },
    View { name: "6-stream", at: Vec2::new(4.5, -12.6), yaw: -1.0, pitch: -0.3, distance: 6.5, walk: Vec2::ZERO },
    View { name: "7-thistle", at: Vec2::new(-4.0, -22.8), yaw: -0.2, pitch: -0.12, distance: 2.4, walk: Vec2::ZERO },
    View { name: "8-boulder", at: Vec2::new(-9.4, -4.8), yaw: -0.2, pitch: -0.12, distance: 2.4, walk: Vec2::ZERO },
    View { name: "8-stalker", at: Vec2::new(-14.2, -12.8), yaw: -0.3, pitch: -0.05, distance: 3.4, walk: Vec2::ZERO },
    View { name: "n-start", at: Vec2::ZERO, yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-hollow", at: Vec2::ZERO, yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-chest", at: Vec2::ZERO, yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-boulder", at: Vec2::ZERO, yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-thistle", at: Vec2::ZERO, yaw: 0.0, pitch: -0.25, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-spring", at: Vec2::ZERO, yaw: 0.0, pitch: -0.25, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-pair", at: Vec2::ZERO, yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "n-root", at: Vec2::ZERO, yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "w-east", at: Vec2::ZERO, yaw: 0.0, pitch: -0.22, distance: 9.0, walk: Vec2::ZERO },
    View { name: "w-north", at: Vec2::ZERO, yaw: 0.0, pitch: -0.22, distance: 9.0, walk: Vec2::ZERO },
    View { name: "n-goal", at: Vec2::ZERO, yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "9-elder", at: Vec2::new(5.0, -35.0), yaw: -0.46, pitch: 0.02, distance: 4.4, walk: Vec2::ZERO },
    View { name: "10-rest", at: Vec2::new(-1.7, 0.9), yaw: 0.1, pitch: -0.2, distance: 3.6, walk: Vec2::ZERO },
    View { name: "11-chest", at: Vec2::new(-0.3, 1.5), yaw: 0.5, pitch: -0.3, distance: 3.2, walk: Vec2::ZERO },
    View { name: "12-weapon", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "13-seed", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "13-tree", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "14-pause", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "14-friend", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "14-invite", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "14-invite-code", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "14-lost", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-map-friend", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "15-settings", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-keys", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-sound", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-bag-empty", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-bag-compare", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-bag-drag", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-bag-seed", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-bag-lift", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-clothes", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "16-silk", at: Vec2::new(0.0, -4.0), yaw: 2.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-silk-back", at: Vec2::new(0.0, -4.0), yaw: 0.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-leather", at: Vec2::new(0.0, -4.0), yaw: 2.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-leather-back", at: Vec2::new(0.0, -4.0), yaw: 0.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-bark", at: Vec2::new(0.0, -4.0), yaw: 2.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-bark-back", at: Vec2::new(0.0, -4.0), yaw: 0.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-grown", at: Vec2::new(0.0, -4.0), yaw: 2.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-grown-back", at: Vec2::new(0.0, -4.0), yaw: 0.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-grown-late", at: Vec2::new(0.0, -4.0), yaw: 2.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "16-grown-late-back", at: Vec2::new(0.0, -4.0), yaw: 0.5, pitch: -0.25, distance: 4.0, walk: Vec2::ZERO },
    View { name: "18-feats", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "18-skills", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "18-skills-knot", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "18-skills-new", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "18-skills-book", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "18-skills-pick", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-map", at: Vec2::new(1.0, -41.0), yaw: 0.6, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-round", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-notice-wear", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-notice", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "12-large", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-notice-bag", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    // All that can hang over the game at once: a notice, a tip, the name of the land and the small map.
    View { name: "17-crowd", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-notice-reached", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-give", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-grow", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-glade", at: Vec2::new(0.5, -29.0), yaw: -0.1, pitch: -0.12, distance: AWAY, walk: Vec2::ZERO },
    View { name: "17-plant", at: Vec2::new(0.6, 3.4), yaw: -0.1, pitch: -0.12, distance: AWAY, walk: Vec2::ZERO },
View { name: "40-camp", at: Vec2::new(1.0, 4.5), yaw: 0.0, pitch: -0.25, distance: AWAY, walk: Vec2::ZERO },
    View { name: "41-lanterns", at: Vec2::new(-2.4, 4.5), yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "42-spring", at: Vec2::new(-3.2, 3.5), yaw: 0.0, pitch: -0.3, distance: AWAY, walk: Vec2::ZERO },
    View { name: "43-waystone", at: Vec2::new(-2.2, 1.5), yaw: 0.0, pitch: -0.08, distance: AWAY, walk: Vec2::ZERO },
    View { name: "44-smoke", at: Vec2::new(10.0, 80.0), yaw: 0.0, pitch: 0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "40-camp-night", at: Vec2::new(1.0, 4.5), yaw: 0.0, pitch: -0.25, distance: AWAY, walk: Vec2::ZERO },
    View { name: "45-told", at: Vec2::new(0.0, 6.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "46-told-region", at: Vec2::new(0.0, 6.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "46-told-other", at: Vec2::new(0.0, 6.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "46-told-map", at: Vec2::new(0.0, 6.0), yaw: 0.0, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
View { name: "50-herd", at: Vec2::new(0.0, 75.0), yaw: 2.9, pitch: -0.15, distance: AWAY, walk: Vec2::ZERO },
    View { name: "51-road", at: Vec2::new(33.0, -207.0), yaw: 3.1, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "52-meadow", at: Vec2::new(60.0, 40.0), yaw: -1.2, pitch: -0.15, distance: AWAY, walk: Vec2::ZERO },
    View { name: "53-woods", at: Vec2::new(-70.0, 30.0), yaw: 1.2, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "54-road-night", at: Vec2::new(33.0, -207.0), yaw: 3.1, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "89-roots", at: Vec2::new(1.5, 12.0), yaw: 0.2, pitch: -0.6, distance: 17.0, walk: Vec2::ZERO },
    View { name: "60-sprout", at: Vec2::new(-1.6, 2.2), yaw: 0.0, pitch: -0.2, distance: AWAY, walk: Vec2::ZERO },
    View { name: "61-sprouts", at: Vec2::new(-2.0, 4.5), yaw: -0.2, pitch: -0.12, distance: AWAY, walk: Vec2::ZERO },
    // The elites, those with a role, the strider and the guardians on their knees, set by `lineup.rs`.
    View { name: "90-elites", at: Vec2::new(0.0, 4.0), yaw: 0.0, pitch: -0.3, distance: 5.5, walk: Vec2::ZERO },
    View { name: "91-elites", at: Vec2::new(0.0, 4.0), yaw: 0.0, pitch: -0.3, distance: 5.5, walk: Vec2::ZERO },
    View { name: "92-roles", at: Vec2::new(0.0, 4.0), yaw: 0.0, pitch: -0.3, distance: 4.5, walk: Vec2::ZERO },
    View { name: "93-strider-night", at: Vec2::new(0.0, 4.0), yaw: 0.0, pitch: -0.3, distance: 7.0, walk: Vec2::ZERO },
    View { name: "94-fallen", at: Vec2::new(0.0, 4.0), yaw: 0.0, pitch: -0.3, distance: 8.0, walk: Vec2::ZERO },
    // The flasks and what can be won back, then the light where a hero fell, near and far.
    // The row at the foot of the view, in the states it can be in (`row.rs`).
    View { name: "r-calm", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "r-fight", at: Vec2::new(7.7, -6.0), yaw: 0.35, pitch: -0.12, distance: 4.4, walk: Vec2::ZERO },
    View { name: "r-seeds", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "r-rare", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "r-daggers", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "r-sword", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "19-flask", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "19-light", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "19-light-far", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: 0.0, distance: AWAY, walk: Vec2::ZERO },
    // Spells and reactions, played out by `stage.rs`.
    View { name: "s70-frost-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s71-thorn-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s72-bloom-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s73-ember-fall", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s73-ember-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s73-ember-ground", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s74-gale-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s75-frost-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s76-thorn-daggers", at: Vec2::new(0.0, 2.0), yaw: 1.35, pitch: -0.36, distance: 7.5, walk: Vec2::ZERO },
    View { name: "s77-bloom-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s78-ember-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s79-gale-dive", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s79-gale-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s80-shatter", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s81-ignite", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s82-firestorm", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s83-slam", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s84-dodge", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s85-returned", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s86-many", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s87-swarm-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s88-bud-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s88-asleep-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s88-asleep-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-cinders-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-cinders-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-meteor-falls", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-meteor-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-meteor-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-swarm-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-swarm-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s88-bud-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-cinders-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "s89-meteor-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k1-hail-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k1-hail-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k1-hail-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k2-double-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k2-double-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k2-double-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k2-double-bursts", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k3-bark-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k3-bark-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k3-bark-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k4-roots-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k4-roots-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k4-roots-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 6.5, walk: Vec2::ZERO },
    View { name: "k5-step-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 8.0, walk: Vec2::ZERO },
    View { name: "k5-step-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 8.0, walk: Vec2::ZERO },
    View { name: "k5-step-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 8.0, walk: Vec2::ZERO },
    View { name: "k5-updraft-staff", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 10.0, walk: Vec2::ZERO },
    View { name: "k5-updraft-daggers", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 10.0, walk: Vec2::ZERO },
    View { name: "k5-updraft-sword", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 10.0, walk: Vec2::ZERO },
    View { name: "k6-storm", at: Vec2::new(0.0, 2.0), yaw: 0.45, pitch: -0.36, distance: 11.0, walk: Vec2::ZERO },
    View { name: "30-dusk", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "31-night", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "32-rain", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "33-tree-night", at: Vec2::new(2.0, -31.0), yaw: -0.05, pitch: 0.1, distance: AWAY, walk: Vec2::ZERO },
    View { name: "34-stream-rain", at: Vec2::new(4.5, -12.6), yaw: -1.0, pitch: -0.3, distance: AWAY, walk: Vec2::ZERO },
    View { name: "35-late-rain", at: Vec2::new(0.0, 1.0), yaw: 0.12, pitch: -0.1, distance: AWAY, walk: Vec2::ZERO },
    // The same as the ninth: the frames that are counted have the elder in them.
    View { name: HEAVIEST, at: Vec2::new(3.4, -34.0), yaw: 0.2, pitch: 0.02, distance: 4.4, walk: Vec2::ZERO },
];

#[derive(Resource)]
pub struct Capture {
    pub folder: PathBuf,
    pub target: Handle<Image>,
    view: usize,
    /// Only those, when some are named. Then only the heaviest is measured.
    only: Vec<String>,
    frame: u32,
    started: f64,
}

impl Capture {
    fn views<'a>(only: &'a [String]) -> impl Iterator<Item = &'static View> + 'a {
        AFAR.iter().map(|(_, view)| view).chain(CANYON).chain(crate::damp::VIEWS).chain(crate::laws::VIEWS).chain(crate::trials::VIEWS).chain(crate::heights::VIEWS).chain(crate::countries::VIEWS).chain(crate::detourviews::VIEWS).chain(crate::trackviews::VIEWS).chain(crate::shrine::VIEWS).chain(crate::places::VIEWS.iter()).chain(crate::named::VIEWS).chain(VIEWS).filter(move |view| only.is_empty() || only.iter().any(|name| name == view.name))
    }

    /// The view that is up, and how many frames it has had.
    pub fn current(&self) -> Option<(&'static View, u32)> {
        Self::views(&self.only).nth(self.view).map(|view| (view, self.frame.saturating_sub(1)))
    }

    /// The first one also waits for shaders to compile.
    pub fn first(&self) -> bool {
        self.view == 0
    }

    pub fn next(&mut self) {
        self.view += 1;
        self.frame = 0;
    }
}

/// Plugins for a run without a window.
pub fn headless(plugins: bevy::app::PluginGroupBuilder) -> bevy::app::PluginGroupBuilder {
    plugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .disable::<WinitPlugin>()
        // Nothing is heard without a window, and no device is opened.
        .disable::<bevy::audio::AudioPlugin>()
}

pub fn install(app: &mut App, folder: PathBuf, only: Vec<String>) {
    std::fs::create_dir_all(&folder).expect("cannot create the capture folder");
    app.add_plugins((ScheduleRunnerPlugin::run_loop(Duration::ZERO), RenderDiagnosticsPlugin));
    let mut image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Capture { folder, target, view: 0, only, frame: 0, started: 0.0 })
        // Always the same light, unless a view asks for another.
        .insert_resource(Clock { held: Some(0.0), ..Clock::at(0.5) })
        .add_systems(PostStartup, aim_at_image)
        // What a scene asks for is said after the keys, which ask for nothing here.
        .add_systems(Update, (run, stage::play, stake, feats, skillful, company, crate::detourviews::stage, crate::trackviews::stage, crate::shrine::stage, crate::named::stage).chain().after(crate::camera::command_hero));
}

/// A knight with some feats done and some changes taken, for the page that shows them.
fn feats(capture: Res<Capture>, mut menu: ResMut<Menu>, mut heroes: Query<(&mut Arms, &mut Mastery), With<Player>>) {
    if Capture::views(&capture.only).nth(capture.view).is_none_or(|view| view.name != "18-feats") {
        return;
    }
    for (mut arms, mut mastery) in &mut heroes {
        if arms.weapon() != Weapon::Sword {
            arms.gear = Gear::worn(Weapon::Sword);
        }
        (mastery.done, menu.tab) = (1 << Feat::Parries as u16 | 1 << Feat::Wall as u16, 2);
        mastery.picks[Feat::Parries as usize] = 2;
        (mastery.counts[Feat::Answer as usize], mastery.counts[Feat::Giant as usize]) = (0, 0);
    }
}

/// A hero well into two branches, for the views of the skill tree.
fn skillful(capture: Res<Capture>, mut menu: ResMut<Menu>, mut heroes: Query<(&mut Arms, &mut Skills, &mut Body, &mut Book), With<Player>>, place: Res<Place>) {
    let Some(name) = Capture::views(&capture.only).nth(capture.view).map(|view| view.name).filter(|name| name.starts_with("18-skills")) else { return };
    let new = name == "18-skills-new";
    for (mut arms, mut skills, mut body, mut book) in &mut heroes {
        // Some of the book written, alone and with friends.
        let friends = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        book.found = vec![(Combo::Vampire, friends(&["Wren"])), (Combo::Bomb, friends(&["Wren", "Moss"])), (Combo::Nightmare, friends(&["Wren", "Moss", "Ash", "Fern"])), (Combo::BorrowedWings, friends(&["Moss", "Wren"]))];
        // The tree is only changed at a heart-tree.
        if !new {
            body.at = place.0.around(body.at).rest;
        }
        for seed in Seed::ALL {
            if !new || seed == Seed::Bloom {
                if !arms.found.has(seed) {
                    arms.found.toggle(seed);
                }
            }
        }
        if new {
            *skills = Skills::default();
            continue;
        }
        (skills.away[Seed::Bloom as usize], skills.away[Seed::Ember as usize], skills.away[Seed::Frost as usize]) = (23, 12, 6);
        skills.away[Seed::Thorn as usize] = 3;
        skills.taken = [Skill::DeepRoots, Skill::WidePetals, Skill::KindHands, Skill::Overflow, Skill::SharedSap, Skill::SwarmOfPetals, Skill::SleepingFlower, Skill::SecondSpring, Skill::WhiteHeat, Skill::WideFire, Skill::Chain, Skill::TrailOfCinders, Skill::LongWinter, Skill::WideWinter, Skill::ColdSkin].iter().fold(0, |all, skill| all | skill.bit());
        skills.keys = [Some(Spell::Bloom), Some(Spell::Swarm), Some(Spell::Cinders)];
    }
    match name {
        "18-skills-knot" => menu.tell(Skill::Meteor),
        "18-skills-pick" => menu.choose(Spell::Ember),
        _ => {}
    }
}

/// A friend beside the hero, and the world open to more, for the views of playing together.
fn company(mut commands: Commands, capture: Res<Capture>, heroes: Query<&Body, Without<Identity>>, mut friend: Local<Option<Entity>>) {
    let view = Capture::views(&capture.only).nth(capture.view).map_or("", |view| view.name);
    let wanted = matches!(view, "14-friend" | "14-invite" | "14-invite-code" | "17-map-friend");
    match (*friend, wanted) {
        (None, true) => {
            let Some(body) = heroes.iter().next() else { return };
            // To the right, and a step ahead: in front of the camera, and on the map beside the hero.
            let at = body.at + if view == "17-map-friend" { Vec3::new(70.0, 0.0, -40.0) } else { Vec3::new(1.4, 0.0, -1.6) };
            let identity = Identity { id: 2, name: "Moss".into() };
            *friend = Some(commands.spawn((Player(1), Body::new(at), Vitals::hero(at), Arms::hero(), sylva_sim::fight::Fighter::new(sylva_sim::fight::Side::Heroes), identity)).id());
        }
        (Some(there), false) => {
            commands.entity(there).despawn();
            *friend = None;
        }
        _ => {}
    }
    match view {
        "14-invite" => commands.insert_resource(Line::Open { code: None, port: sylva_net::PORT }),
        "14-invite-code" => commands.insert_resource(Line::Open { code: Some("KMPT-7QXA".into()), port: sylva_net::PORT }),
        _ => commands.insert_resource(Line::Shut),
    }
}

/// Only the image to draw into and the hour: what is drawn is chosen elsewhere.
pub fn install_bare(app: &mut App, folder: PathBuf) {
    std::fs::create_dir_all(&folder).expect("cannot create the capture folder");
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    let mut image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Capture { folder, target, view: 0, only: Vec::new(), frame: 0, started: 0.0 })
        .insert_resource(Clock { held: Some(0.0), ..Clock::at(0.5) })
        .insert_resource(wild::Quiet)
        .add_systems(PostStartup, aim_at_image);
}

/// What each pass costs the graphics card, the heaviest first.
fn tell_passes(passes: &DiagnosticsStore) {
    let mean = |path: String| passes.iter().find(|d| d.path().as_str() == path).and_then(|d| d.average()).unwrap_or(0.0);
    let mut told: Vec<(f64, String)> = passes
        .iter()
        .filter_map(|d| Some((d.average()?, d.path().as_str().strip_suffix("/elapsed_gpu")?.to_string())))
        .filter(|(ms, _)| *ms > 0.05)
        .collect();
    told.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (ms, pass) in told {
        let of = |what: &str| mean(format!("{pass}/{what}")) / 1.0e6;
        println!("  {ms:5.2} ms {pass}: {:.2} M vertices, {:.2} M triangles, {:.2} M pixels", of("vertex_shader_invocations"), of("clipper_invocations"), of("fragment_shader_invocations"));
    }
}

/// `sylva --motion <folder>`: the hero seen from the side, from behind and from the front, a few
/// frames apart, to judge an animation without playing.
pub fn install_motion(app: &mut App, folder: PathBuf) {
    std::fs::create_dir_all(&folder).expect("cannot create the capture folder");
    app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        // Every frame lasts one tick, however slow the drawing is.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / sylva_sim::TICKS_PER_SECOND)));
    let mut image = Image::new_target_texture(400, 400, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Capture { folder, target, view: 0, only: Vec::new(), frame: 0, started: 0.0 })
        .insert_resource(Clock { held: Some(0.0), ..Clock::at(0.5) })
        .insert_resource(wild::Quiet)
        .add_systems(PostStartup, aim_at_image)
        // After the keyboard, which would otherwise ask the hero to stand still.
        .add_systems(PostUpdate, act);
}

/// Where the sea of clouds is one step away.
fn fall_from(place: &Place) -> (Vec3, Vec2) {
    static EDGE: std::sync::OnceLock<(Vec3, Vec2)> = std::sync::OnceLock::new();
    *EDGE.get_or_init(|| {
        let mut world = World::new(place.0.terrain.seed);
        world.follow(&[world.terrain.heart(RegionId::new(0, -1))]);
        wild::edge(&world)
    })
}

/// A wall to climb, and the way into it.
fn wall_of(place: &Place) -> (Vec3, Vec2) {
    static WALL: std::sync::OnceLock<(Vec3, Vec2)> = std::sync::OnceLock::new();
    *WALL.get_or_init(|| {
        let mut world = World::new(place.0.terrain.seed);
        let found = sylva_sim::glide::cliff(&world);
        world.follow(&[found.0.xz()]);
        sylva_sim::glide::cliff(&world)
    })
}

/// Which acts to play: all of them, unless some are named.
#[derive(Resource)]
pub struct Acts(pub Vec<String>);

const ACTS: &[&str] = &["pod", "stand", "walk", "run", "roll", "jump", "combo", "heavy", "claw", "death", "kill", "strafe", "push", "frost", "thorn", "bloom", "spit", "tumble", "greatclaw", "quake", "pounce", "rake", "aside", "gift", "seeds", "blades", "bladerun", "cuts", "dash", "leap", "swap", "ember", "emberdash", "gear", "rare", "rareblades", "menu", "chest", "drop", "heart", "plantfrost", "plantthorn", "plantbloom", "plantember", "plantgale", "clothes", "gale", "dart", "butt", "gust", "paw", "roar", "leaps", "fall", "pincer", "sting", "snap", "burrow", "coals", "scour", "scythe", "stoop", "shards", "upheaval", "cast-frost", "cast-thorn", "cast-bloom", "cast-ember", "cast-gale", "knife-frost", "knife-thorn", "knife-bloom", "knife-ember", "knife-gale", "reap", "fell", "twin", "bristle", "stomp", "maul", "lash", "crush", "wake", "peck", "wingsweep", "trample", "toll", "halo", "swat", "drink", "topple-elder", "topple-stalker", "topple-lion", "topple-mantis", "strider-claw", "strider-leap", "strider-coals", "glide", "glidebank", "glideopen", "climb", "stride", "sword-stand", "sword-ready", "sword-walk", "sword-run", "sword-cuts", "sword-guard", "sword-parry", "sword-riposte", "sword-bash", "sword-roll", "sword-climb", "sword-glide", "knight-frost", "knight-thorn", "knight-bloom", "knight-ember", "knight-gale", "beast-walk", "beast-look", "beast-kneel"];
/// The new blows of the forest and of the clouds, told to whoever makes them like those of the canyon.
const BLOWS: [(Attack, Dweller, f32); 15] = [
    (Attack::Reap, Dweller::Hollow, 2.4),
    (Attack::Fell, Dweller::Hollow, 2.6),
    (Attack::Twin, Dweller::Thistle, 5.0),
    (Attack::Bristle, Dweller::Thistle, 2.4),
    (Attack::Stomp, Dweller::Boulder, 2.6),
    (Attack::Maul, Dweller::Stalker, 2.8),
    (Attack::Lash, Dweller::Elder, 4.2),
    (Attack::Crush, Dweller::Elder, 4.0),
    (Attack::Wake, Dweller::Elder, 5.0),
    (Attack::Peck, Dweller::Crane, 2.6),
    (Attack::Wingsweep, Dweller::Crane, 2.6),
    (Attack::Trample, Dweller::Ram, 2.8),
    (Attack::Toll, Dweller::Bell, 5.0),
    (Attack::Halo, Dweller::Lion, 5.0),
    (Attack::Swat, Dweller::Lion, 4.2),
];

fn told(name: &str) -> Option<(Attack, Dweller, f32)> {
    BLOWS.into_iter().find(|(attack, ..)| format!("{attack:?}").eq_ignore_ascii_case(name))
}

/// The seed of an act that casts its spell.
fn spell_of(act: &str) -> Option<Seed> {
    let (_, seed) = act.split_once('-')?;
    Seed::ALL.into_iter().find(|other| seed.eq_ignore_ascii_case(&format!("{other:?}")))
}

fn act(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut orbit: ResMut<Orbit>,
    mut hero: Single<(&mut Body, &mut Intent, &mut Vitals, &mut Arms), With<Player>>,
    mut foes: Query<(Entity, &mut Body), (With<Foe>, Without<Player>)>,
    acts: Res<Acts>,
    mut menu: ResMut<Menu>,
    place: Res<Place>,
    mut exit: MessageWriter<AppExit>,
) {
    let (angle, yaw) = [("side", 1.45), ("back", 0.35), ("front", 2.75)][capture.view % 3];
    let frame = capture.frame;
    capture.frame += 1;
    let Some(name) = ACTS.iter().filter(|act| acts.0.is_empty() || acts.0.iter().any(|a| a == *act)).nth(capture.view / 3) else {
        if frame == 20 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let (body, intent, vitals, arms) = &mut *hero;
    // The acts of the knight are those of anyone, with a sword and shield.
    let knight = name.starts_with("sword-") || name.starts_with("knight-");
    let whole = *name;
    let name = &name.strip_prefix("sword-").unwrap_or(name);
    // The first one also waits for shaders to compile.
    let ready = if capture.view == 0 { 240 } else { 30 };
    if frame < ready {
        let start = if *name == "fall" { fall_from(&place).0 } else if *name == "chest" { let (at, yaw) = place.0.home().chests[0]; at - Quat::from_rotation_y(yaw) * Vec3::Z * 2.6 } else if *name == "heart" || name.starts_with("plant") { place.0.home().heart_tree + Vec3::new(1.0, 0.0, 4.2) } else if *name == "swap" { place.0.home().rest + Vec3::Z * 1.7 } else { place.0.home().spawn + Vec3::Z * 3.0 };
        let on_ground = |p: Vec3| p.with_y(place.0.terrain.surface(p.x, p.z));
        **body = Body::new(on_ground(start));
        **vitals = Vitals::hero(start);
        if *name == "climb" {
            let (foot, way) = wall_of(&place);
            **body = Body::new(foot);
            body.yaw = sylva_sim::movement::heading(way);
        }
        if name.starts_with("glide") {
            // High over the glade, already in flight, unless it is the opening that is seen.
            body.at.y += 30.0;
            body.before = body.at;
            (body.grounded, body.footing) = (false, 0.0);
            body.gliding = *name != "glideopen";
            body.velocity = Vec3::new(0.0, -2.0, -11.0);
        }
        let magic = matches!(*name, "combo" | "heavy" | "kill" | "frost" | "thorn" | "bloom" | "ember" | "gale");
        let canyon = match *name {
            "pincer" => Some((Dweller::Scorpion, Attack::Pincer, 2.4)),
            "sting" => Some((Dweller::Scorpion, Attack::Sting, 3.0)),
            "snap" => Some((Dweller::Lizard, Attack::Snap, 2.4)),
            "burrow" => Some((Dweller::Lizard, Attack::Burrow, 5.5)),
            "coals" => Some((Dweller::Whirl, Attack::Coals, 5.0)),
            "scour" => Some((Dweller::Whirl, Attack::Scour, 2.4)),
            "scythe" => Some((Dweller::Mantis, Attack::Scythe, 3.6)),
            "stoop" => Some((Dweller::Mantis, Attack::Stoop, 6.0)),
            "shards" => Some((Dweller::Mantis, Attack::Shards, 5.0)),
            "upheaval" => Some((Dweller::Mantis, Attack::Upheaval, 4.5)),
            _ => told(name).map(|(attack, kind, gap)| (kind, attack, gap)),
        };
        let big = matches!(*name, "greatclaw" | "quake" | "pounce" | "leaps" | "roar" | "paw") || canyon.is_some_and(|(kind, ..)| matches!(kind, Dweller::Mantis | Dweller::Elder | Dweller::Lion));
        let big = big || crate::lineup::is_act(name);
        let magic = magic || big || matches!(*name, "dash" | "emberdash") || spell_of(name).is_some();
        let daggers = matches!(*name, "blades" | "bladerun" | "cuts" | "dash" | "leap" | "emberdash" | "rareblades") || name.starts_with("knife-");
        let rare = name.starts_with("rare");
        let gear = |kind| if rare { Gear { kind, rank: Rank::Rare, power: 18, slots: 3, knack: Some(Knack::Winter), temper: None } } else { Gear { slots: 3, ..Gear::worn(kind) } };
        (arms.gear, arms.bag) = if knight { (gear(Weapon::Sword), vec![gear(Weapon::Staff)]) } else if daggers { (gear(Weapon::Daggers), vec![gear(Weapon::Staff)]) } else { (gear(Weapon::Staff), vec![gear(Weapon::Daggers)]) };
        let gap = if let Some(gap) = crate::lineup::gap(name) { gap } else if let Some((.., gap)) = canyon { gap } else if matches!(*name, "roar" | "paw" | "pod") { 3.4 } else if magic || matches!(*name, "spit" | "tumble" | "dart" | "butt" | "gust") { 4.5 } else if *name == "gift" { 2.8 } else if matches!(*name, "guard" | "parry" | "riposte" | "bash") { 1.6 } else { 1.9 };
        if frame == 0 {
            foes.iter().for_each(|(foe, _)| commands.entity(foe).despawn());
            let home = on_ground(start - Vec3::Z * gap);
            if let Some((kind, ..)) = canyon {
                commands.spawn(foe(kind, home, 1)).remove::<Brain>().insert(Intent { face: Some(Vec2::Y), ..default() });
            }
            crate::lineup::enter(name, &mut commands, home);
            match *name {
                "combo" | "heavy" | "kill" | "push" | "frost" | "thorn" | "bloom" | "cuts" | "dash" | "ember" | "emberdash" | "gale" | "cast-frost" | "cast-thorn" | "cast-bloom" | "cast-ember" | "cast-gale" | "knife-frost" | "knife-thorn" | "knife-bloom" | "knife-ember" | "knife-gale" | "knight-frost" | "knight-thorn" | "knight-bloom" | "knight-ember" | "knight-gale" => drop(commands.spawn(foe(Dweller::Hollow, home, 1)).remove::<Brain>()),
                "guard" | "parry" | "riposte" | "bash" => {
                    commands.spawn(foe(Dweller::Hollow, home, 1)).remove::<Brain>().insert(Intent { face: Some(Vec2::Y), ..default() });
                }
                "claw" | "aside" | "spit" | "tumble" | "greatclaw" | "quake" | "pounce" | "rake" | "gift" | "dart" | "butt" | "gust" | "paw" | "roar" | "leaps" => {
                    let kind = match *name {
                        "claw" | "aside" => Dweller::Hollow,
                        "spit" => Dweller::Thistle,
                        "greatclaw" | "quake" => Dweller::Elder,
                        "pounce" | "rake" => Dweller::Stalker,
                        "dart" => Dweller::Crane,
                        "butt" => Dweller::Ram,
                        "gust" => Dweller::Bell,
                        "paw" | "roar" | "leaps" => Dweller::Lion,
                        _ => Dweller::Boulder,
                    };
                    commands.spawn(foe(kind, home, 1)).remove::<Brain>().insert(Intent { face: Some(Vec2::Y), ..default() });
                }
                "seeds" => {
                    let gifts = [Gift::Seed(Seed::Frost), Gift::Seed(Seed::Thorn), Gift::Seed(Seed::Bloom), Gift::Seed(Seed::Ember), Gift::HeartFruit];
                    for (i, gift) in gifts.into_iter().enumerate() {
                        commands.spawn(Fallen::new(gift, on_ground(start + Vec3::new(i as f32 * 0.9 - 1.0, 0.0, -3.2))));
                    }
                }
                "clothes" => {
                    for (i, wear) in Wear::ALL.into_iter().enumerate() {
                        let piece = Piece { charm: (i % 2 == 0).then_some(Charm::ALL[i / 2 % 5]), ..Piece::plain(wear) };
                        commands.spawn(Fallen::new(Gift::Wear(piece), on_ground(start + Vec3::new((i % 4) as f32 * 1.1 - 1.6, 0.0, -1.7 - (i / 4) as f32 * 1.4))));
                    }
                }
                "pod" => drop(commands.spawn(Sprout::new(HOME, Seed::Ember, home))),
                "heart" => drop(commands.spawn(Fallen::new(Gift::HeartSeed, on_ground(start - Vec3::Z * 1.6)))),
                "gear" => {
                    for (i, rank) in [Rank::Worn, Rank::Fine, Rank::Rare].into_iter().enumerate() {
                        for (row, kind) in Weapon::HELD.into_iter().enumerate() {
                            let gift = Gift::Gear(Gear { kind, rank, power: 12, slots: 1, knack: (rank == Rank::Rare).then_some(Knack::Reaper), temper: None });
                            commands.spawn(Fallen::new(gift, on_ground(start + Vec3::new(i as f32 * 1.1 - 1.1, 0.0, -1.7 - row as f32 * 1.6))));
                        }
                    }
                }
                _ => {}
            }
        }
        for (_, mut foe) in &mut foes {
            foe.at = on_ground(start - Vec3::Z * gap);
            foe.yaw = PI;
        }
        let yaw = if *name == "climb" { sylva_sim::movement::heading(wall_of(&place).1) + [0.8, 0.25, -0.8][capture.view % 3] } else { yaw };
        *orbit = Orbit { yaw, pitch: -0.12, distance: if name.starts_with("glide") { 5.2 } else if *name == "climb" { 4.5 } else if name.starts_with("plant") { 11.0 } else if crate::trackviews::is_act(name) { 10.0 } else if big { 9.0 } else if gap > 2.0 { 5.5 } else { 3.6 }, ..default() };
        return;
    }
    let since = frame - ready;
    let warm = 24;
    if *name == "menu" {
        // In, across the bag, a press, another page, back, and out.
        match since.wrapping_sub(warm) {
            0 => (menu.page, menu.focus) = (Some(Page::Bag), 1),
            36 => menu.focus = 4,
            48 => (menu.page, menu.focus) = (Some(Page::Pause), 0),
            76 => (menu.page, menu.focus) = (Some(Page::Settings), 0),
            104 => menu.page = None,
            _ => {}
        }
    }
    intent.walk = if matches!(*name, "stand" | "pod" | "seeds" | "blades" | "cuts" | "dash" | "leap" | "swap" | "emberdash" | "gear" | "rare" | "rareblades" | "menu" | "chest" | "drop" | "heart" | "plantfrost" | "plantthorn" | "plantbloom" | "plantember" | "plantgale" | "clothes" | "drink" | "guard" | "parry" | "riposte" | "bash") { Vec2::ZERO } else { Vec2::NEG_Y };
    if matches!(*name, "combo" | "heavy" | "claw" | "death" | "kill" | "push" | "frost" | "thorn" | "bloom" | "ember" | "spit" | "tumble" | "greatclaw" | "quake" | "pounce" | "rake" | "gift" | "gale" | "dart" | "butt" | "gust" | "paw" | "roar" | "leaps") {
        intent.walk = Vec2::ZERO;
    }
    if crate::lineup::is_act(name) {
        intent.walk = Vec2::ZERO;
        if since == warm {
            foes.iter().for_each(|(foe, _)| crate::lineup::play(name, &mut commands, foe));
        }
    }
    let spell = spell_of(name);
    if spell.is_some() {
        intent.walk = Vec2::ZERO;
        if since == warm {
            vitals.sap = SAP_MOST;
            intent.cast = Some(0);
        }
    }
    if ["pincer", "sting", "snap", "burrow", "coals", "scour", "scythe", "stoop", "shards", "upheaval"].contains(name) || told(name).is_some() {
        intent.walk = Vec2::ZERO;
    }
    if *name == "fall" {
        intent.walk = fall_from(&place).1;
    }
    // Goes to take what the boulder left.
    if *name == "gift" && (warm + 104..warm + 140).contains(&since) {
        intent.walk = Vec2::NEG_Y;
    }
    if *name == "strafe" {
        (intent.walk, intent.face) = (Vec2::X, Some(Vec2::NEG_Y));
    }
    intent.run = matches!(*name, "run" | "jump" | "bladerun" | "stride");
    if *name == "stride" && since == 0 {
        body.strides = 10.0;
    }
    if name.starts_with("glide") {
        intent.walk = match *name {
            "glidebank" => Vec2::X,
            _ => Vec2::ZERO,
        };
        intent.jump |= *name == "glideopen" && since == warm;
    }
    if *name == "climb" {
        intent.walk = wall_of(&place).1;
    }
    intent.roll |= *name == "roll" && since == warm;
    intent.jump |= *name == "jump" && since == warm;
    intent.jump_held = *name == "jump";
    // Out with the seed of the act before, in with this one.
    let wanted = match *name {
        "frost" => Some(Seed::Frost),
        "thorn" => Some(Seed::Thorn),
        "gale" => Some(Seed::Gale),
        "bloom" => Some(Seed::Bloom),
        "ember" | "emberdash" => Some(Seed::Ember),
        _ => None,
    };
    if since == 0 && *name != "gift" {
        Seed::ALL.into_iter().filter(|seed| !arms.found.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| arms.found.toggle(seed));
    }
    if *name == "seeds" {
        intent.plant = Seed::ALL.into_iter().find(|seed| !arms.seeds.has(*seed));
    } else if since < 8 {
        intent.plant = Seed::ALL.into_iter().find(|seed| arms.seeds.has(*seed) != (wanted.or(spell) == Some(*seed)));
    }
    if *name == "aside" && since == warm - 1 {
        for (foe, ..) in &foes {
            commands.entity(foe).insert(Intent { roll: true, walk: Vec2::X, ..default() });
        }
    }
    intent.look = Some(if *name == "fall" { fall_from(&place).1 } else if *name == "climb" { wall_of(&place).1 } else { Vec2::NEG_Y });
    if name.starts_with("plant") && since == warm {
        arms.hearts = 1;
        intent.grow = Seed::ALL.into_iter().find(|seed| name[5..].eq_ignore_ascii_case(&format!("{seed:?}")));
    }
    intent.attack |= (matches!(*name, "push" | "pod") || wanted.is_some() && *name != "emberdash") && since == warm;
    intent.heavy |= wanted.is_some() && *name != "emberdash" && since == warm + 30;
    intent.heavy_held = *name == "heavy" && since < warm + 80;
    if *name == "drop" && since == warm - 1 {
        arms.bag.push(Gear { rank: Rank::Fine, power: 14, ..Gear::worn(Weapon::Staff) });
    }
    if *name == "drop" && since == warm {
        intent.toss = Some(Own::Gear(arms.bag.len() - 1));
    }
    intent.reach_out |= *name == "drop" && since == warm + 120;
    intent.reach_out |= *name == "gift" && since == warm + 142;
    if *name == "swap" && since == warm {
        intent.hold = Some(Own::Gear(0));
    }
    // Charged for the leap, not for the dash, which goes on with cuts in the back.
    intent.heavy |= matches!(*name, "dash" | "leap" | "emberdash") && since == warm;
    intent.heavy_held |= *name == "leap" && since < warm + 50;
    // Drawn and walking: as in a fight.
    if *name == "ready" {
        body.quiet = 0.0;
    }
    if matches!(*name, "guard" | "parry" | "riposte" | "bash") {
        body.quiet = 0.0;
        // The hollow's claw lands some 46 ticks after it is asked for.
        if *name != "guard" && since == warm {
            for (foe, _) in &foes {
                commands.entity(foe).insert(Intent { face: Some(Vec2::Y), attack: true, ..default() });
            }
        }
        let raised = if matches!(*name, "parry" | "riposte") { warm + 40 } else { warm };
        intent.heavy |= since == raised;
        intent.heavy_held = since >= raised && since < if *name == "guard" { warm + 80 } else if *name == "parry" { warm + 100 } else if *name == "bash" { warm + 72 } else { warm + 58 };
    }
    intent.attack |= *name == "dash" && since > warm + 20 && since % 10 == 0 && since < warm + 60;
    intent.attack |= *name == "cuts" && since >= warm && since % 8 == 0 && since < warm + 40;
    intent.attack |= *name == "combo" && since >= warm && since % 12 == 0 && since < warm + 50;
    intent.heavy |= matches!(*name, "heavy" | "kill" | "gift") && since == warm;
    if matches!(*name, "kill" | "gift") && since == 0 {
        commands.insert_resource(Luck::ripe());
        for (foe, body) in &foes {
            let mut weak = Vitals::foe(body.at, 72.0, 25.0);
            weak.health = 5.0;
            commands.entity(foe).insert(weak);
        }
    }
    if matches!(*name, "claw" | "spit" | "tumble" | "greatclaw" | "quake" | "pounce" | "rake" | "dart" | "butt" | "gust" | "paw" | "roar" | "leaps") && since == warm - 1 {
        for (foe, _) in &foes {
            commands.entity(foe).insert(Intent { face: Some(Vec2::Y), attack: !matches!(*name, "quake" | "pounce" | "roar" | "leaps"), heavy: matches!(*name, "quake" | "pounce" | "roar" | "leaps"), ..default() });
        }
    }
    // Those of the canyon are told which attack to make.
    let art = [Attack::Pincer, Attack::Sting, Attack::Snap, Attack::Burrow, Attack::Coals, Attack::Scour, Attack::Scythe, Attack::Stoop, Attack::Shards, Attack::Upheaval].into_iter().find(|attack| format!("{attack:?}").eq_ignore_ascii_case(name)).or(told(name).map(|(attack, ..)| attack));
    if let Some(art) = art
        && since == warm - 1
    {
        for (foe, _) in &foes {
            commands.entity(foe).insert(Intent { face: Some(Vec2::Y), attack: true, art: Some(art), ..default() });
        }
    }
    // The second swipe is asked for during the first.
    if *name == "rake" && since == warm + 20 {
        for (foe, _) in &foes {
            commands.entity(foe).insert(Intent { face: Some(Vec2::Y), attack: true, ..default() });
        }
    }
    // So is the second of a pair.
    let second = match *name {
        "twin" => Some(Attack::Respit),
        "peck" => Some(Attack::Redart),
        _ => None,
    };
    if let Some(art) = second
        && since == warm + 20
    {
        for (foe, _) in &foes {
            commands.entity(foe).insert(Intent { face: Some(Vec2::Y), attack: true, art: Some(art), ..default() });
        }
    }
    if *name == "drink" && since == warm {
        (vitals.health, intent.drink) = (40.0, true);
    }
    if *name == "death" && since == warm {
        vitals.health = 0.0;
    }
    let every = match *name {
        "roll" | "jump" | "combo" | "push" | "dash" | "swap" | "emberdash" => 4,
        "heavy" | "frost" | "thorn" | "bloom" | "ember" | "leap" | "gale" | "pod" => 6,
        "claw" | "aside" | "spit" | "pounce" | "rake" => 6,
        "tumble" | "greatclaw" | "quake" | "gift" | "dart" | "butt" | "gust" | "paw" | "roar" | "leaps" => 9,
        "pincer" | "sting" | "snap" | "coals" | "scour" | "scythe" => 6,
        "burrow" | "stoop" | "shards" | "upheaval" => 8,
        "fall" => 10,
        _ if crate::lineup::is_act(name) => 7,
        "death" => 11,
        "kill" => 8,
        "menu" => 2,
        "chest" | "drop" => 8,
        "heart" => 12,
        "drink" => 6,
        "plantfrost" | "plantthorn" | "plantbloom" | "plantember" | "plantgale" => 15,
        _ if spell.is_some() => 4,
        "twin" | "peck" => 6,
        "wake" => 14,
        _ if told(name).is_some() => 8,
        "glide" | "glidebank" => 7,
        "glideopen" => 3,
        "climb" => 8,
        _ => 3,
    };
    if since >= warm && (since - warm) % every == 0 {
        let shot = (since - warm) / every;
        if shot == match *name { _ if crate::lineup::is_act(name) => 20, "roll" | "claw" => 14, "spit" | "tumble" | "greatclaw" | "quake" | "pounce" | "rake" | "gift" | "leaps" | "roar" | "fall" | "pod" => 24, "pincer" | "sting" | "snap" | "coals" | "scour" | "scythe" | "burrow" | "stoop" | "shards" | "upheaval" => 22, "heavy" | "frost" | "thorn" | "bloom" | "ember" => 16, "cuts" if whole.starts_with("sword-") => 34, "menu" => 56, "plantfrost" | "plantthorn" | "plantbloom" | "plantember" | "plantgale" => 24, "chest" => 24, "drink" => 14, "combo" | "death" | "kill" | "cuts" | "dash" | "emberdash" => 24, _ if spell.is_some() => 20, _ if told(name).is_some() => 22, "climb" => 16, "guard" => 14, "parry" | "riposte" | "bash" => 30, _ => 10 } {
            capture.view += 1;
            capture.frame = 0;
            return;
        }
        let path = capture.folder.join(format!("{whole}-{angle}-{shot:02}.png"));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    }
}

/// High ground about 200 m from the first draft, and the way to look at it.
fn far_from_draft(land: &Terrain) -> (Vec2, f32) {
    let draft = land.drafts(RegionId::new(0, -1))[0].at.xz();
    let height = |p: Vec2| land.surface(p.x, p.y);
    // Where the least stands in the way.
    let clear = |at: Vec2| height(at) - (3..19).map(|i| height(at.lerp(draft, i as f32 / 20.0))).fold(f32::MIN, f32::max);
    let at = (0..72).map(|i| draft + Vec2::from_angle(i as f32 * TAU / 72.0) * 190.0).filter(|p| height(*p) > 17.0).max_by(|a, b| clear(*a).total_cmp(&clear(*b))).unwrap_or(draft);
    let way = draft - at;
    (at, (-way.x).atan2(-way.y))
}

/// What some views need of flasks and lights, once the hero is set.
fn stake(capture: Res<Capture>, place: Res<Place>, mut heroes: Query<(&mut Flasks, &mut Vitals, &Body, &mut sylva_sim::fight::Fighter), With<Player>>, mut remnants: ResMut<Remnants>) {
    let named = |view: &&View| capture.only.is_empty() || capture.only.iter().any(|name| name == view.name);
    let Some(name) = AFAR.iter().map(|(_, view)| view).chain(CANYON).chain(crate::damp::VIEWS).chain(crate::laws::VIEWS).chain(crate::trials::VIEWS).chain(VIEWS).filter(named).nth(capture.view).map(|view| view.name) else { return };
    let Ok((mut flasks, mut vitals, body, mut fighter)) = heroes.single_mut() else { return };
    flasks.used = 0;
    if name.starts_with("r-") {
        crate::row::stake(name, &mut flasks, &mut fighter);
    }
    remnants.0.clear();
    if name == "19-flask" {
        flasks.used = 1;
        (vitals.health_most, vitals.health) = (140.0, 45.0);
    }
    let far = match name {
        "19-light" => 5.0,
        "19-light-far" => 55.0,
        _ => return,
    };
    let at = body.at.xz() - Vec2::new(0.12f32.sin(), 0.12f32.cos()) * far;
    remnants.0.insert(0, Remnant { at: Vec3::new(at.x, place.0.terrain.surface(at.x, at.y), at.y), sap: 40.0, hearts: 1 });
}

fn aim_at_image(mut commands: Commands, capture: Res<Capture>, camera: Single<Entity, With<Camera3d>>) {
    commands.entity(*camera).insert(RenderTarget::Image(capture.target.clone().into()));
}

fn run(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut orbit: ResMut<Orbit>,
    // Not the friend of the views of playing together.
    mut hero: Single<(&mut Body, &mut Intent, &mut Vitals, &mut Arms), (With<Player>, Without<Identity>)>,
    (mut menu, mut notices, mut settings): (ResMut<Menu>, ResMut<Notices>, ResMut<Settings>),
    (place, stream, mut chart, mut regions, mut clock, mut usual): (Res<Place>, Res<Stream>, ResMut<Chart>, ResMut<Regions>, ResMut<Clock>, Local<Option<Clock>>),
    (time, mut tame, passes): (Res<Time<Real>>, ResMut<Tame>, Res<DiagnosticsStore>),
    seen: Single<&VisibleEntities>,
    brains: Query<Entity, With<Brain>>,
    foes: Query<(Entity, &Body, &Foe), Without<Player>>,
    mut lock: ResMut<Lock>,
    meshes: Query<(&Mesh3d, Option<&Triangles>)>,
    shapes: Res<Assets<Mesh>>,
    mut exit: MessageWriter<AppExit>,
) {
    let frame = capture.frame;
    capture.frame += 1;
    // Nothing is judged before all of it stands.
    if frame == 3 && !stream.is_ready() {
        capture.frame = 3;
        return;
    }
    let view = Capture::views(&capture.only).nth(capture.view);
    let Some(view) = view else {
        let heaviest = capture.only.is_empty() || capture.only.iter().any(|name| name == HEAVIEST);
        // `SYLVA_TIME=1` counts the frames of the last view named, whichever it is.
        if !heaviest && std::env::var_os("SYLVA_TIME").is_none() {
            if frame == 20 {
                exit.write(AppExit::Success);
            }
            return;
        }
        // Last view stays up while we count frames: calm first, then in the elder's quake, which
        // is the heaviest moment there is.
        let counted = |started: f64| (time.elapsed_secs_f64() - started) / MEASURE as f64 * 1000.0;
        match frame {
            20 => capture.started = time.elapsed_secs_f64(),
            f if f == 20 + MEASURE => {
                println!("{:.1} ms per frame at {}x{}", counted(capture.started), SIZE.x, SIZE.y);
                tell_passes(&passes);
                if !heaviest {
                    exit.write(AppExit::Success);
                    return;
                }
                for (foe, _, _) in foes.iter().filter(|(_, _, foe)| foe.0 == Dweller::Elder) {
                    commands.entity(foe).insert(Intent { face: Some(Vec2::Y), heavy: true, ..default() });
                }
            }
            f if f == 100 + MEASURE => capture.started = time.elapsed_secs_f64(),
            f if f == 100 + MEASURE + 40 => {
                let path = capture.folder.join("quake.png");
                commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
            }
            f if f == 100 + MEASURE * 2 => {
                println!("{:.1} ms per frame in a quake", counted(capture.started));
                exit.write(AppExit::Success);
            }
            _ => {}
        }
        return;
    };
    // Those of spells are played out in `stage.rs`.
    if stage::is_scene(view.name) {
        return;
    }
    let (body, intent, vitals, arms) = &mut *hero;
    if frame == 0 {
        let usual = *usual.get_or_insert(*clock);
        let named = |hour: &str| view.name.ends_with(hour);
        *clock = match () {
            _ if named("late-rain") => Clock { held: Some(1.0), ..Clock::at(0.0) },
            _ if named("rain") => Clock { held: Some(1.0), ..usual },
            _ if named("dusk") => Clock { played: Clock::at(0.82).played, ..usual },
            _ if view.name.starts_with("caravan-night") || view.name.starts_with("tower-night") || view.name.starts_with("tracks-night") || view.name.starts_with("shrine-night") => Clock::at(0.88),
            _ if named("night") => Clock { played: Clock::at(0.0).played, ..usual },
            _ => usual,
        };
    }
    if frame == 0 {
        let afar = AFAR.iter().find(|(_, other)| other.name == view.name).map(|(region, _)| place.0.terrain.heart(*region));
        let from = match view.name {
            "24-cloud-border" | "26-border-dusk" | "27-border-night" | "28-border-rain" => fall_from(&place).0.xz(),
            _ if afar.is_some() => afar.unwrap_or_default(),
            "10-rest" => place.0.home().rest.xz(),
            "11-chest" => place.0.home().chests[0].0.xz(),
            "17-plant" => place.0.home().heart_tree.xz(),
            // Beside what a planted seed brings out of the ground: only there once something grows.
            "60-sprout" => place.0.home().sprouts[3].xz(),
            "61-sprouts" => place.0.home().sprouts[0].xz(),
            _ => Vec2::ZERO,
        };
        // Places are looked at from where one comes in.
        let of = |name: &str| view.name.contains(name);
        let kind = match () {
            _ if of("camp") || of("smoke") => Some(FindKind::Camp),
            _ if of("lanterns") => Some(FindKind::Lanterns),
            _ if of("spring") => Some(FindKind::Spring),
            _ if of("waystone") || of("told") => Some(FindKind::Waystone),
            _ => None,
        };
        let find = place.0.home().finds.iter().rev().find(|find| Some(find.kind) == kind);
        let (at, turned) = find.map_or((from + view.at, view.yaw), |find| {
            let way = match find.kind {
                FindKind::Camp => Vec2::from_angle(find.yaw + 10.9 * TAU / 11.0),
                _ => Vec2::new(-find.yaw.sin(), -find.yaw.cos()),
            };
            (find.at.xz() + way * view.at.y + way.perp() * view.at.x, { let to = way * view.at.y + way.perp() * view.at.x * 0.4; to.x.atan2(to.y) })
        });
        let (at, turned) = if CANYON.iter().any(|other| other.name == view.name) { canyon_spot(&place.0.terrain, view) } else { (at, turned) };
        let (at, turned) = if view.name == "30-draft-far" { far_from_draft(&place.0.terrain) } else { (at, turned) };
        let high = crate::heights::spot(&place.0.terrain, view.name).or_else(|| crate::countries::spot(&place.0.terrain, view.name)).or_else(|| crate::detourviews::spot(&place.0.terrain, view.name)).or_else(|| crate::trackviews::spot(&place.0.terrain, view.name)).or_else(|| crate::shrine::spot(&place.0.terrain, view.name)).or_else(|| crate::places::spot(&place.0.terrain, view.name)).or_else(|| crate::goal::spot(&place.0, view.name)).or_else(|| crate::damp::spot(&place.0.terrain, view)).or_else(|| crate::laws::spot(&place.0.terrain, view.name)).or_else(|| crate::trials::spot(&place.0.terrain, view.name)).or_else(|| crate::named::spot(&place.0, view.name));
        let (at, turned) = high.map_or((at, turned), |(at, yaw)| (at.xz(), yaw));
        let feet = high.map_or_else(|| place.0.terrain.surface(at.x, at.y), |(at, _)| at.y);
        **body = Body::new(Vec3::new(at.x, feet, at.y));
        *orbit = Orbit { yaw: turned, pitch: view.pitch, distance: view.distance, ..default() };
        if view.name.starts_with("30-draft") {
            regions.reached.insert(RegionId::new(0, -1));
        }
    }
    // What one view asked of a place is not asked of the next.
    if frame == 0 {
        commands.remove_resource::<crate::places::Posed>();
    }
    // Once the temple is there to be asked.
    if frame == 2 && (view.name.starts_with("temple-") || view.name.starts_with("mine-") || view.name.starts_with("mushroom-") || view.name == "bridge-rope") {
        commands.insert_resource(crate::places::Posed(view.name));
    }
    tame.0 = view.name.starts_with('5');
    // Nor in those of the high places.
    if view.name.starts_with('h') || view.name.starts_with("c-") || view.name.starts_with("caravan-") || view.name.starts_with("tower-") || view.name.starts_with("tracks-") || view.name.starts_with("shrine-") || view.name.starts_with("named-") || crate::places::is_view(view.name) {
        regions.reached.extend(place.0.terrain.regions_near(body.at.xz(), 900.0));
    }
    // No word of having arrived there, which would hide half the view.
    if CANYON.iter().any(|other| other.name == view.name) {
        let canyon = place.0.terrain.first_canyon();
        regions.reached.insert(canyon);
        match Seed::ALL.into_iter().find(|seed| view.name.ends_with(&format!("-{seed:?}").to_lowercase())) {
            Some(seed) => regions.plant(canyon, seed),
            None => regions.forget(canyon),
        }
    }
    if crate::damp::VIEWS.iter().any(|other| other.name == view.name) {
        let hollow = place.0.terrain.first_hollow();
        regions.reached.extend(place.0.terrain.regions_near(body.at.xz(), 900.0));
        match crate::damp::planted(view.name) {
            Some(seed) => regions.plant(hollow, seed),
            None => regions.forget(hollow),
        }
    }
    if frame == 0 {
        menu.page = match view.name {
            "12-weapon" | "12-large" | "13-seed" | "16-clothes" | "16-bag-empty" | "16-bag-compare" | "16-bag-drag" | "16-bag-seed" | "16-bag-lift" | "named-board" => Some(Page::Bag),
            "13-tree" => Some(Page::Tree),
            "14-pause" => Some(Page::Pause),
            "14-invite" | "14-invite-code" => Some(Page::Invite),
            "14-lost" => Some(Page::Lost),
            "15-settings" => Some(Page::Settings),
            "16-keys" => Some(Page::Keys),
            "16-sound" => Some(Page::Sound),
            "17-map" | "17-map-friend" | "46-told-map" | "46-told-region" | "46-told-other" | "88-canyon-map" | "m-map" | "f-map" | "t-map" | "tracks-map" => Some(Page::Map),
            "t-board" => Some(Page::Trial),
            "17-grow" | "17-give" => Some(Page::Grow),
            "18-feats" => Some(Page::Feats),
            "18-skills" | "18-skills-knot" | "18-skills-new" | "18-skills-pick" => Some(Page::Skills),
            "18-skills-book" => Some(Page::Book),
            _ => None,
        };
        let worn = match view.name.trim_end_matches("-back") {
            "16-silk" => &[Wear::SilkHat, Wear::SilkCloak, Wear::SilkBoots][..],
            "16-leather" => &[Wear::LeatherHat, Wear::LeatherCloak, Wear::LeatherBoots],
            "16-bark" => &[Wear::BarkHat, Wear::BarkCloak, Wear::BarkBoots],
            "16-grown" => &[Wear::LotusHat, Wear::RimeCloak],
            "16-grown-late" => &[Wear::CraneHat, Wear::CinderCloak, Wear::BriarBoots],
            // One missing, one worn of another kind.
            "16-clothes" => &[Wear::SilkHat, Wear::BarkCloak, Wear::LeatherBoots, Wear::LeatherHat, Wear::BarkHat, Wear::LotusHat, Wear::SilkCloak, Wear::SilkBoots, Wear::BarkBoots],
            _ => &[],
        };
        arms.outfit = Outfit::default();
        arms.folded.clear();
        // Seen from behind, rare ones. On the board, some of each.
        let mut luck = Luck::new(12);
        let rare = if view.name.ends_with("-back") { 1.0 } else if view.name == "16-clothes" { 0.5 } else { 0.0 };
        worn.iter().for_each(|wear| { arms.receive(luck.sew(*wear, rare)); });
        let rare = Gear { kind: Weapon::Staff, rank: Rank::Rare, power: 17, slots: 3, knack: Some(Knack::Spring), temper: Some((Temper::Heavy, 27)) };
        match view.name {
            // A bag with something in it, and all seeds but one.
            "12-weapon" => {
                let mut luck = Luck::new(3);
                arms.gear = Gear { rank: Rank::Fine, power: 12, slots: 2, temper: Some((Temper::Swift, 9)), ..Gear::worn(Weapon::Staff) };
                arms.bag = vec![rare];
                arms.bag.extend((3..10).map(|_| luck.find(0.3, 0)));
                Seed::ALL.into_iter().filter(|seed| *seed != Seed::Bloom && !arms.found.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| arms.found.toggle(seed));
                for seed in [Seed::Frost, Seed::Ember] {
                    if !arms.seeds.has(seed) {
                        arms.plant(seed);
                    }
                }
                menu.point(15);
                menu.fresh = arms.bag[3..].to_vec();
            }
            "16-clothes" => {
                arms.bag.truncate(1);
                arms.bag[0].kind = Weapon::Daggers;
                menu.sort = crate::menu::Sort::New;
                menu.point(16);
                menu.fresh_clothes = arms.folded[3..].to_vec();
            }
            // Nothing but what a journey begins with.
            "16-bag-empty" => {
                **arms = Arms::hero();
                menu.point(1);
            }
            // A better staff with a knack, pointed at, seeds to carry into it, and clothes on.
            "16-bag-compare" | "16-bag-drag" | "16-bag-seed" | "16-bag-lift" => {
                let mut luck = Luck::new(8);
                **arms = Arms::hero();
                [Seed::Frost, Seed::Ember].into_iter().for_each(|seed| {
                    arms.found.toggle(seed);
                    arms.plant(seed);
                });
                arms.gear = Gear { rank: Rank::Fine, power: 10, slots: 2, temper: Some((Temper::Swift, 9)), ..Gear::worn(Weapon::Staff) };
                [Wear::LeatherHat, Wear::LeatherCloak, Wear::BarkBoots].into_iter().for_each(|wear| arms.receive(luck.sew(wear, 0.0)));
                arms.bag.push(Gear { power: 19, ..rare });
                arms.bag.extend((0..5).map(|_| Gear { kind: Weapon::Staff, ..luck.find(0.3, 1) }));
                [Wear::SilkHat, Wear::BarkCloak, Wear::SilkBoots].into_iter().for_each(|wear| arms.receive(luck.sew(wear, 1.0)));
                menu.sort = crate::menu::Sort::Power;
                menu.point(14);
                match view.name {
                    // A seed on its way to a key, one that waits for its key, and a weapon pulled out.
                    "16-bag-drag" => {
                        menu.point(11);
                        menu.drag(Held::Seed(Seed::Ember), Vec2::new(36.0, -52.0));
                    }
                    "16-bag-seed" => {
                        menu.point(5);
                        menu.picked = Some(Seed::Frost);
                    }
                    "16-bag-lift" => menu.drag(Held::Own(Own::Gear(3)), Vec2::new(-390.0, 60.0)),
                    _ => {}
                }
            }
            "17-notice-wear" => notices.waiting = [Notice::Wear(Piece { gain: 85, charm: Some(Charm::Bramble), ..Piece::plain(Wear::BarkBoots) })].into(),
            "13-seed" => menu.point(8),
            "13-tree" => menu.point(14),
            "14-pause" | "15-settings" | "16-keys" | "16-sound" => menu.point(1),
            "14-invite" | "14-invite-code" | "14-lost" => menu.point(0),
            // After a walk to the north and a little to the east.
            "17-map" | "17-map-friend" | "17-round" => {
                for i in 0..12 {
                    chart.learn(Vec2::new((i as f32 * 0.5).sin() * 60.0, i as f32 * -45.0), 90.0);
                    chart.learn(Vec2::new(i as f32 * 38.0, (i as f32 * 0.6).cos() * 30.0), 70.0);
                }
                chart.fell = Some(Vec3::new(60.0, 0.0, -90.0));
                regions.reached.extend([IVec2::ZERO, IVec2::new(0, -1)]);
                menu.point(4);
                chart.zoom = 2;
            }
            "88-canyon-map" => {
                chart.learn(body.at.xz(), 260.0);
                chart.zoom = 1;
            }
            // A tree that was won at before, to read its score.
            "t-board" | "t-tree" | "t-map" | "t-won" => {
                regions.tamed.insert(IVec2::ZERO);
                regions.reached.insert(IVec2::ZERO);
                regions.best.insert((0, 0), 8);
                match view.name {
                    "t-board" => {
                        use sylva_sim::trials::Hardship;
                        menu.trial = Hardship::Swift.bit() | Hardship::Thirst.bit() | Hardship::Twin.bit();
                        menu.point(6);
                    }
                    "t-map" => {
                        chart.learn(body.at.xz(), 150.0);
                        chart.zoom = 1;
                        menu.point(3);
                    }
                    "t-won" => notices.waiting = [Notice::Tried(true, 12, true)].into(),
                    _ => {}
                }
            }
            "f-map" | "tracks-map" => {
                chart.learn(body.at.xz(), 150.0);
                chart.zoom = 1;
                menu.point(3);
            }
            "17-grow" | "17-give" => {
                menu.giving = view.name == "17-give";
                [Seed::Frost, Seed::Thorn, Seed::Ember].into_iter().filter(|seed| !arms.found.has(*seed)).collect::<Vec<_>>().into_iter().for_each(|seed| arms.found.toggle(seed));
                menu.point(3);
                menu.sure = Some(Seed::Frost);
            }
            "45-told" => notices.waiting = [Notice::Told].into(),
            "46-told-map" => {
                chart.learn(body.at.xz(), 150.0);
                chart.zoom = 1;
                regions.read.insert(IVec2::ZERO);
            }
            // A neighbour's heart-tree pointed at, to read what its region holds.
            "46-told-region" | "46-told-other" => {
                chart.learn(body.at.xz(), 150.0);
                chart.zoom = 3;
                regions.reached.insert(IVec2::ZERO);
                regions.read.insert(IVec2::ZERO);
                menu.focus = if view.name == "46-told-region" { 4 } else { 5 };
            }
            "17-notice" => notices.waiting = [Notice::Seed(Seed::Ember)].into(),
            "12-large" => {
                let mut luck = Luck::new(4);
                arms.bags = 2;
                let kind = arms.gear.kind;
                arms.bag.extend((0..31).map(|_| Gear { kind, ..luck.find(0.3, 2) }));
                menu.point(20);
                menu.row = 2;
                arms.outfit = Outfit::default();
            }
            "17-crowd" => notices.waiting = [Notice::Wear(Piece::plain(Wear::BarkBoots))].into(),
            "17-notice-bag" => notices.waiting = [Notice::Bag(30)].into(),
            "17-notice-reached" => notices.waiting = [Notice::Reached(Some(sylva_worldgen::Character::StoneArches), 2)].into(),
            "18-notice-gear" => notices.waiting = [Notice::Gear(rare)].into(),
            _ => {}
        }
    }
    if frame == 0 {
        settings.map_corner = true;
        settings.moments = tips::ALL_MOMENTS;
        settings.goals = view.name == "n-goal";
        settings.taught = match view.name {
            "17-notice" | "17-crowd" => 0,
            "10-rest" => 2,
            _ => tips::COUNT,
        };
    }
    intent.reach_out |= view.name == "11-chest" && frame == 30;
    // Those of the canyon are set before the camera. The mantis of the last view fights for real,
    // wounded enough to open its vents.
    let posed = match view.name {
        "75-scorpion" => Some((Dweller::Scorpion, Vec2::new(0.6, -3.2))),
        "76-lizard" => Some((Dweller::Lizard, Vec2::new(0.6, -2.8))),
        "77-whirl" => Some((Dweller::Whirl, Vec2::new(0.6, -3.2))),
        "78-mantis" => Some((Dweller::Mantis, Vec2::new(0.8, -5.5))),
        "79-vents" => Some((Dweller::Mantis, Vec2::new(-1.0, -5.0))),
        "89-roots" => Some((Dweller::Elder, Vec2::new(-1.0, -5.0))),
        "29-cloud-lion" => Some((Dweller::Lion, Vec2::new(-1.0, -5.0))),
        "m-puffball" => Some((Dweller::Puffball, Vec2::new(0.6, -3.0))),
        "m-shellcap" => Some((Dweller::Shellcap, Vec2::new(0.6, -3.0))),
        "m-glimmer" => Some((Dweller::Glimmer, Vec2::new(0.6, -3.0))),
        "m-lure" => Some((Dweller::Glimmer, Vec2::new(3.2, -5.5))),
        "m-spores" => Some((Dweller::Puffball, Vec2::new(1.0, -6.0))),
        "m-guardian" => Some((Dweller::Moth, Vec2::new(0.8, -5.0))),
        "m-guardian-dark" => Some((Dweller::Moth, Vec2::new(0.8, -5.0))),
        _ => None,
    };
    // Not at once: those of the region are only just there, and are still being dressed.
    if let Some((kind, offset)) = posed
        && frame == 8
    {
        foes.iter().for_each(|(entity, ..)| commands.entity(entity).despawn());
        let at = body.at.xz() + offset;
        let at = Vec3::new(at.x, place.0.terrain.surface(at.x, at.y), at.y);
        let mut posed = commands.spawn(foe(kind, at, 1));
        // Turned a little aside, to show its shape.
        let towards = (-offset).normalize();
        posed.insert(Body { yaw: (-towards.x).atan2(-towards.y) + 0.6, ..Body::new(at) });
        if fights(view.name) {
            let mut vitals = Vitals::foe(at, 480.0, 180.0);
            vitals.health = 180.0;
            posed.insert(vitals);
        }
    }
    if frame == 1 {
        let ground = |at: Vec2| place.0.terrain.surface(at.x, at.y);
        if matches!(view.name, "90-elites" | "91-elites" | "m-elites" | "92-roles" | "93-strider-night" | "94-fallen") {
            foes.iter().for_each(|(entity, ..)| commands.entity(entity).despawn());
            crate::lineup::stage(view.name, &mut commands, body.at, ground);
        }
    }
    // Enemies only pose.
    for foe in brains.iter().filter(|_| !fights(view.name)) {
        commands.entity(foe).remove::<Brain>();
    }
    **vitals = Vitals::hero(body.at);
    lock.0 = None;
    if view.name.starts_with("r-") {
        crate::row::stage(view.name, vitals, arms);
    }
    if view.name == "5-fight" {
        (vitals.health_most, vitals.health, vitals.stamina) = (140.0, 92.0, 45.0);
        lock.0 = foes.iter().min_by(|a, b| a.1.at.distance(body.at).total_cmp(&b.1.at.distance(body.at))).map(|(foe, ..)| foe);
    }
    intent.walk = view.walk;
    // The first view also waits for shaders to compile.
    let settle = if capture.view == 0 || view.name == "50-herd" || view.name == "79-vents" { SETTLE * 6 } else if fights(view.name) { SETTLE * 14 } else { SETTLE };
    if frame == settle {
        let triangles = |(mesh, known): (&Mesh3d, Option<&Triangles>)| known.map_or_else(|| shapes.get(&mesh.0).and_then(Mesh::indices).map_or(0, |i| i.len() / 3), |known| known.0);
        let drawn = seen.get(TypeId::of::<Mesh3d>());
        println!(
            "{}: {} of {} objects in view, {} of {} thousand triangles",
            view.name,
            drawn.len(),
            meshes.iter().len(),
            meshes.iter_many(drawn).flatten().map(triangles).sum::<usize>() / 1000,
            meshes.iter().map(triangles).sum::<usize>() / 1000,
        );
        let path = capture.folder.join(format!("{}.png", view.name));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
    } else if frame == settle + 10 {
        capture.view += 1;
        capture.frame = 0;
    }
}
