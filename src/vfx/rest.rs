//! Tending, seen: light lifts off a body with every breath given to it. With the last it is at
//! rest: what it was full of goes into the ground, air rushes out over the grass, moss takes it,
//! and reeds grow where it lies.
//!
//! Gold is for this and nothing else in a fight.

use bevy::prelude::*;

use super::dust::dust_colors;
use super::particles::{Burst, Particles, about};
use super::remains::Threads;
use super::specks::{Shape, Specks};
use super::stains::{Goes, Stains};
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::TEND_BREATHS;

const GOLD: &[Color] = &[
    Color::srgb_u32(0xFF_F4CD),
    Color::srgb_u32(0xE2_BF7B),
    Color::srgb_u32(0xE2_BF7B),
    Color::srgb_u32(0xBF_924F),
    Color::srgb_u32(0x9B_6830),
];
/// Drifts up from under his hands.
static LIFTS: Burst = Burst {
    count: 1,
    shapes: &[Shape::Dot, Shape::Clod, Shape::Dot, Shape::Dot],
    colors: GOLD,
    seconds: Interval::new(0.5, 1.1),
    speed: Interval::new(0.0, 7.0),
    rise: Interval::new(16.0, 38.0),
    height: Interval::new(3.0, 8.0),
    scatter: 11.0,
    gravity: -14.0,
    ..Burst::NONE
};
/// How many a second at the start and at the end of a breath.
const LIFT: (f32, f32) = (6.0, 34.0);
/// With every whole breath.
static BREATH: Burst = Burst {
    count: 9,
    shapes: &[Shape::Clod, Shape::Dot, Shape::Dot],
    seconds: Interval::new(0.35, 0.75),
    speed: Interval::new(20.0, 55.0),
    rise: Interval::new(18.0, 60.0),
    scatter: 6.0,
    drag: 3.0,
    ..LIFTS
};
/// With the last: square motes that rise and slow down.
static SET_FREE: Burst = Burst {
    count: 16,
    shapes: &[Shape::Clod, Shape::Clod, Shape::Dot],
    seconds: Interval::new(0.7, 1.5),
    speed: Interval::new(2.0, 12.0),
    rise: Interval::new(24.0, 72.0),
    scatter: 15.0,
    gravity: 14.0,
    ..LIFTS
};
static GOLDEN_RING: Burst = Burst {
    count: 30,
    shapes: &[Shape::Clod, Shape::Dot, Shape::Dot],
    seconds: Interval::new(0.38, 0.5),
    speed: Interval::new(300.0, 320.0),
    start: 8.0,
    drag: 4.2,
    rise: about(0.0),
    height: about(1.0),
    scatter: 0.0,
    gravity: 0.0,
    ..LIFTS
};
/// The air of it over the ground.
static OUTWARD: Burst = Burst {
    count: 14,
    shapes: &[Shape::Wisp1, Shape::Wisp2],
    seconds: Interval::new(0.3, 0.5),
    speed: Interval::new(230.0, 290.0),
    rise: Interval::new(2.0, 12.0),
    start: 12.0,
    drag: 4.0,
    ..Burst::NONE
};
static BENT_GRASS: Burst = Burst {
    count: 26,
    shapes: &[Shape::Blade, Shape::Dot],
    colors: &[Color::srgb_u32(0x88_804F), Color::srgb_u32(0x63_6438)],
    seconds: Interval::new(0.35, 0.7),
    speed: Interval::new(60.0, 230.0),
    rise: Interval::new(30.0, 90.0),
    start: 14.0,
    gravity: 230.0,
    drag: 2.0,
    ..Burst::NONE
};
/// How far around it the blood goes into the ground.
const DRINKS_WITHIN: f32 = 62.0;

/// The light under his hands, from the first breath to the last: half its width, and its rows from
/// the middle outward.
const GLOWS: (f32, f32) = (3.0, 11.0);
const GLOW: [(f32, Color); 3] = [
    (1.0, Color::srgb_u32(0x9B_6830)),
    (0.72, Color::srgb_u32(0xE2_BF7B)),
    (0.4, Color::srgb_u32(0xFF_F4CD)),
];

/// Light under the hands of whoever kneels. It grows with every breath, and that is all there is to
/// tell how far he is.
pub(super) fn lift_off(
    time: Res<Time>,
    map: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    mut particles: ResMut<Particles>,
    tending: Query<&Tending>,
    bodies: Query<(&Corpse, &Transform, Option<&Remains>)>,
) {
    let map_height = map.world_size().y;
    for tending in &tending {
        let Ok((corpse, transform, remains)) = bodies.get(tending.body) else {
            continue;
        };
        if tending.is_done() {
            continue;
        }
        let breaths = remains.map_or(0, Remains::breaths) as f32;
        let share = (breaths + tending.breath()) / TEND_BREATHS as f32;
        let wide = GLOWS.0.lerp(GLOWS.1, share.min(1.0));
        let trunk = transform.translation.xy() + corpse.trunk();
        let middle = trunk + Vec2::new(0.0, 5.0);
        let depth = ZLayer::OnGround.z() - YSort::sort_depth(trunk.y - 6.0, map_height);
        for (nth, (part, color)) in GLOW.iter().enumerate() {
            let half = (wide * part).round();
            let high = (2.0 - nth as f32).max(0.0);
            for row in -(high as i32)..=high as i32 {
                let half = (half - row.abs() as f32 * 1.5).max(1.0);
                let corner = middle + Vec2::new(-half, row as f32);
                // Each lies over the one before.
                let depth = depth + nth as f32 * 0.0001;
                specks.draw(corner, Vec2::new(2.0 * half, 1.0), depth, *color);
            }
        }
        let rate = LIFT.0.lerp(LIFT.1, tending.breath());
        if rand::random::<f32>() < rate * time.delta_secs() {
            particles.throw(&LIFTS, trunk, 0.0, Vec2::ZERO);
        }
    }
}

pub(super) fn on_breath(
    breath: On<Breathed>,
    mut particles: ResMut<Particles>,
    bodies: Query<(&Corpse, &Transform)>,
) {
    if let Ok((corpse, transform)) = bodies.get(breath.entity) {
        let trunk = transform.translation.xy() + corpse.trunk();
        particles.throw(&BREATH, trunk, 4.0, Vec2::ZERO);
    }
}

pub(super) fn on_at_rest(
    rest: On<Add<AtRest>>,
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    mut threads: ResMut<Threads>,
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    layouts: Res<SpriteSheetLayouts>,
    ground: Ground,
    bodies: Query<(&Corpse, &Transform, &EnemyKind)>,
) {
    let Ok((corpse, transform, kind)) = bodies.get(rest.entity) else {
        return;
    };
    let trunk = transform.translation.xy() + corpse.trunk();
    let footing = ground.at(trunk);
    let stands = trunk + Vec2::new(4.0, 6.0) - Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    if *kind == EnemyKind::Warrior {
        commands.spawn(shade(&sprites, &layouts, stands));
    }
    particles.throw(&SET_FREE, trunk, 0.0, Vec2::ZERO);
    particles.throw(&GOLDEN_RING, trunk, 0.0, Vec2::ZERO);
    particles.throw_colored(&OUTWARD, dust_colors(footing), trunk, 0.0, Vec2::ZERO);
    if footing == Footing::Grass {
        particles.throw(&BENT_GRASS, trunk, 0.0, Vec2::ZERO);
    }
    let now = time.elapsed_secs_wrapped();
    stains.revive(trunk, now);
    stains.let_go(trunk, DRINKS_WITHIN, Goes::IntoTheGround, now, |place| {
        threads.run_out(trunk, place);
    });
}

/// The soldier as he was, leaving: he stands up out of his body and walks away over the moor.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Shade {
    age: f32,
}

/// Seconds until he is there, stands, and is gone; and his pace.
const APPEARS: f32 = 0.5;
const STANDS: f32 = 1.1;
const LEAVES: f32 = 3.6;
const PACE: f32 = 17.0;
/// How much of him can be seen, and in which light.
const SHADE: Color = Color::srgba(0.62, 0.74, 0.72, 0.5);
/// Rows of the soldier's sheet that show him from behind, standing and walking, and its columns.
const FROM_BEHIND: usize = 2;
const WALKS_AWAY: usize = 6;
const COLUMNS: usize = 10;

fn shade(sprites: &SpriteAssets, layouts: &SpriteSheetLayouts, place: Vec2) -> impl Bundle {
    (
        Name::new("Shade"),
        Shade::default(),
        Sprite {
            color: SHADE.with_alpha(0.0),
            ..Sprite::from_atlas_image(
                sprites.warrior_sprite_sheet.clone(),
                TextureAtlas {
                    layout: layouts.three_quarter.clone(),
                    index: FROM_BEHIND * COLUMNS,
                },
            )
        },
        Transform::from_translation(place.extend(0.0)),
        YSort::from_offset(CHARACTER_FEET_POS_OFFSET),
        DespawnOnExit(AppState::Playing),
    )
}

pub(super) fn walk_away(
    time: Res<Time>,
    mut commands: Commands,
    mut shades: Query<(Entity, &mut Shade, &mut Sprite, &mut Transform)>,
) {
    for (entity, mut shade, mut sprite, mut transform) in &mut shades {
        shade.age += time.delta_secs();
        let age = shade.age;
        if age > LEAVES {
            commands.entity(entity).despawn();
            continue;
        }
        let there = (age / APPEARS).min((LEAVES - age) / 1.3).clamp(0.0, 1.0);
        // In steps, as everything else fades.
        let seen = (there * 4.0).round() / 4.0;
        sprite.color = SHADE.with_alpha(SHADE.alpha() * seen);
        let walked = (age - STANDS).max(0.0);
        if walked > 0.0 {
            transform.translation.y += PACE * time.delta_secs();
        }
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = if walked > 0.0 {
                WALKS_AWAY * COLUMNS + (walked / 0.13) as usize % 8
            } else {
                FROM_BEHIND * COLUMNS
            };
        }
    }
}

/// What grows over one at rest.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moss {
    /// How high it has grown on him, in pixels.
    pub height: f32,
}

impl Moss {
    pub const TONES: [u32; 4] = [0x21_2F17, 0x3D_4A29, 0x63_6438, 0x88_804F];

    /// After `age` seconds at rest. In whole pixels, since every change is drawn anew.
    pub fn after(age: f32) -> Self {
        let share = ((age - 0.5) / 2.2).clamp(0.0, 1.0);
        Self {
            height: (share * 14.0).round(),
        }
    }
}

/// A reed: where it stands beyond his shoulders, how high it gets, and when it starts, in seconds.
/// They stand in one clump.
const REEDS: [(Vec2, f32, f32); 7] = [
    (Vec2::new(-6.0, 1.0), 11.0, 1.0),
    (Vec2::new(-4.0, 3.0), 16.0, 0.7),
    (Vec2::new(-2.0, 0.0), 13.0, 1.2),
    (Vec2::new(0.0, 4.0), 20.0, 0.8),
    (Vec2::new(2.0, 1.0), 14.0, 1.0),
    (Vec2::new(4.0, 3.0), 17.0, 0.9),
    (Vec2::new(6.0, 1.0), 9.0, 1.4),
];
/// Which of them carries the seed.
const SEEDED: usize = 3;
/// Where the clump is, from the trunk toward the head.
const SHOULDERS: Vec2 = Vec2::new(17.0, 6.0);
const GROWS: f32 = 13.0;
const STEM: Color = Color::srgb_u32(0x63_6438);
const STEM_LIGHT: Color = Color::srgb_u32(0x88_804F);
const HEAD: Color = Color::srgb_u32(0xAF_9D6C);
const SEED: Color = Color::srgb_u32(0xE2_BF7B);

/// Reeds bending in the wind, one of them with a seed.
pub(super) fn grow_reeds(
    time: Res<Time>,
    map: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    bodies: Query<(&AtRest, &Corpse, &Transform)>,
) {
    let map_height = map.world_size().y;
    let clock = time.elapsed_secs_wrapped();
    for (at_rest, corpse, transform) in &bodies {
        let trunk = (transform.translation.xy() + corpse.trunk()).round();
        for (nth, (place, most, starts)) in REEDS.iter().enumerate() {
            let high = ((at_rest.age - starts) * GROWS).clamp(0.0, *most);
            // He fell with his head to that side.
            let side = corpse.trunk().x.signum();
            let root = trunk + SHOULDERS * Vec2::new(side, 1.0) + *place;
            let depth = ZLayer::OnGround.z() - YSort::sort_depth(root.y, map_height);
            let wind = (clock * 1.3 + root.x * 0.05 + nth as f32).sin() * 1.6;
            for step in 0..high as i32 {
                let up = step as f32;
                let bend = (wind * (up / most).powi(2)).round();
                let color = if step % 5 == 4 || step > 9 {
                    STEM_LIGHT
                } else {
                    STEM
                };
                let wide = if step < 3 { 2.0 } else { 1.0 };
                specks.draw(
                    root + Vec2::new(bend, up),
                    Vec2::new(wide, 1.0),
                    depth,
                    color,
                );
            }
            if high >= *most {
                let tip = root + Vec2::new(wind.round(), *most);
                let color = if nth == SEEDED { SEED } else { HEAD };
                specks.draw(tip, Vec2::new(2.0, 3.0), depth, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::RELEASE_RANGE;

    #[test]
    fn moss_grows_over_him_and_stops() {
        assert_eq!(Moss::after(0.0).height, 0.0);
        assert!(Moss::after(2.0).height < Moss::after(4.0).height);
        assert_eq!(Moss::after(9.0).height, Moss::after(90.0).height);
    }

    #[test]
    fn the_ring_goes_about_as_far_as_the_shove() {
        // Drag takes this share of its speed over the ground per second.
        let far = GOLDEN_RING.start + GOLDEN_RING.speed.max() / GOLDEN_RING.drag;
        assert!((far - RELEASE_RANGE).abs() < 12.0, "{far}");
    }
}
