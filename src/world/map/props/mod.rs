//! Props: the houses, trees, rocks and clutter that stand on a map.
//!
//! `assets/config/props.ron` (built by `tools/art/pack_props.py`) says what each prop looks like
//! and how it behaves. Maps place props by id and foot position; `spawn.rs` turns them into
//! sprites, one baked shadow layer and colliders. `life.rs` moves the flames, plants and
//! villagers and thins out whatever hides the player, `plume.rs` draws smoke, embers and what still
//! burns, and `critters.rs` runs the crows and hens.

mod critters;
mod life;
mod plume;
mod spawn;

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::Deserialize;

use self::critters::CritterKind;
pub(super) use self::spawn::spawn_props;
use super::spawn::TILE_SIZE;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((critters::plugin, life::plugin, plume::plugin));
}

/// Index of a prop in the [`PropCatalog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropId(u16);

/// A prop standing on a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropPlacement {
    pub prop: PropId,
    /// Where the prop's foot touches the ground, in art pixels from the map's bottom-left corner.
    /// It may lie outside the map, so a crown can reach in from beyond the edge.
    pub foot: IVec2,
    /// Mirrors the sprite. Its shadow still falls to the right.
    pub flipped: bool,
    pub art: PropArt,
}

/// Which of its drawings a prop shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum PropArt {
    /// The village's muted colors.
    #[default]
    Home,
    /// Half drained of color.
    Faded,
    /// The gothic redraw for ash ground.
    War,
}

impl PropPlacement {
    /// The tile under the prop's foot.
    pub fn tile(&self) -> IVec2 {
        self.foot.div_euclid(IVec2::splat(TILE_SIZE as i32))
    }

    /// The ground the prop blocks as (minimum, maximum) corners in map pixels, if it is solid.
    pub fn blocked_area(&self, spec: &PropSpec) -> Option<(Vec2, Vec2)> {
        let size = spec.solid?.size().as_vec2();
        let min = self.foot.as_vec2() - Vec2::new(size.x / 2.0, 0.0);
        Some((min, min + size))
    }
}

/// Every prop the game can place, indexed by [`PropId`].
#[derive(Debug, Default)]
pub struct PropCatalog {
    specs: Vec<PropSpec>,
    ids: BTreeMap<String, PropId>,
}

impl PropCatalog {
    /// Looks a prop up by its name in `props.ron`.
    pub fn id(&self, name: &str) -> Result<PropId, String> {
        self.ids
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown prop {name:?}"))
    }

    pub fn spec(&self, id: PropId) -> &PropSpec {
        &self.specs[usize::from(id.0)]
    }

    /// The villager who does this NPC's work.
    fn person(&self, npc: NpcKind) -> Option<PropId> {
        let index = self.specs.iter().position(|spec| spec.npc == Some(npc))?;
        u16::try_from(index).ok().map(PropId)
    }
}

/// A pixel rectangle in a sheet, spelled `(x, y, width, height)` from the top-left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "(u32, u32, u32, u32)")]
pub struct SheetRect {
    pub min: UVec2,
    pub size: UVec2,
}

impl From<(u32, u32, u32, u32)> for SheetRect {
    fn from((x, y, width, height): (u32, u32, u32, u32)) -> Self {
        Self {
            min: UVec2::new(x, y),
            size: UVec2::new(width, height),
        }
    }
}

impl SheetRect {
    /// The rectangle as a sprite's sheet region.
    fn region(self) -> Rect {
        URect::from_corners(self.min, self.min + self.size).as_rect()
    }
}

/// How a prop is drawn against the characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum PropLayer {
    /// Sorted against characters by where its foot stands.
    #[default]
    Stand,
    /// Lies on the ground, under the shadows.
    Flat,
    /// Floats or is built over water: above the shadows, under every character.
    Deck,
}

/// The ground a solid prop blocks: `(width, depth)`, measured up from the foot line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Solid {
    /// Stops walkers; projectiles fly over.
    Low((u32, u32)),
    /// Stops walkers, projectiles and sight.
    High((u32, u32)),
}

impl Solid {
    fn size(self) -> UVec2 {
        let (Self::Low(size) | Self::High(size)) = self;
        size.into()
    }
}

/// A fire's light.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropLight {
    /// Height above the foot.
    pub height: f32,
    pub radius: f32,
}

/// One drawn shadow and where its top-left corner lies from the foot, y down.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropShadow {
    pub rect: SheetRect,
    pub offset: (i32, i32),
}

/// How a living prop moves about its spot.
#[derive(Clone, Copy, Debug, Deserialize)]
pub enum PropMotion {
    /// Walks `reach` pixels to either side and back, bobbing `hops` times a second.
    Stroll { reach: f32, speed: f32, hops: f32 },
    /// Flies loops `height` pixels above the ground.
    Flutter { height: f32 },
    /// Floats, a pixel up and down.
    Bob,
}

/// One drawing of a prop, with the shadow it casts.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropLook {
    /// Animation frames, all the same size; most props have one.
    frames: Vec<SheetRect>,
    /// The first frame with grass creeping over its foot, for props that stand in grass.
    #[serde(default)]
    on_grass: Option<SheetRect>,
    /// Pixel of the sprite where it touches the ground, from its top-left corner.
    foot: (i32, i32),
    #[serde(default)]
    shadow: Option<PropShadow>,
    /// The shadow of the mirrored prop; the sun does not mirror.
    #[serde(default)]
    shadow_flipped: Option<PropShadow>,
}

impl PropLook {
    fn shadow(&self, flipped: bool) -> Option<PropShadow> {
        if flipped {
            self.shadow_flipped
        } else {
            self.shadow
        }
    }
}

/// What a prop looks like and how it behaves, from `props.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropSpec {
    look: PropLook,
    /// The redraw for ash ground, if there is one.
    #[serde(default)]
    war: Option<PropLook>,
    #[serde(default)]
    layer: PropLayer,
    /// Animation speed in frames per second.
    #[serde(default)]
    fps: f32,
    /// The second frame is this plant leaning in a gust.
    #[serde(default)]
    sways: bool,
    /// Petals it drops per second in still air, unless the war has taken them. A tree that drops
    /// petals drops leaves too.
    #[serde(default)]
    sheds: f32,
    /// Tall enough to hide a character, so it thins out while it covers the player.
    #[serde(default)]
    tall: bool,
    #[serde(default)]
    solid: Option<Solid>,
    #[serde(default)]
    light: Option<PropLight>,
    /// Height above the foot where hearth smoke leaves the roof.
    #[serde(default)]
    smoke: Option<f32>,
    /// Height above the foot where the war look still smolders.
    #[serde(default)]
    smolder: Option<f32>,
    /// Where the war look may still burn: how far to each side of the foot, and how high above it.
    #[serde(default)]
    kindling: Option<(f32, f32)>,
    #[serde(default)]
    motion: Option<PropMotion>,
    #[serde(default)]
    critter: Option<CritterKind>,
    /// The work this villager does for the player.
    #[serde(default)]
    npc: Option<NpcKind>,
}

impl PropSpec {
    /// The drawing for `art`; a prop with no war redraw keeps its usual one.
    fn look(&self, art: PropArt) -> &PropLook {
        match (art, &self.war) {
            (PropArt::War, Some(war)) => war,
            _ => &self.look,
        }
    }

    /// Whether it moves about, and so carries its shadow along.
    fn is_mobile(&self) -> bool {
        self.motion.is_some() || self.critter.is_some()
    }
}

/// The layout of `props.ron`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PropFile {
    props: BTreeMap<String, PropSpec>,
}

/// Loads the catalog from `assets/config/props.ron`.
pub(super) fn load_prop_catalog() -> Result<PropCatalog> {
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string("assets/config/props.ron")
        .map_err(|error| format!("failed to open assets/config/props.ron: {error}"))?;
    #[cfg(target_arch = "wasm32")]
    let text = include_str!("../../../../assets/config/props.ron");
    let file: PropFile = super::recipe_catalog::recipe_options()
        .from_str(&text)
        .map_err(|error| format!("failed to parse assets/config/props.ron: {error}"))?;
    let mut catalog = PropCatalog::default();
    for (index, (name, spec)) in file.props.into_iter().enumerate() {
        let looks = [Some(&spec.look), spec.war.as_ref()];
        if looks
            .into_iter()
            .flatten()
            .any(|look| look.frames.is_empty())
        {
            return Err(format!("prop {name} has no frames").into());
        }
        catalog.ids.insert(name, PropId(u16::try_from(index)?));
        catalog.specs.push(spec);
    }
    Ok(catalog)
}
