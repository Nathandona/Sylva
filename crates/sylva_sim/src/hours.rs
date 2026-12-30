//! Day, night and rain. Everyone shares one clock, and the weather follows from it, the seed and
//! the region, so co-op only has to agree on the time. Only the strider
//! of the night (`night.rs`) makes the hour part of the rules.

use bevy_ecs::prelude::*;
use bevy_time::Time;
use sylva_worldgen::{RegionId, noise::{smoothstep, value}};

/// Seconds of play from one morning to the next.
pub const DAY: f64 = 24.0 * 60.0;
/// The first game starts here, as a share of the day: 0 is midnight.
const MORNING: f64 = 0.34;
const DAWN: f64 = 0.25;
/// How far from midnight the night ends, and how long it takes, as shares of the day. Less than a
/// third of the day is dark.
const DARK: f32 = 0.13;
const TURNING: f32 = 0.1;
/// Seconds between two moments at which the weather may change its mind, and the first dry ones.
const SPELL: f64 = 150.0;
const DRY_START: f64 = 240.0;

#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Clock {
    /// Seconds played in this world.
    pub played: f64,
    /// Rain that stays as it is, to try it.
    pub held: Option<f32>,
}

impl Clock {
    /// Later today or tomorrow, at this share of the day.
    pub fn at(share: f64) -> Self {
        Self { played: (share - MORNING).rem_euclid(1.0) * DAY, held: None }
    }

    /// Which day this is: it turns as the sun comes up.
    pub fn day(&self) -> u32 {
        (self.played / DAY + MORNING - DAWN).max(0.0) as u32
    }

    /// Which night this is, or the next one: it turns at noon.
    pub fn night(&self) -> u32 {
        (self.played / DAY + MORNING + 0.5) as u32
    }

    /// 0 in daylight, 1 when the sun is on the horizon, 2 at night.
    pub fn dark(&self) -> f32 {
        let share = (self.played / DAY + MORNING).rem_euclid(1.0) as f32;
        let from_midnight = share.min(1.0 - share);
        2.0 * (1.0 - ((from_midnight - DARK) / TURNING).clamp(0.0, 1.0))
    }

    /// How hard it rains there, 0 to 1. Dry about three quarters of the time.
    pub fn rain(&self, seed: i32, region: RegionId) -> f32 {
        if let Some(rain) = self.held {
            return rain;
        }
        // One line of noise per region, which wraps long before numbers get too large.
        let spell = (self.played / SPELL).rem_euclid(4096.0) as f32;
        let line = (region.x * 31 + region.y * 57) as f32;
        let clouds = value(spell, line, seed.wrapping_add(9001));
        smoothstep(0.62, 0.86, clouds) * smoothstep(0.0, 60.0, (self.played - DRY_START) as f32)
    }
}

pub(crate) fn tick(time: Res<Time>, mut clock: ResMut<Clock>) {
    clock.played += time.delta_secs_f64();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_showers_come_and_go() {
        assert_eq!(Clock::default().dark(), 0.0, "a new game starts in daylight");
        assert_eq!(Clock::at(0.5).dark(), 0.0);
        assert_eq!(Clock::at(0.0).dark(), 2.0);
        let every = 5.0;
        let moments: Vec<Clock> = (0..(DAY * 12.0 / every) as i32).map(|i| Clock { played: i as f64 * every, held: None }).collect();
        let share = |of: &dyn Fn(&Clock) -> bool| moments.iter().filter(|clock| of(clock)).count() as f32 / moments.len() as f32;
        let night = share(&|clock| clock.dark() > 1.5);
        assert!((0.2..0.36).contains(&night), "dark {night} of the time");
        for region in [RegionId::new(0, 0), RegionId::new(1, 0), RegionId::new(-3, 5)] {
            let wet = share(&|clock| clock.rain(7, region) > 0.1);
            assert!((0.12..0.38).contains(&wet), "it rains {wet} of the time in {region}");
            assert!(moments.iter().take(48).all(|clock| clock.rain(7, region) == 0.0), "dry at first");
        }
        // Never from one moment to the next.
        for pair in moments.windows(2) {
            assert!((pair[0].dark() - pair[1].dark()).abs() < 0.1);
            assert!((pair[0].rain(7, RegionId::ZERO) - pair[1].rain(7, RegionId::ZERO)).abs() < 0.35, "a shower comes gently");
        }
    }
}
