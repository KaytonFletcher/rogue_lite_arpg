//! What drifts through the air: ash over burnt ground, leaves under the trees.

use bevy::prelude::*;
use rand::RngExt;

use super::blueprint::MapBlueprint;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (drop_ash, drop_leaves).in_set(VfxSystems::Animate));
}

/// Ash falls in front of everything but the UI.
const ASH_Z: f32 = 9.0;
/// One flake for this many square pixels of view.
const PIXELS_PER_FLAKE: f32 = 15_000.0;
/// Ash cover, of 255, that a tile needs before flakes fall on it.
const ASHEN: u8 = 120;

/// Lets ash fall over burnt ground. Flakes are fixed to the world, so walking passes them by; one
/// that leaves the view on one side stands for the next that enters on the other.
fn drop_ash(
    time: Res<Time>,
    map: Single<&MapBlueprint>,
    coordinates: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
) {
    let seconds = time.elapsed_secs();
    let seen = specks.seen();
    let size = seen.size();
    if size.x <= 0.0 {
        return;
    }
    for index in 0..(size.x * size.y / PIXELS_PER_FLAKE) as u16 {
        let index = f32::from(index);
        let drift = 9.0 * (1.0 + (index % 3.0) * 0.4);
        let fall = 13.0 + (index % 4.0) * 4.0;
        let sway = (seconds + index).sin() * 4.0;
        let place = Vec2::new(
            index * 173.7 + seconds * drift + sway,
            index * 97.3 - seconds * fall,
        );
        let place = seen.min + (place - seen.min).rem_euclid(size);
        let ash = coordinates
            .world_to_tile_position(place)
            .and_then(|tile| map.ash.get(tile));
        if ash.is_some_and(|ash| ash > ASHEN) {
            // Every fifth flake is a bigger, darker scrap of soot.
            let (width, color) = if index % 5.0 == 0.0 {
                (2.0, Color::srgba_u8(62, 64, 68, 150))
            } else {
                (1.0, Color::srgba_u8(205, 205, 205, 190))
            };
            specks.draw(place, Vec2::splat(width), ASH_Z, color);
        }
    }
}

/// A crown that sheds leaves now and then.
#[derive(Component)]
pub(super) struct Shedding {
    /// The crown, in world units.
    pub(super) crown: Rect,
    /// Where its trunk stands.
    pub(super) foot: f32,
}

struct Leaf {
    from: Vec2,
    /// Height it comes to rest at.
    ground: f32,
    age: f32,
    color: Color,
}

/// Leaves in the air at once, and the average number that let go per second.
const MOST_LEAVES: usize = 6;
const LEAVES_PER_SECOND: f32 = 0.8;
/// Fall speed in pixels per second, and how long a leaf lies before it is gone.
const LEAF_FALL: f32 = 17.0;
const LEAF_LIES: f32 = 2.5;
const LEAF_COLORS: [(u8, u8, u8); 4] =
    [(99, 100, 56), (136, 128, 79), (141, 80, 45), (155, 104, 48)];

fn drop_leaves(
    time: Res<Time>,
    map: Single<Ref<MapBlueprint>>,
    coordinates: Res<TileToWorld>,
    trees: Query<&Shedding>,
    mut specks: ResMut<Specks>,
    mut leaves: Local<Vec<Leaf>>,
) {
    if map.is_added() {
        leaves.clear(); // They fell from the last map's trees.
    }
    let mut random = rand::rng();
    let seen = specks.seen();
    if leaves.len() < MOST_LEAVES && random.random::<f32>() < LEAVES_PER_SECOND * time.delta_secs()
    {
        let near: Vec<_> = trees
            .iter()
            .filter(|tree| !tree.crown.intersect(seen).is_empty())
            .collect();
        if !near.is_empty() {
            let tree = near[random.random_range(0..near.len())];
            let (red, green, blue) = LEAF_COLORS[random.random_range(0..LEAF_COLORS.len())];
            leaves.push(Leaf {
                from: Vec2::new(
                    random.random_range(tree.crown.min.x..tree.crown.max.x),
                    random.random_range(tree.crown.min.y..tree.crown.max.y),
                ),
                ground: tree.foot - random.random_range(0.0..10.0),
                age: 0.0,
                color: Color::srgb_u8(red, green, blue),
            });
        }
    }

    let map_height = coordinates.world_size().y;
    leaves.retain_mut(|leaf| {
        leaf.age += time.delta_secs();
        let air_time = (leaf.from.y - leaf.ground) / LEAF_FALL;
        let falling = leaf.age.min(air_time);
        let swing = falling * 2.4 + leaf.from.x;
        let place = Vec2::new(
            leaf.from.x + swing.sin() * 7.0 + falling * 5.0,
            leaf.from.y - falling * LEAF_FALL + (swing * 2.0).cos() * 1.5,
        );
        // Edge on in the middle of a swing, flat at its ends.
        let size = if leaf.age > air_time || swing.sin().abs() > 0.6 {
            Vec2::new(2.0, 1.0)
        } else {
            Vec2::ONE
        };
        let z = ZLayer::OnGround.z() - YSort::sort_depth(leaf.ground, map_height);
        specks.draw(place, size, z, leaf.color);
        leaf.age < air_time + LEAF_LIES
    });
}
