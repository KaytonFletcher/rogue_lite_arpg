use bevy::prelude::*;

use super::hud_fade::FadesOverPlayer;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (update_action_bar, update_cooldowns)
            .chain()
            .in_set(InGameSystems::HudOverlay),
    );

    app.add_observer(on_player_action_took_effect);
}

#[derive(Component, Clone, Default)]
pub(super) struct ActionBox {
    slot: EquipmentSlot,
}

impl ActionBox {
    fn key(&self) -> ActionKey {
        ActionKey::Equipped(self.slot)
    }
}

fn find_action_box(action_boxes: &Query<(Entity, &ActionBox)>, key: ActionKey) -> Option<Entity> {
    action_boxes
        .iter()
        .find(|(_, action_box)| action_box.key() == key)
        .map(|(box_entity, _)| box_entity)
}

#[derive(Component, Default, Clone)]
pub(super) struct CooldownIndicator;

#[derive(Component, Default, Clone)]
#[require(Lifespan::new(0.1))]
struct ErrorFlash;

/// Width and height of `ui/slot.png`, and of the wood around its hollow, in art pixels.
const SLOT_PIXELS: f32 = 26.0;
const SLOT_BORDER_PIXELS: f32 = 3.0;
/// Shade over an item on cooldown, and the lit line along the shade's lower edge.
const COOLDOWN_SHADE_COLOR: Color = Color::srgba_u32(0x0C_0A0E_B8);
const COOLDOWN_LINE_COLOR: Color = Color::srgb_u32(0xB3_9D81);
const ERROR_FLASH_COLOR: Color = Color::srgba_u32(0xA6_0011_80);

pub(super) fn action_bar() -> impl Scene {
    bsn! {
        #ActionBar
        FadesOverPlayer
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: art_px(2.0),
        }
        Children [
            @action_box(EquipmentSlot::Mainhand)
            --
            @action_box(EquipmentSlot::Offhand)
        ]
    }
}

fn action_box(slot: EquipmentSlot) -> impl Scene {
    bsn! {
        ActionBox { slot }
        ImageNode { image: "ui/slot.png" }
        Node {
            width: art_px(SLOT_PIXELS),
            height: art_px(SLOT_PIXELS),
            padding: art_px(SLOT_BORDER_PIXELS),
        }
        Children [
            @icon(Icon::Sword)
            Node { display: Display::None }
        ]
    }
}

/// Covers an action box's interior, for cooldown and error overlays.
fn action_box_overlay(box_entity: Entity, color: Color) -> impl Scene {
    bsn! {
        ChildOf(box_entity)
        Node {
            width: art_px(ICON_PIXELS),
            height: art_px(ICON_PIXELS),
            position_type: PositionType::Absolute,
            left: art_px(SLOT_BORDER_PIXELS),
            top: art_px(SLOT_BORDER_PIXELS),
        }
        BackgroundColor(color)
    }
}

/// Shows each slot's equipped item in its action box, and nothing in an empty slot.
pub(super) fn update_action_bar(
    action_box_query: Query<(&ActionBox, &Children)>,
    mut icon_query: Query<(&mut Node, &mut ImageNode)>,
    player_equipment: Single<(Option<&Mainhand>, Option<&Offhand>), With<Player>>,
    item_query: Query<(&Item, &Sprite)>,
    sprites: Res<SpriteAssets>,
) {
    let (mainhand, offhand) = *player_equipment;

    for (action_box, children) in &action_box_query {
        let Some((mut node, mut image)) = children
            .first()
            .and_then(|&icon| icon_query.get_mut(icon).ok())
        else {
            continue;
        };
        let icon_area = action_box
            .slot
            .equipped(mainhand, offhand)
            .and_then(|item| item_query.get(item).ok())
            .map(|(item, sprite)| Icon::of_item(item.kind, &sprite.image, &sprites).area());
        let display = if icon_area.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if image.rect != icon_area {
            image.rect = icon_area;
        }
    }
}

/// Adds a cooldown indicator to the action box of the slot whose use took effect.
fn on_player_action_took_effect(
    took_effect: On<ActionTookEffect>,
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    players: Query<(), With<Player>>,
    action_box_query: Query<(Entity, &ActionBox)>,
    cooldowns: Query<&Cooldown>,
) {
    if !players.contains(took_effect.holder) {
        return;
    }
    if let Ok(cooldown) = cooldowns.get(took_effect.source)
        && let Some(box_entity) = find_action_box(&action_box_query, took_effect.key)
    {
        let cooldown = cooldown.remaining_seconds(time.elapsed_secs());
        commands.spawn_scene(bsn! {
            @action_box_overlay(box_entity, COOLDOWN_SHADE_COLOR)
            Node { border: {art_px(1.0).bottom()} }
            BorderColor::all(COOLDOWN_LINE_COLOR)
            CooldownIndicator
            Lifespan::new(cooldown)
        });
    }
}

pub(super) fn on_action_failed(
    failed: On<ActionFailed>,
    mut commands: Commands,
    action_box_query: Query<(Entity, &ActionBox)>,
) {
    if let Some(box_entity) = find_action_box(&action_box_query, failed.key) {
        commands.spawn_scene(bsn! {
            @action_box_overlay(box_entity, ERROR_FLASH_COLOR)
            ErrorFlash
        });
    }
}

pub(super) fn update_cooldowns(
    mut cooldown_query: Query<(&mut Node, &Lifespan), With<CooldownIndicator>>,
) {
    for (mut line_node, cooldown_duration) in &mut cooldown_query {
        // Whole art pixels, like everything else in the slot.
        line_node.height = art_px((ICON_PIXELS * cooldown_duration.0.fraction_remaining()).round());
    }
}
