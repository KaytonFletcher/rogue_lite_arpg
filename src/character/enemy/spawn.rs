use avian2d::prelude::SpatialQueryFilter;
use bevy::prelude::*;
use rand::{RngExt, rng};
use serde::Deserialize;

use super::remains::{Raised, Remains, Rising, StandUp};
use super::{Enemy, bat, leavings, mage, risen, warrior};
use crate::character::brain::{Brain, BrainDefinition, CAST_HYSTERESIS, CAST_MAX_RANGE};
use crate::character::motion::{
    Chase, CrowdSense, Home, HomeArea, MotionCommands, ReturnToHome, Wander,
};
use crate::character::perception::{Camp, SightRay, Watching, group_into_camps};
use crate::character::physical_collider;
use crate::interval::Interval;
use crate::prelude::*;
use crate::tuning::{
    BREATH_WEAKENS, CAMP_LINK_DISTANCE, ENEMY_SIGHT_RANGE, LEAVINGS_COMES_BACK_WITH, RISEN_HEALTH,
};

#[derive(Event, Debug)]
pub struct SpawnEnemies(pub Vec<EnemySpawn>);

#[derive(Clone, Copy, Debug)]
pub struct EnemySpawn {
    pub position: Vec2,
    pub kind: EnemyKind,
}

/// Recipes name these directly, e.g. `(what: Enemy(FireMage), ...)` in `map_recipes.ron`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum EnemyKind {
    Warrior,
    /// A fallen warrior on its feet again: slower, tougher and heavy-handed.
    Risen,
    IceMage,
    FireMage,
    /// Flying enemy: circles its target and breathes fire without a weapon.
    Bat,
    /// The bones of game left to rot, pulled together again.
    Leavings,
}

impl EnemyKind {
    /// Every enemy kind, used for random spawns and exhaustive iteration.
    pub const ALL: &[Self] = &[
        Self::Warrior,
        Self::Risen,
        Self::IceMage,
        Self::FireMage,
        Self::Bat,
        Self::Leavings,
    ];

    pub fn brain(self) -> &'static BrainDefinition {
        match self {
            Self::Warrior => &warrior::WARRIOR,
            Self::Risen => &risen::RISEN,
            Self::IceMage => &mage::ICE_MAGE,
            Self::FireMage => &mage::FIRE_MAGE,
            Self::Bat => &bat::BAT,
            Self::Leavings => &risen::RISEN,
        }
    }
}

impl std::fmt::Display for EnemyKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        let name = match self {
            Self::Warrior => "Warrior",
            Self::Risen => "Risen",
            Self::IceMage => "Ice Mage",
            Self::FireMage => "Fire Mage",
            Self::Bat => "Bat",
            Self::Leavings => "Leavings",
        };
        formatter.write_str(name)
    }
}

/// Experience paid out when the player defeats this enemy. Scales with
/// threat: the tanky warrior pays most, the fragile flying bat least.
#[derive(Component, Default, Clone, Copy, Debug, Deref, DerefMut)]
pub(super) struct Experience(pub f32);

pub(super) fn on_spawn_enemies(
    spawn_enemies: On<SpawnEnemies>,
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
    shadows: Res<Shadows>,
    player: Single<Entity, With<Player>>,
    mut map_rng: ResMut<MapRng>,
    mut camps_spawned: Local<u32>,
) {
    let _span = info_span!("enemy::on_spawn_enemies").entered();
    let positions: Vec<Vec2> = spawn_enemies.0.iter().map(|spawn| spawn.position).collect();
    let camps = group_into_camps(&positions, CAMP_LINK_DISTANCE);
    let first_camp = *camps_spawned;
    *camps_spawned += camps.iter().max().map_or(0, |last| last + 1);
    for (&spawn_data, camp) in spawn_enemies.0.iter().zip(camps) {
        let enemy = spawn_enemy(
            &mut commands,
            spawn_data,
            Camp(first_camp + camp),
            &sprites,
            &sprite_layouts,
            &shadows,
            player.entity(),
            &mut map_rng,
        );
        if spawn_data.kind == EnemyKind::Leavings {
            commands
                .entity(enemy)
                .insert(Rising::waiting(spawn_data.kind));
        }
    }
}

/// Puts whoever stands up where the body lay, on its way to its feet.
pub(super) fn on_stand_up(
    stand_up: On<StandUp>,
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    sprite_layouts: Res<SpriteSheetLayouts>,
    shadows: Res<Shadows>,
    player: Single<Entity, With<Player>>,
    mut map_rng: ResMut<MapRng>,
) {
    let riser = spawn_enemy(
        &mut commands,
        EnemySpawn {
            position: stand_up.position,
            kind: stand_up.kind,
        },
        stand_up.camp,
        &sprites,
        &sprite_layouts,
        &shadows,
        player.entity(),
        &mut map_rng,
    );
    // Every breath his body had has weakened him.
    let most = match stand_up.kind {
        EnemyKind::Leavings => LEAVINGS_COMES_BACK_WITH,
        _ => RISEN_HEALTH,
    };
    let health = most * (1.0 - BREATH_WEAKENS * stand_up.breaths as f32);
    commands.entity(riser).insert((
        Rising::new(stand_up.kind),
        Raised,
        stand_up.facing,
        Health {
            hp: health,
            max_hp: most,
        },
    ));
}

fn spawn_enemy(
    commands: &mut Commands,
    spawn_data: EnemySpawn,
    camp: Camp,
    sprites: &SpriteAssets,
    sprite_layouts: &SpriteSheetLayouts,
    shadows: &Shadows,
    player: Entity,
    map_rng: &mut MapRng,
) -> Entity {
    trace!("Spawning enemy at: {}", spawn_data.position);

    let base = base_enemy(spawn_data.kind, spawn_data.position, camp, player);
    match spawn_data.kind {
        EnemyKind::Warrior => {
            warrior::spawn_warrior(commands, base, sprites, sprite_layouts, shadows)
        }
        EnemyKind::Risen => risen::spawn_risen(commands, base, sprites, sprite_layouts, shadows),
        EnemyKind::IceMage => {
            mage::spawn_ice_mage(commands, base, sprites, sprite_layouts, shadows)
        }
        EnemyKind::FireMage => {
            mage::spawn_fire_mage(commands, base, sprites, sprite_layouts, shadows, map_rng)
        }
        EnemyKind::Bat => bat::spawn_bat(commands, base, sprites, sprite_layouts, shadows),
        EnemyKind::Leavings => {
            leavings::spawn_leavings(commands, base, sprites, sprite_layouts, shadows)
        }
    }
}

pub(super) fn spawn_enemy_with_equipment(
    commands: &mut Commands,
    enemy: impl Scene,
    mainhand: impl Scene,
) -> Entity {
    let enemy = commands.spawn_scene(enemy).id();

    let mainhand = commands.spawn_scene(mainhand).id();

    commands.trigger(Equip {
        item: mainhand,
        holder: enemy,
    });

    enemy
}

/// The motion sources every enemy has: a wander that stands a while between short walks, a
/// return home and a chase. Each kind's file lists them first among its own.
pub(super) fn enemy_motion_sources() -> impl SceneList {
    bsn_list! {
        ~Wander::new(Interval::new(3.0, 5.0), Interval::new(1.0, 2.0))
        --
        ReturnToHome
        --
        Chase
    }
}

const _: () = assert!(
    CAST_MAX_RANGE + CAST_HYSTERESIS < ENEMY_SIGHT_RANGE,
    "a caster holding the outer cast edge must still see its target"
);

/// The scene every enemy kind shares; each kind's file adds the rest.
fn base_enemy(kind: EnemyKind, position: Vec2, camp: Camp, player: Entity) -> impl Scene {
    let brain = kind.brain();
    bsn! {
        Enemy
        template(move |_| Ok(kind))
        template(move |_| Ok(camp))
        template(move |_| Ok(Brain::new(brain)))
        Transform::from_translation({position.extend(ZLayer::OnGround.z())})
        Home [
            Name::new("Home")
            ~HomeArea::new(8.0 * TILE_SIZE as f32, TILE_SIZE as f32 / 2.0)
            Transform::from_translation({position.extend(0.0)})
        ]
        Watching(player)
        on(on_enemy_defeated)
    }
}

/// Sight for enemies on the ground, where high obstacles block the ray.
pub(super) fn ground_sight_ray() -> SightRay {
    SightRay::new(
        ENEMY_SIGHT_RANGE,
        CHARACTER_FEET_POS_OFFSET,
        SpatialQueryFilter::from_mask([
            GameCollisionLayer::AllyHurtBox,
            GameCollisionLayer::HighObstacle,
        ]),
    )
}

/// The shadow, body collider and hurtbox under every walking enemy.
pub(super) fn enemy_children(shadows: &Shadows) -> impl Scene {
    bsn! {
        Children [
            @shadow(shadows, CHARACTER_FEET_POS_OFFSET - 4.0)
            --
            @physical_collider()
            --
            @hurtbox(Vec2::new(26.0, 42.0), GameCollisionLayer::EnemyHurtBox)
        ]
    }
}

fn on_enemy_defeated(
    defeated: On<Defeated>,
    mut commands: Commands,
    mut defeated_enemy_query: Query<
        (
            Option<&Experience>,
            &Transform,
            Option<&Items>,
            Option<&Purse>,
            &EnemyKind,
            Has<Raised>,
        ),
        With<Enemy>,
    >,
    player_query: Single<(&PlayerAttributes, &mut Player)>,
    item_query: Query<&Item>,
    mut motions: MotionCommands,
) {
    let mut rng = rng();

    if let Ok((experience_to_gain, transform, items, purse, kind, was_raised)) =
        defeated_enemy_query.get_mut(defeated.entity)
    {
        let (player_attributes, mut player) = player_query.into_inner();
        // One that stood up again was paid for the first time, and bones have nothing on them.
        let is_worth_something = !was_raised && *kind != EnemyKind::Leavings;

        // One that would stand up again pays once it is given rest (`remains.rs`).
        let pays_now = is_worth_something && kind.rises_as().is_none();
        if let Some(experience_to_gain) = experience_to_gain.filter(|_| pays_now) {
            player.experience += **experience_to_gain;
        }

        if let Some(items) = items.filter(|_| is_worth_something) {
            for item_entity in items.iter() {
                // Enemies drop their items based on drop rate
                if let Ok(item_result) = item_query.get(item_entity)
                    && rng.random::<f32>() < item_result.drop_rate
                {
                    commands.trigger(DropItem { item: item_entity });
                }
            }
        }

        if let Some(purse) = purse.filter(|_| is_worth_something) {
            // Enemies drop their gold based on player luck
            let gold_drop_chance = 0.1 + player_attributes.luck as f32 / 100.0;
            if rng.random::<f32>() < gold_drop_chance {
                commands.trigger(DropGold {
                    location: transform.translation.truncate(),
                    amount: purse.amount,
                });
            }
        }

        // Interruption ends action uses and finite motions only; see `InterruptionState`.
        motions.stop(defeated.entity);
        commands
            .entity(defeated.entity)
            .remove::<(Brain, Watching, CrowdSense)>();
        if kind.rises_as().is_some() {
            commands.entity(defeated.entity).insert(Remains::default());
        }
    }
}
