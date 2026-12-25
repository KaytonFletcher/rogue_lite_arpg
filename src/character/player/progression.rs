use bevy::prelude::*;

use super::Player;
use crate::interval::Interval;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            on_player_experience_change.in_set(SimulationSystems::Derive),
            animate_level_up.in_set(VfxSystems::Animate),
        ),
    )
    .add_observer(on_level_up)
    .add_observer(on_restart);

    app.insert_resource(GameProgress::default());
}

#[derive(Event)]
struct PlayerLeveledUp;

#[derive(Component, Default, Clone)]
struct LevelUpText;

const LEVEL_UP_SECONDS: f32 = 1.4;
/// Height over the player's center the text starts from, and how far it rises.
const LEVEL_UP_TEXT: (f32, f32) = (40.0, 14.0);

const GOLD_TO_RUST: &[Color] = &[
    Color::srgb_u32(0xFF_F4CD),
    Color::srgb_u32(0xE2_BF7B),
    Color::srgb_u32(0xBF_924F),
    Color::srgb_u32(0x9B_6830),
    Color::srgb_u32(0x70_4418),
];
/// Rolls out along the ground from the player's feet.
static LEVEL_UP_RING: Burst = Burst {
    count: 26,
    shapes: &[Shape::Glint2, Shape::Clod, Shape::Dot],
    colors: GOLD_TO_RUST,
    seconds: Interval::new(0.5, 0.65),
    speed: Interval::new(150.0, 160.0),
    drag: 3.5,
    ..Burst::NONE
};
/// Rises around the player.
static LEVEL_UP_MOTES: Burst = Burst {
    count: 22,
    shapes: &[Shape::Dot, Shape::Clod, Shape::Glint2, Shape::Dot],
    colors: GOLD_TO_RUST,
    seconds: Interval::new(0.6, 1.3),
    speed: Interval::new(0.0, 8.0),
    rise: Interval::new(18.0, 62.0),
    scatter: 17.0,
    ..Burst::NONE
};

fn on_player_experience_change(mut commands: Commands, mut player: Single<&mut Player>) {
    while player.attempt_level_up() {
        commands.trigger(PlayerLeveledUp);
    }
}

fn on_level_up(
    _: On<PlayerLeveledUp>,
    mut commands: Commands,
    mut particles: ResMut<Particles>,
    player: Single<(Entity, &Transform), With<Player>>,
) {
    let (player, transform) = *player;
    let feet = transform.translation.xy() + Vec2::new(0.0, CHARACTER_FEET_POS_OFFSET);
    particles.throw(&LEVEL_UP_RING, feet, 0.0, Vec2::ZERO);
    particles.throw(&LEVEL_UP_MOTES, feet, 0.0, Vec2::ZERO);
    commands.spawn_scene(bsn! { @level_up_text() ChildOf(player) });
}

/// "Level up!" rising above the player's head.
fn level_up_text() -> impl Scene {
    bsn! {
        LevelUpText
        @world_text("Level up!", 1.0, GOLD_COLOR)
        Transform::from_xyz(0.0, {LEVEL_UP_TEXT.0}, {ZLayer::SpriteForeground.z()})
        Lifespan::new(LEVEL_UP_SECONDS)
    }
}

/// Lifts the text quickly, then lets it hang.
fn animate_level_up(mut texts: Query<(&mut Transform, &Lifespan), With<LevelUpText>>) {
    let (start, rise) = LEVEL_UP_TEXT;
    for (mut transform, lifespan) in &mut texts {
        let left = 1.0 - (lifespan.fraction() * 2.5).min(1.0);
        transform.translation.y = start + (rise * (1.0 - left * left)).round();
    }
}

/// Progress kept across runs: deaths, career level and the attributes bought at the trainer.
#[derive(Resource)]
pub struct GameProgress {
    pub death_counter: u32,
    pub total_career_level: u32,
    pub progress_points: u32,
    pub base_attributes: PlayerAttributes, // Base attributes are upgraded at the NPC each run
}

impl Default for GameProgress {
    fn default() -> Self {
        Self {
            death_counter: 0,
            total_career_level: 0,
            progress_points: 5,
            base_attributes: PlayerAttributes::default(),
        }
    }
}

/// The player's upgradeable attributes.
#[derive(Component, Clone, Copy)]
pub struct PlayerAttributes {
    pub agility: u32,   // Movement speed, roll range
    pub strength: u32,  // Melee swing damage
    pub dexterity: u32, // Critical Strike Chance
    pub intellect: u32, // Spell damage
    pub luck: u32,      // Drop rate
}

impl Default for PlayerAttributes {
    fn default() -> Self {
        Self {
            agility: 1,
            strength: 1,
            dexterity: 1,
            intellect: 1,
            luck: 99,
        }
    }
}

/// One of the [`PlayerAttributes`] fields, for shop UI and attribute changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Attribute {
    #[default]
    Agility,
    Strength,
    Dexterity,
    Intellect,
    Luck,
}

// A new variant fails to compile here: add it to this match and to `Attribute::ALL`.
const _: () = match Attribute::Agility {
    Attribute::Agility
    | Attribute::Strength
    | Attribute::Dexterity
    | Attribute::Intellect
    | Attribute::Luck => {}
};

impl Attribute {
    /// Every attribute, in the order menus list them.
    pub const ALL: [Self; 5] = [
        Self::Agility,
        Self::Strength,
        Self::Dexterity,
        Self::Intellect,
        Self::Luck,
    ];

    pub fn description(self) -> &'static str {
        match self {
            Self::Agility => "Movement speed, roll range",
            Self::Strength => "Melee swing damage",
            Self::Dexterity => "Critical Strike Chance",
            Self::Intellect => "Spell damage",
            Self::Luck => "Drop rate",
        }
    }

    pub fn value(self, attributes: &PlayerAttributes) -> u32 {
        match self {
            Self::Agility => attributes.agility,
            Self::Strength => attributes.strength,
            Self::Dexterity => attributes.dexterity,
            Self::Intellect => attributes.intellect,
            Self::Luck => attributes.luck,
        }
    }
}

/// Triggers when restart is clicked after death in a run.
fn on_restart(
    restart: On<Restart>,
    mut game_progress: ResMut<GameProgress>,
    mut next_app_state: ResMut<NextState<AppState>>,
) {
    game_progress.death_counter += 1;
    game_progress.total_career_level += restart.player_level;
    game_progress.progress_points += restart.player_level;

    next_app_state.set(AppState::SpawnPlayer);
}
