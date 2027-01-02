//! The wind. Everything it moves asks here: grass, trees, smoke, embers, ash, petals, clouds.
//!
//! A steady breeze blows to the right and slowly veers. Gusts roll over the land in slanted fronts,
//! one every few seconds, strong in some places and missing others. What the wind does follows
//! from the place and the time alone, so a petal, the grass under it and the smoke behind it all
//! feel the same gust at the same moment.

use bevy::prelude::*;

/// Speed of the breeze, and what the strongest gust adds to it, in world units a second.
pub(super) const BREEZE: f32 = 13.0;
const GUST: f32 = 62.0;
/// Seconds from one gust to the next.
const GUST_EVERY: f32 = 5.5;
/// How fast a front crosses the land, in world units a second.
pub(super) const GUST_SPEED: f32 = 170.0;
/// Seconds a gust takes to rise, and to lose two thirds of its strength again.
const GUST_RISES: f32 = 0.45;
const GUST_FADES: f32 = 0.75;
/// How far a front leans: it reaches the north of a place later than its south.
const FRONT_SLANT: f32 = 0.4;
/// Width of the strong and weak stretches of a front, in world units.
const FRONT_STRETCH: f32 = 170.0;

/// The way the wind blows now, one unit long.
pub(super) fn heading(seconds: f32) -> Vec2 {
    let veer = 0.13 * (seconds * 0.11).sin() + 0.09 * (seconds * 0.043 + 1.0).sin() - 0.05;
    Vec2::from_angle(veer)
}

/// How hard a gust blows at a place, from 0, none, to 1.
pub(super) fn gust(at: Vec2, seconds: f32) -> f32 {
    let along = (at.x + at.y * FRONT_SLANT) / GUST_SPEED;
    let run = (seconds - along) / GUST_EVERY;
    let front = run.floor();
    let since = (run - front) * GUST_EVERY;
    let swell = if since < GUST_RISES {
        let up = since / GUST_RISES;
        up * up * (3.0 - 2.0 * up)
    } else {
        let left = ((GUST_EVERY - since) / (GUST_EVERY - GUST_RISES)).min(1.0);
        (-(since - GUST_RISES) / GUST_FADES).exp() * left
    };
    swell * front_strength(front as i32, (at.y - at.x * FRONT_SLANT) / FRONT_STRETCH)
}

/// Velocity of the air at a place, in world units a second.
pub(super) fn wind(at: Vec2, seconds: f32) -> Vec2 {
    heading(seconds) * (BREEZE + GUST * gust(at, seconds))
}

/// Strength of front number `front` at `across` stretches along its line.
fn front_strength(front: i32, across: f32) -> f32 {
    let stretch = across.floor();
    let part = across - stretch;
    let part = part * part * (3.0 - 2.0 * part);
    let strength = |stretch: f32| scatter(IVec2::new(front, stretch as i32));
    let mixed = strength(stretch).lerp(strength(stretch + 1.0), part);
    // Most gusts can be seen; a few places hardly feel one.
    (mixed * 1.35 - 0.1).clamp(0.0, 1.0)
}

/// An even spread of numbers from 0 to 1, the same one every time for the same cell.
fn scatter(cell: IVec2) -> f32 {
    let mut hash = (cell.x as u32).wrapping_mul(0x9E37_79B1) ^ (cell.y as u32);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x85EB_CA77);
    hash = (hash ^ (hash >> 13)).wrapping_mul(0xC2B2_AE3D);
    (hash >> 16) as f32 / 65_535.0
}

/// Places where the wind holds its breath. Whoever makes one quiet says so in every frame; what is
/// quiet no more lets go at once, and all grass around it is thrown outward.
#[derive(Resource, Debug, Default)]
pub struct Hush {
    quiet: Vec<Vec2>,
    was_quiet: Vec<Vec2>,
    /// Where it was let go, and when in game time.
    snapped: Vec<(Vec2, f32)>,
}

/// How far around it a place is quiet.
const HUSHED_WITHIN: f32 = 120.0;
/// How long the grass stays down once it is let go, and how fast that spreads.
const SNAP_SECONDS: f32 = 0.22;
const SNAP_SPEED: f32 = 700.0;
/// Two places nearer than this are the same one, a frame later.
const SAME: f32 = 12.0;

impl Hush {
    /// Holds the wind at `place` in this frame.
    pub fn hold(&mut self, place: Vec2) {
        self.quiet.push(place);
    }

    /// The gust at `place` with that taken into account.
    pub(super) fn gust(&self, place: Vec2, now: f32, blows: f32) -> f32 {
        let is_thrown = self.snapped.iter().any(|(from, at)| {
            let away = from.distance(place);
            let since = now - at - away / SNAP_SPEED;
            away < HUSHED_WITHIN && (0.0..SNAP_SECONDS).contains(&since)
        });
        let is_near = |from: &Vec2| from.distance_squared(place) < HUSHED_WITHIN * HUSHED_WITHIN;
        if is_thrown {
            1.0
        } else if self.was_quiet.iter().any(is_near) {
            0.0
        } else {
            blows
        }
    }
}

/// Lets go of every place nobody held in the last frame.
pub(super) fn let_go(time: Res<Time>, mut hush: ResMut<Hush>) {
    // Nothing says anything while the game is paused or a blow holds time still.
    if time.delta_secs() <= 0.0 {
        hush.quiet.clear();
        return;
    }
    let now = time.elapsed_secs();
    let hush = &mut *hush;
    for place in &hush.was_quiet {
        if !hush.quiet.iter().any(|held| held.distance(*place) < SAME) {
            hush.snapped.push((*place, now));
        }
    }
    hush.was_quiet = std::mem::take(&mut hush.quiet);
    hush.snapped.retain(|(_, at)| now - at < 0.6);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn a_gust_comes_and_goes_without_a_jump() {
        for place in [
            Vec2::ZERO,
            Vec2::new(-900.0, 300.0),
            Vec2::new(640.0, -170.0),
        ] {
            let mut last = gust(place, 0.0);
            let mut strongest = 0.0_f32;
            for frame in 1..3600 {
                let now = gust(place, frame as f32 * FRAME);
                assert!((0.0..=1.0).contains(&now), "a gust of {now}");
                assert!((now - last).abs() < 0.1, "jumped from {last} to {now}");
                last = now;
                strongest = strongest.max(now);
            }
            assert!(strongest > 0.6, "no real gust in a minute at {place}");
        }
    }

    #[test]
    fn a_front_rolls_downwind() {
        // Along the front's own way its strength stays the same.
        let way = Vec2::new(1.0, FRONT_SLANT);
        let step = way * GUST_SPEED / way.dot(way);
        for start in 0..40 {
            let seconds = 3.0 + start as f32 * 0.37;
            let here = gust(Vec2::new(50.0, -20.0), seconds);
            let there = gust(Vec2::new(50.0, -20.0) + step, seconds + 1.0);
            assert!((here - there).abs() < 0.01, "{here} became {there}");
        }
    }

    #[test]
    fn it_always_blows_to_the_right() {
        for second in 0..2000 {
            let blows = wind(Vec2::new(second as f32, 0.0), second as f32);
            assert!(blows.x >= BREEZE * 0.9, "{blows} at {second} s");
            assert!(blows.y.abs() < blows.x * 0.4, "{blows} at {second} s");
        }
    }

    #[test]
    fn the_wind_stops_and_then_snaps() {
        let mut hush = Hush::default();
        assert_eq!(hush.gust(Vec2::ZERO, 1.0, 0.4), 0.4);
        hush.was_quiet.push(Vec2::ZERO);
        assert_eq!(hush.gust(Vec2::new(20.0, 0.0), 1.0, 0.4), 0.0);
        assert_eq!(hush.gust(Vec2::new(300.0, 0.0), 1.0, 0.4), 0.4);
        hush.was_quiet.clear();
        hush.snapped.push((Vec2::ZERO, 1.0));
        assert_eq!(hush.gust(Vec2::new(20.0, 0.0), 1.1, 0.0), 1.0);
        assert_eq!(hush.gust(Vec2::new(20.0, 0.0), 1.5, 0.0), 0.0);
    }
}
