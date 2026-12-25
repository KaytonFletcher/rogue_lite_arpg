use avian2d::prelude::*;
use bevy::prelude::*;

use crate::interval::Interval;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            collect_gold.in_set(InGameSystems::Collision),
            glint_coins.in_set(VfxSystems::Animate),
        ),
    )
    .add_systems(
        FixedUpdate,
        update_magnet_locations.in_set(MainSystems::InGame),
    )
    .add_observer(on_drop_gold);
}

#[derive(Component, Clone, Default)]
#[require(
    RigidBody,
    Collider::circle(10.0),
    CollisionLayers::new(
        [GameCollisionLayer::Grounded, GameCollisionLayer::Interaction],
        [
            GameCollisionLayer::PlayerInteractionRadius,
            GameCollisionLayer::HighObstacle,
            GameCollisionLayer::LowObstacle
        ]
    ),
    CollidingEntities,
    LockedAxes = LockedAxes::new().lock_rotation(),
    LinearDamping(2.0),
    TranslationExtrapolation,
    // Don't let gold move the player upon collision
    Dominance(-1),
    YSort,
    DespawnOnExit::<AppState>(AppState::Playing)
)]
struct Gold {
    pub value: u32,
}

const MAGNETIC_FORCE: f32 = 2_000_000.0;

#[derive(Component, Default, Clone)]
#[require(
    CollidingEntities,
    Sensor,
    Collider::circle(200.0),
    CollisionLayers::new(
        GameCollisionLayer::Interaction,
        [GameCollisionLayer::PlayerInteractionRadius]
    )
)]
struct Magnet;

fn collect_gold(
    mut commands: Commands,
    mut particles: ResMut<Particles>,
    // A coin still in the air can't be caught.
    gold_query: Query<(Entity, &Gold, &CollidingEntities, &Transform), Without<Toss>>,
    mut player_purse: Single<&mut Purse, With<Player>>,
    player_collider_entity: Single<Entity, With<PlayerInteractionRadius>>,
) {
    let pe = player_collider_entity.into_inner();
    for (gold_entity, gold, colliding_entities, transform) in &gold_query {
        if colliding_entities.contains(&pe) {
            player_purse.add(gold.value);
            particles.throw(&PICKED_UP, transform.translation.xy(), 4.0, Vec2::ZERO);
            commands.entity(gold_entity).despawn();
        }
    }
}

#[derive(Event)]
pub struct DropGold {
    pub location: Vec2,
    pub amount: u32,
}

const MAX_COINS_TO_SPAWN: i32 = 5;
/// How far from the drop point a dropped coin lands.
const GOLD_SCATTER_DISTANCE: Interval = Interval::new(20.0, 70.0);

/// What is left of a coin where the player took it.
static PICKED_UP: Burst = Burst {
    count: 4,
    shapes: &[Shape::Glint2, Shape::Dot, Shape::Dot],
    colors: &[
        Color::srgb_u32(0xFF_F4CD),
        Color::srgb_u32(0xE2_BF7B),
        Color::srgb_u32(0x9B_6830),
    ],
    seconds: Interval::new(0.2, 0.4),
    speed: Interval::new(8.0, 30.0),
    rise: Interval::new(20.0, 45.0),
    gravity: 40.0,
    drag: 3.0,
    ..Burst::NONE
};

/// Side of a coin's picture, and the pictures in one glint.
const COIN_SIZE: Vec2 = Vec2::splat(10.0);
const GLINT_FRAMES: usize = 4;
const GLINT_FRAME_SECONDS: f32 = 0.09;
/// Seconds from one glint of a coin to its next.
const GLINT_EVERY: f32 = 2.7;

/// Lets the light run over each coin now and then, one after the other.
fn glint_coins(time: Res<Time>, mut coins: Query<(Entity, &mut Sprite), With<Gold>>) {
    for (coin, mut sprite) in &mut coins {
        let phase = coin.index_u32() as f32 * 0.37;
        let into = (time.elapsed_secs() + phase) % GLINT_EVERY;
        let frame = match (into / GLINT_FRAME_SECONDS) as usize {
            frame if frame < GLINT_FRAMES => frame,
            _ => 0,
        };
        let Some(shown) = sprite.texture_atlas.as_ref().map(|atlas| atlas.index) else {
            continue;
        };
        let index = shown - shown % GLINT_FRAMES + frame;
        if index != shown
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index = index;
        }
    }
}

fn on_drop_gold(
    gold_drop: On<DropGold>,
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
) {
    let mut rng = rand::rng();
    let mut entities_spawned = 0;
    let mut remaining_gold = gold_drop.amount;
    while remaining_gold > 0 && entities_spawned < MAX_COINS_TO_SPAWN {
        // Copper, silver, then gold.
        let (metal, mut value) = match remaining_gold {
            n if n >= 10000 => (2, 10000),
            n if n >= 1000 => (2, 1000),
            n if n >= 100 => (2, 100),
            n if n >= 10 => (1, 10),
            _ => (0, 1),
        };

        // If we are spawning the last gold entity, include remaining gold
        if entities_spawned == MAX_COINS_TO_SPAWN - 1 {
            value = remaining_gold;
        }

        let offset = Dir2::from_rng(&mut rng) * GOLD_SCATTER_DISTANCE.pick_random_value();

        let sprite = Sprite::from_atlas_image(
            sprites.coins.clone(),
            TextureAtlas {
                layout: sprite_layouts.coins.clone(),
                index: metal * GLINT_FRAMES,
            },
        );
        commands.spawn_scene(gold(sprite, value, gold_drop.location, offset));

        remaining_gold -= value;
        entities_spawned += 1;
    }
}

/// A coin worth `value` that pops out at `source` and lies `offset` from it, pulled toward the
/// player once they're close.
fn gold(sprite: Sprite, value: u32, source: Vec2, offset: Vec2) -> impl Scene {
    let location = (source + offset).round();
    bsn! {
        Gold { value }
        template(move |_| Ok(sprite.clone()))
        ~{Toss::new(source - location, COIN_SIZE)}
        Transform::from_translation({location.extend(ZLayer::OnGround.z())})
        Children [
            Magnet
        ]
    }
}

fn update_magnet_locations(
    magnet_query: Query<(&ChildOf, &GlobalTransform, &CollidingEntities), With<Magnet>>,
    player_query: Single<(Entity, &GlobalTransform), With<PlayerInteractionRadius>>,
    mut forces: Query<Forces, Without<Toss>>,
) {
    let (player_entity, player_transform) = player_query.into_inner();

    for (child_of, magnet_transform, colliding_entities) in &magnet_query {
        // A coin still in the air is left alone.
        if colliding_entities.contains(&player_entity)
            && let Ok(mut coin) = forces.get_mut(child_of.parent())
        {
            let magnet_to_player =
                player_transform.translation().xy() - magnet_transform.translation().xy();
            // Touching the player leaves no direction to pull along.
            let Some(direction) = magnet_to_player.try_normalize() else {
                continue;
            };

            // Measured in tiles so the distance isn't too large when cubed.
            let distance = magnet_to_player.length() / TILE_SIZE as f32;

            // https://en.wikipedia.org/wiki/Force_between_magnets#Magnetic_dipole_moment
            // Force gets stronger as magnet gets closer to ensure it closes in on target
            let magnetic_force = MAGNETIC_FORCE / distance.powi(3);

            trace!(
                "Magnetic force applied: {} from distance: {}",
                magnetic_force, distance
            );

            // Apply a new force each tick of fixed update, erasing previous force (persistence =
            // false)
            coin.apply_force(direction * magnetic_force);
        }
    }
}

/// The gold a character carries: the player's savings, or what an enemy drops when defeated.
#[derive(Component, Clone, Copy, Default)]
pub struct Purse {
    pub amount: u32,
}

impl Purse {
    pub fn add(&mut self, amount: u32) {
        self.amount += amount;
    }
}
