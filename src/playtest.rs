//! For the bot of `tools/playtest`, which plays the web build. It can't read a dark screen, so a
//! build it asks for (`watched` in `assets/config/playtest.ron`) writes down where everyone is,
//! one line to the browser's log for every frame.
//!
//! Places are in pixels from the upper left corner of the map, like those of `map_recipes.ron`.

use std::fmt::Display;

use bevy::prelude::*;
use serde::Deserialize;

use crate::prelude::*;

#[derive(Resource, Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Playtest {
    watched: bool,
    /// The hour to begin at, if not the usual one.
    pub hour: Option<f32>,
    /// How many times as fast as usual the day goes by.
    pub haste: f32,
}

const SETTINGS: &str = include_str!("../assets/config/playtest.ron");

pub(super) fn plugin(app: &mut App) {
    let playtest: Playtest = ron::from_str(SETTINGS).expect("playtest.ron fits `Playtest`");
    app.insert_resource(playtest).add_systems(
        Update,
        write_down
            .in_set(InGameSystems::Measure)
            .run_if(|playtest: Res<Playtest>| playtest.watched),
    );
}

/// As a list in JSON.
fn list<T: Display>(items: impl Iterator<Item = T>) -> String {
    let items: Vec<String> = items.map(|item| item.to_string()).collect();
    format!("[{}]", items.join(","))
}

fn numbers<const COUNT: usize>(numbers: [f32; COUNT]) -> String {
    list(numbers.into_iter().map(|number| format!("{number:.2}")))
}

fn write_down(
    clock: Res<DayClock>,
    map: Res<TileToWorld>,
    player: Single<
        (
            Entity,
            &Transform,
            &Health,
            Has<Dodge>,
            Has<Tending>,
            Has<Swing>,
        ),
        With<Player>,
    >,
    potions: Query<&ItemOf, With<Consumable>>,
    enemies: Query<(
        &EnemyKind,
        &Transform,
        &Health,
        Option<&Swing>,
        Option<&Rising>,
    )>,
    bodies: Query<(&Corpse, &Transform, &Remains)>,
    drops: Query<(&Item, &Transform), (With<Lifespan>, Without<ItemOf>)>,
    spells: Query<(&Element, &Transform), Without<CutInTwo>>,
) {
    let size = map.world_size();
    let on_map = |place: Vec2| Vec2::new(place.x + size.x / 2.0, size.y / 2.0 - place.y);
    let (player, transform, health, dodges, tends, swings) = *player;
    let me = on_map(transform.translation.xy());
    let flag = |is_on: bool| f32::from(u8::from(is_on));
    let enemies = enemies
        .iter()
        .filter(|(_, _, health, ..)| !health.is_dead());
    let enemies = enemies.map(|(kind, transform, health, swing, rising)| {
        let place = on_map(transform.translation.xy());
        // Nothing, how far he is wound up, or 2 while it hurts.
        let blow = swing.map_or(0.0, |swing| {
            if swing.is_cutting() {
                2.0
            } else {
                swing.wound_up()
            }
        });
        let reach = swing.map_or(0.0, |swing| swing.spec.reach);
        let is_down = flag(rising.is_some());
        let rest = numbers([place.x, place.y, health.hp, blow, reach, is_down]);
        format!("[\"{kind:?}\",{rest}]")
    });
    let bodies = bodies.iter().map(|(corpse, transform, remains)| {
        let trunk = on_map(transform.translation.xy() + corpse.trunk());
        numbers([trunk.x, trunk.y, remains.fraction()])
    });
    let drops = drops.iter().map(|(item, transform)| {
        let place = on_map(transform.translation.xy());
        format!("[\"{:?}\",{}]", item.kind, numbers([place.x, place.y]))
    });
    let spells = spells.iter().map(|(element, transform)| {
        let place = on_map(transform.translation.xy());
        format!("[\"{element:?}\",{}]", numbers([place.x, place.y]))
    });
    let potions = potions.iter().filter(|item| item.holder == player).count();
    // A warning, because a release keeps nothing less.
    warn!(
        "WATCH {{\"hour\":{:.2},\"me\":{},\"potions\":{potions},\"enemies\":{},\"bodies\":{},\"drops\":{},\"spells\":{}}}",
        clock.hour(),
        numbers([
            me.x,
            me.y,
            health.hp,
            flag(dodges),
            flag(tends),
            flag(swings)
        ]),
        list(enemies),
        list(bodies),
        list(drops),
        list(spells),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_watches_the_game_as_it_is_played() {
        let playtest: Playtest = ron::from_str(SETTINGS).expect("it can be read");
        assert!(!playtest.watched && playtest.hour.is_none());
    }
}
