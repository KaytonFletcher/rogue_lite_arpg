use bevy::prelude::*;
use bevy::ui_widgets::ScrollArea;

use super::display_slot::{
    DisplaySlotContext, DisplaySlotOf, EQUIP_SLOT_WIDTH, VALUE_WIDTH, display_slot,
};
use crate::prelude::*;

/// Div that wraps all display slots, but not top level component.
#[derive(Component, FromTemplate, Clone)]
#[relationship(relationship_target = DisplayedBy)]
pub(super) struct DisplayCaseOf(Entity);

#[derive(Component)]
#[relationship_target(relationship = DisplayCaseOf)]
pub(super) struct DisplayedBy(Entity);

/// Trigger on entity with Inventory component (i.e. the player entity) to update their associated
/// display case.
#[derive(EntityEvent)]
pub(super) struct UpdateDisplayCase {
    pub entity: Entity,
}

pub(super) fn display_case(inventory_owner: Entity) -> impl Scene {
    bsn! {
        @board()
        Node {
            // Fills the room between header and footer, and scrolls when there are more items.
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            flex_direction: FlexDirection::Column,
        }
        Children [
            // Column headings
            Node {
                width: px(900),
                height: px(36),
                flex_shrink: 0.0,
                padding: {px(8).horizontal()},
                column_gap: px(8),
                align_items: AlignItems::Center,
            }
            Children [
                @width(ICON_PIXELS * ART_SCALE)
                --
                @text("Name", BODY_FONT_SIZE)
                --
                @spacer()
                --
                @text("Equip Slot", BODY_FONT_SIZE)
                @width(EQUIP_SLOT_WIDTH)
                --
                @text("Value", BODY_FONT_SIZE)
                @width(VALUE_WIDTH)
            ]
            --
            @cord()
            --
            // One slot per item, scrolled with the mouse wheel.
            DisplayCaseOf(inventory_owner)
            ScrollArea
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
            }
        ]
    }
}

pub(super) fn on_display_case_updated(
    update_display_case: On<UpdateDisplayCase>,
    mut commands: Commands,
    sprites: Res<SpriteAssets>,
    slot_container_query: Query<Option<&Children>, With<DisplayCaseOf>>,
    slots_querys: Query<(Entity, &DisplaySlotOf)>,
    items_query: Query<(Option<&Items>, &DisplayedBy)>,
    item_query: Query<(&Name, &Item, &Sprite, Option<&Equippable>, Has<Equipped>)>,
) {
    // Get entities inventory
    let (items, displayed_by) = items_query
        .get(update_display_case.entity)
        .expect("Item holder is not displayed by anything");

    // Get children entities of DisplayCaseOf which should all have a DisplayCaseSlot
    let display_case_children = slot_container_query
        .get(displayed_by.0)
        .expect("Display case on inventory missing DisplayCaseContainer");

    // Despawn existing slots
    for (slot_entity, _) in &slots_querys {
        if display_case_children.is_some_and(|children| children.contains(&slot_entity)) {
            commands.entity(slot_entity).despawn();
        }
    }

    let Some(items) = items else {
        return;
    };

    let case = displayed_by.0;
    for item_entity in items.iter() {
        let (name, item, sprite, equippable, equipped) = item_query
            .get(item_entity)
            .expect("Inventory items have a name, item and sprite");
        let slot = display_slot(DisplaySlotContext {
            item: item_entity,
            name: name.to_string(),
            icon: Icon::of_item(item.kind, &sprite.image, &sprites),
            value: item.value,
            equipment_slot: equippable.map(|e| e.slot),
            equipped,
        });
        commands.spawn_scene(bsn! { @{slot} ChildOf(case) });
    }
}
