//! Draws the land from above: `cargo run -p sylva_worldgen --example chart -- out.ppm [metres] [x z]`.
use glam::{Vec2, vec2};
use std::{io::Write, time::Instant};
use sylva_worldgen::{Mat, Site, Terrain, terrain::{CLOUD_LEVEL, WATER_LEVEL}, woods::{RANGE, TILE}};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: f32| args.get(i).and_then(|arg| arg.parse().ok()).unwrap_or(or);
    let (wide, middle) = (number(1, 1600.0), vec2(number(2, 0.0), number(3, -24.0)));
    let land = Terrain { seed: 7 };
    let side = 1000;
    let step = wide / side as f32;
    let mut picture = vec![[0u8; 3]; side * side];
    for (i, pixel) in picture.iter_mut().enumerate() {
        let p = middle + (vec2((i % side) as f32, (i / side) as f32) - side as f32 / 2.0) * step;
        let (height, mat, _) = land.column(p.x, p.y, 0.25);
        let slope = land.height(p.x - 1.0, p.y - 1.0) - height;
        let base = match mat {
            _ if land.shape(p.x, p.y).clouds > 0.5 && height < CLOUD_LEVEL => [245, 240, 230],
            _ if height < WATER_LEVEL => [90, 160, 200],
            Mat::Path => [226, 201, 156],
            Mat::Rock | Mat::RockDark => [150, 170, 175],
            Mat::Moss => [160, 195, 115],
            _ => [120, 175, 135],
        };
        let light = (0.72 + height / 110.0 - slope * 0.13).clamp(0.3, 1.25);
        *pixel = base.map(|c| (c as f32 * light).clamp(0.0, 255.0) as u8);
    }
    let mut dot = |p: Vec2, size: f32, color: [u8; 3]| {
        let at = (p - middle) / step + side as f32 / 2.0;
        let r = (size / step).max(1.0) as i32;
        for z in -r..=r {
            for x in -r..=r {
                let q = at.as_ivec2() + glam::ivec2(x, z);
                if x * x + z * z <= r * r && q.min_element() >= 0 && q.max_element() < side as i32 {
                    picture[q.y as usize * side + q.x as usize] = color;
                }
            }
        }
    };
    let tiles = (wide / 2.0 / TILE) as i32 + 1;
    let started = Instant::now();
    let mut count = 0;
    for z in -tiles..=tiles {
        for x in -tiles..=tiles {
            for tree in land.trees((middle / TILE).floor().as_ivec2() + glam::ivec2(x, z)) {
                count += 1;
                dot(vec2(tree.at.x, tree.at.z), 1.6, [40, 90, 80]);
            }
        }
    }
    println!("{count} trees and rocks, {:?} a square", started.elapsed() / ((2 * tiles + 1) * (2 * tiles + 1)) as u32);
    let cells = (wide / 2.0 / RANGE) as i32 + 1;
    for z in -cells..=cells {
        for x in -cells..=cells {
            if let Some(peak) = land.peak((middle / RANGE).floor().as_ivec2() + glam::ivec2(x, z)) {
                dot(vec2(peak.at.x, peak.at.z), peak.solid().unwrap().radius, [110, 130, 150]);
            }
        }
    }
    for id in land.regions_near(middle, wide * 0.7) {
        let started = Instant::now();
        let site = Site::new(land, id);
        println!("{id} {:?}: {} enemies, {} chests, {:?}", site.biome, site.lairs.len(), site.chests.len(), started.elapsed());
        dot(vec2(site.heart_tree.x, site.heart_tree.z), 9.0, [200, 60, 30]);
        site.lairs.iter().for_each(|(_, at)| dot(vec2(at.x, at.z), 2.4, [240, 60, 30]));
        println!("  {:?}", site.finds.iter().map(|find| (find.kind, find.at.round())).collect::<Vec<_>>());
        site.finds.iter().for_each(|find| dot(vec2(find.at.x, find.at.z), 6.0, [90, 60, 220]));
        site.chests.iter().for_each(|(at, _)| dot(vec2(at.x, at.z), 4.0, [250, 200, 40]));
    }
    let mut file = std::fs::File::create(&args[0]).unwrap();
    write!(file, "P6 {side} {side} 255\n").unwrap();
    file.write_all(&picture.concat()).unwrap();
}
