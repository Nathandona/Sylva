//! Who has been in this world. A hero has an id of their own, and in each world a seat: the
//! number of their `Player`, the same at every visit. What the world keeps for a hero (their
//! light, what waits for them, the seeds they gave) hangs on that number, so that nobody ever
//! gets what was someone else's.

use bevy_ecs::prelude::*;
use bevy_math::Vec3;

/// The most heroes a world remembers. More than will ever come.
const SEATS: usize = 250;

/// What the world keeps of one hero, besides what hangs on their seat number elsewhere.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Seated {
    pub id: u64,
    pub seat: u8,
    pub name: String,
    /// The region of the heart-tree they rest at.
    pub rests: Option<(i32, i32)>,
    /// Heart-seeds they carry, while they are away. Zero while they are here.
    pub hearts: u32,
    /// Where they stood when the line was lost, to come back to. Not kept from one game to the next.
    #[serde(skip)]
    pub stood: Option<Vec3>,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Roster {
    /// The world's own id, by which a hero tells what grew where.
    pub world: u64,
    pub heroes: Vec<Seated>,
}

impl Roster {
    pub fn of(&self, id: u64) -> Option<&Seated> {
        self.heroes.iter().find(|hero| hero.id == id)
    }

    /// The seat of a hero, who takes the next one on their first visit. None when all are taken.
    pub fn seat(&mut self, id: u64, name: &str) -> Option<&mut Seated> {
        if let Some(i) = self.heroes.iter().position(|hero| hero.id == id) {
            self.heroes[i].name = name.into();
            return Some(&mut self.heroes[i]);
        }
        let taken: Vec<u8> = self.heroes.iter().map(|hero| hero.seat).collect();
        let seat = (0..SEATS as u8).find(|seat| !taken.contains(seat))?;
        self.heroes.push(Seated { id, seat, name: name.into(), ..Default::default() });
        self.heroes.last_mut()
    }

    /// Heart-seeds held by those who are away.
    pub fn hearts(&self) -> u32 {
        self.heroes.iter().map(|hero| hero.hearts).sum()
    }
}

/// What a hero brings from other worlds: how far each seed has grown there, and how large a bag
/// they earned. This world adds its own to it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Carried {
    pub grown: [u8; crate::arms::Seed::ALL.len()],
    pub bags: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seat_is_kept_for_good_and_never_shared() {
        let mut roster = Roster::default();
        let seats: Vec<u8> = (10..16).map(|id| roster.seat(id, "Wren").unwrap().seat).collect();
        assert_eq!(seats, [0, 1, 2, 3, 4, 5], "more heroes than can play at once");
        assert_eq!(roster.seat(12, "Ash").unwrap().seat, 2);
        assert_eq!((roster.of(12).unwrap().name.as_str(), roster.heroes.len()), ("Ash", 6));
    }
}
