//! Tending, seen, and barely: a faint, warm light under his hands while he kneels, and once the
//! body is at rest, a few motes that shimmer over it and go out. The blood sinks into the ground,
//! and the grass around comes back.
//!
//! Gold is for this and nothing else in a fight.

use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

use super::lights::{Lights, radius_to_show};
use super::specks::Specks;
use super::stains::{Goes, Stains};
use crate::prelude::*;
use crate::tuning::TEND_BREATHS;

/// How far around it the blood goes into the ground.
const DRINKS_WITHIN: f32 = 62.0;

const PALE: Color = Color::srgb_u32(0xFF_F4CD);
const GOLD: Color = Color::srgb_u32(0xE2_BF7B);

/// How far the glow reaches, and how much more of its own color what lies in its middle shows, in
/// red, green and blue. It is light, so it falls on the knight, the body and the grass alike.
const REACH: f32 = 54.0;
const WARMS: Vec3 = Vec3::new(0.65, 0.36, 0.07);
/// The same as light of its own, for the dark.
const EMBER: Vec3 = Vec3::new(0.3, 0.19, 0.07);
/// How much of it there is from the first moment, and how fast it comes and goes, per second.
const FIRST: f32 = 0.35;
const COMES: f32 = 1.4;
const GOES: f32 = 0.8;

/// A faint, warm light under the hands of whoever kneels. It grows with every breath, swells and
/// sinks with each, and goes out slowly once the body is at rest or he lets go of it.
pub(super) fn glow(
    time: Res<Time>,
    clock: Res<DayClock>,
    mut lights: ResMut<Lights>,
    mut warmth: Local<EntityHashMap<f32>>,
    tending: Query<&Tending>,
    bodies: Query<(&Corpse, &Transform, Option<&Remains>)>,
) {
    for tending in &tending {
        if !tending.is_done() {
            warmth.entry(tending.body).or_insert(0.0);
        }
    }
    let sky = clock.light().to_vec3();
    warmth.retain(|&body, warm| {
        let Ok((corpse, transform, remains)) = bodies.get(body) else {
            return false;
        };
        let kneeling = tending
            .iter()
            .find(|tending| tending.body == body && !tending.is_done());
        let delta_secs = time.delta_secs();
        let mut swell = 1.0;
        if let Some(tending) = kneeling {
            let breaths = remains.map_or(0, Remains::breaths) as f32 + tending.breath();
            let share = (breaths / TEND_BREATHS as f32).min(1.0);
            *warm = (*warm + COMES * delta_secs).min(FIRST.lerp(1.0, share));
            swell = 0.9 + 0.1 * (tending.breath() * std::f32::consts::TAU).sin();
        } else {
            *warm -= GOES * delta_secs;
        }
        if *warm <= 0.0 {
            return false;
        }
        let trunk = transform.translation.xy() + corpse.trunk();
        let light = sky + (sky * WARMS + EMBER) * (*warm * swell);
        let color = LinearRgba::rgb(light.x, light.y, light.z);
        let radius = radius_to_show(REACH, sky.x / light.x);
        lights.shine(trunk + Vec2::new(0.0, 5.0), color, radius);
        true
    });
}

pub(super) fn on_at_rest(
    rest: On<Add<AtRest>>,
    time: Res<Time>,
    mut stains: ResMut<Stains>,
    bodies: Query<(&Corpse, &Transform)>,
) {
    let Ok((corpse, transform)) = bodies.get(rest.entity) else {
        return;
    };
    let trunk = transform.translation.xy() + corpse.trunk();
    let now = time.elapsed_secs_wrapped();
    stains.revive(trunk, now);
    stains.let_go(trunk, DRINKS_WITHIN, Goes::IntoTheGround, now, |_| {});
}

/// Motes that hang together: where they are over the trunk, and after how many seconds they show.
const GROUPS: [(Vec2, f32); 6] = [
    (Vec2::new(-3.0, 5.0), 0.0),
    (Vec2::new(9.0, 3.0), 0.12),
    (Vec2::new(-13.0, 4.0), 0.22),
    (Vec2::new(3.0, 11.0), 0.36),
    (Vec2::new(-8.0, 10.0), 0.5),
    (Vec2::new(15.0, 8.0), 0.58),
];
/// The motes of a group, from its place, and how wide each is, in pixels.
const MOTES: [(Vec2, f32); 4] = [
    (Vec2::ZERO, 2.0),
    (Vec2::new(3.0, 1.0), 1.0),
    (Vec2::new(-2.0, 2.0), 1.0),
    (Vec2::new(1.0, 4.0), 1.0),
];
/// Seconds a group lasts, how many pixels it rises in them, and how often a second each mote
/// changes.
const LASTS: f32 = 1.1;
const RISES: f32 = 9.0;
const SHIMMERS: f32 = 11.0;
/// How much of a mote is seen at its brightest.
const MOTE_SEEN: f32 = 0.8;

/// How bright a mote is in the `step`th moment of its group: dark, dim or lit, each on its own.
fn shimmer_of(group: usize, mote: usize, step: u32) -> f32 {
    let at = group as u32 * 5 + mote as u32 * 3 + step * 2;
    [1.0, 0.35, 0.0, 0.6, 0.15, 1.0, 0.35][(at % 7) as usize]
}

/// Small groups of motes that shimmer over a body just given rest, rise a little and go out.
pub(super) fn shimmer(
    map: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    bodies: Query<(&AtRest, &Corpse, &Transform)>,
) {
    let map_height = map.world_size().y;
    for (at_rest, corpse, transform) in &bodies {
        let trunk = (transform.translation.xy() + corpse.trunk()).round();
        let depth = ZLayer::OnGround.z() - YSort::sort_depth(trunk.y - 6.0, map_height);
        for (group, (place, starts)) in GROUPS.iter().enumerate() {
            let share = (at_rest.age - starts) / LASTS;
            if !(0.0..1.0).contains(&share) {
                continue;
            }
            // There at once, and gone by and by.
            let there = (share * 6.0).min((1.0 - share) * 1.6).min(1.0);
            let step = ((at_rest.age - starts) * SHIMMERS) as u32;
            let middle = trunk + *place + Vec2::new(0.0, (share * RISES).round());
            for (mote, (aside, wide)) in MOTES.iter().enumerate() {
                let bright = shimmer_of(group, mote, step);
                let seen = MOTE_SEEN * there * bright;
                if seen > 0.02 {
                    let color = if bright > 0.9 { PALE } else { GOLD };
                    specks.draw(
                        middle + *aside,
                        Vec2::new(*wide, 1.0),
                        depth,
                        color.with_alpha(seen),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_mote_keeps_still_and_no_group_goes_dark() {
        for group in 0..GROUPS.len() {
            for step in 0..14 {
                let bright = |mote| shimmer_of(group, mote, step);
                assert!((0..MOTES.len()).any(|mote| bright(mote) > 0.3));
            }
            for mote in 0..MOTES.len() {
                let first = shimmer_of(group, mote, 0);
                let changes = (1..4).any(|step| {
                    shimmer_of(group, mote, step) < first - 0.1
                        || shimmer_of(group, mote, step) > first + 0.1
                });
                assert!(changes, "mote {mote} of group {group}");
            }
        }
    }
}
