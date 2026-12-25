//! What stands on a moor: landing, gate, each clearing's leavings, forest and undergrowth.

use bevy::prelude::*;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::land::{Clearing, Land, ease};
use super::{Theme, tile_center};
use crate::world::map::build::MapResult;
use crate::world::map::props::{PropArt, PropCatalog, PropPlacement};
use crate::world::map::spawn::TILE_SIZE;
use crate::world::map::tiles::{TileGrid, TileKind};

/// Prop names with how often each is picked.
type Mix<'a> = &'a [(&'a str, f32)];

/// How a prop is placed.
#[derive(Clone, Copy)]
struct Fit {
    /// Mirrors the prop: `None` tosses a coin. Lettering and fronts keep their side.
    flipped: Option<bool>,
    /// Free pixels a solid prop keeps to every other one, so nobody gets wedged between them.
    gap: f32,
    /// Tiles a solid prop keeps from the middle of the road.
    road: f32,
    /// Skips every check; for forest and for fences that must join up.
    forced: bool,
}

const LOOSE: Fit = Fit {
    flipped: None,
    gap: 22.0,
    road: 1.75,
    forced: false,
};
const FRONT: Fit = Fit {
    flipped: Some(false),
    ..LOOSE
};
const FORCED: Fit = Fit {
    forced: true,
    ..LOOSE
};

/// Places props on painted ground.
pub(super) struct Dresser<'a> {
    pub(super) land: &'a Land,
    pub(super) tiles: &'a TileGrid,
    pub(super) catalog: &'a PropCatalog,
    pub(super) random_generator: &'a mut ChaCha8Rng,
    pub(super) exit: IVec2,
    /// Ground taken by solid props, as (minimum, maximum) corners in pixels.
    pub(super) solids: Vec<(Vec2, Vec2)>,
    pub(super) props: Vec<PropPlacement>,
}

impl Dresser<'_> {
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.random_generator.random_range(low..high)
    }

    fn pick<'a>(&mut self, mix: Mix<'a>) -> &'a str {
        let total = mix.iter().map(|(_, weight)| weight).sum::<f32>();
        let mut left = self.random(0.0, total);
        for (name, weight) in mix {
            left -= weight;
            if left < 0.0 {
                return name;
            }
        }
        mix[0].0
    }

    /// Stands a prop with its foot at `at`, if there is room. Returns whether there was.
    fn put(&mut self, name: &str, at: Vec2, fit: Fit) -> MapResult<bool> {
        let id = self.catalog.id(name)?;
        let flipped = fit
            .flipped
            .unwrap_or_else(|| self.random_generator.random_bool(0.5));
        let placement = PropPlacement {
            prop: id,
            foot: (at * TILE_SIZE as f32).round().as_ivec2(),
            flipped,
            art: if self.land.ash_at(at) > 0.5 {
                PropArt::War
            } else {
                PropArt::Faded
            },
        };
        if let Some(area) = placement.blocked_area(self.catalog.spec(id)) {
            if !fit.forced && !self.has_room(area, fit) {
                return Ok(false);
            }
            self.solids.push(area);
        }
        self.props.push(placement);
        Ok(true)
    }

    fn has_room(&self, (min, max): (Vec2, Vec2), fit: Fit) -> bool {
        let tile_size = TILE_SIZE as f32;
        let middle = f32::midpoint(min.x, max.x);
        let on_open_ground = [min.x, middle, max.x].iter().all(|&x| {
            [min.y, max.y].iter().all(|&y| {
                let at = Vec2::new(x, y) / tile_size;
                self.tiles.get(at.floor().as_ivec2()).is_some_and(|kind| {
                    !matches!(kind, TileKind::Water | TileKind::Deck | TileKind::Pit)
                }) && self.land.road_distance(at) >= fit.road
                    && at.distance(tile_center(self.exit)) >= 2.0
            })
        });
        on_open_ground
            && self.solids.iter().all(|(other_min, other_max)| {
                min.x - fit.gap >= other_max.x
                    || other_min.x - fit.gap >= max.x
                    || min.y - fit.gap >= other_max.y
                    || other_min.y - fit.gap >= max.y
            })
    }

    /// The boards the player arrives on, and what a ferryman leaves beside them.
    pub(super) fn dress_landing(&mut self, landing: IVec2) -> MapResult<()> {
        let shore = landing.as_vec2();
        // The boards' lower end reaches two pixels past the last deck tile.
        let boards = shore - Vec2::new(0.0, 4.0 + 2.0 / TILE_SIZE as f32);
        self.put("dock_short", boards, FRONT)?;
        self.put("canoe", shore + Vec2::new(-2.6, -2.2), FRONT)?;
        self.put("mooring", shore + Vec2::new(1.6, 0.35), FRONT)?;
        self.put("signpost", shore + Vec2::new(2.0, 1.4), FRONT)?;
        Ok(())
    }

    /// The Kingdom's palisade across the road, its gate broken in.
    pub(super) fn dress_gate(&mut self) -> MapResult<()> {
        let foot = self.land.gate_foot();
        for (across, flipped, name) in [
            (0.0, false, "gate_broken"),
            (-2.45, false, "palisade"),
            (2.45, true, "palisade"),
            (-4.85, false, "palisade"),
            (4.85, true, "palisade"),
        ] {
            let fit = Fit {
                flipped: Some(flipped),
                ..FORCED
            };
            self.put(name, foot + Vec2::new(across, 0.0), fit)?;
        }
        self.put("banner", foot + Vec2::new(-1.9, -1.1), FRONT)?;
        self.put("brazier", foot + Vec2::new(2.2, -1.3), FRONT)?;
        Ok(())
    }

    /// Stands a prop on the ring around a clearing's floor, `angle` degrees from the east,
    /// trying a few spots. `stretch` moves it in or out.
    fn ring(
        &mut self,
        clearing: &Clearing,
        name: &str,
        angle: f32,
        stretch: f32,
        fit: Fit,
    ) -> MapResult<()> {
        const RING: Vec2 = Vec2::new(7.6, 5.4);
        for _ in 0..6 {
            let direction = Vec2::from_angle(angle.to_radians() + self.random(-0.16, 0.16));
            let at = clearing.center + direction * RING * stretch * self.random(0.9, 1.08);
            if self.put(name, at, fit)? {
                break;
            }
        }
        Ok(())
    }

    /// Rings a clearing with what its theme left there. The floor inside stays clear.
    pub(super) fn dress_clearing(&mut self, clearing: &Clearing, theme: Theme) -> MapResult<()> {
        // Half of all clearings are mirrored, so two of a theme differ.
        let mirrored = self.random_generator.random_bool(0.5);
        let turn = |angle: f32| if mirrored { 180.0 - angle } else { angle };
        let side = if mirrored { -1.0 } else { 1.0 };
        let center = clearing.center;
        let rings: &[(&str, f32, f32)] = match theme {
            Theme::Farm => &[
                ("cart", 150.0, 1.0),
                ("chopping_block", 175.0, 1.0),
                ("stump", 205.0, 1.0),
                ("rock_moss", 235.0, 1.0),
                ("log_pile", 300.0, 1.0),
                ("hollow_log", 325.0, 1.0),
            ],
            Theme::Stones => &[
                ("boulders", 12.0, 1.05),
                ("standing_stone", 35.0, 1.0),
                ("standing_stone", 62.0, 1.0),
                ("standing_stone", 90.0, 1.0),
                ("standing_stone", 118.0, 1.0),
                ("standing_stone", 146.0, 1.0),
                ("cairn", 168.0, 1.0),
                ("boulder", 200.0, 1.0),
                ("boulder", 245.0, 1.05),
                ("low_stone", 325.0, 1.0),
            ],
            Theme::Felled => &[
                ("cart_broken", 8.0, 1.0),
                ("stump", 25.0, 0.9),
                ("stump", 50.0, 1.1),
                ("log", 65.0, 0.85),
                ("stump", 80.0, 1.05),
                ("coppice", 105.0, 0.95),
                ("log_pile", 120.0, 1.05),
                ("stump", 135.0, 0.85),
                ("log", 160.0, 1.0),
                ("stump", 195.0, 1.0),
                ("stump", 215.0, 1.1),
                ("log", 300.0, 1.0),
                ("stump", 320.0, 0.95),
                ("crate_broken", 350.0, 0.95),
            ],
            Theme::Camp => &[
                ("tent", 62.0, 1.05),
                ("tent", 100.0, 1.05),
                ("tent", 140.0, 1.08),
                ("brazier", 85.0, 0.6),
                ("banner", 80.0, 0.8),
                ("banner", 170.0, 0.95),
                ("chest_looted", 45.0, 0.78),
                ("crate_row", 28.0, 1.0),
                ("barrel", 12.0, 1.0),
                ("crates", 345.0, 0.95),
                ("barricade", 198.0, 1.0),
                ("barricade", 222.0, 1.0),
                ("barricade", 318.0, 1.0),
            ],
        };
        for &(name, angle, stretch) in rings {
            // Tents, crates and banners have a front; what the woods and farms leave does not.
            let fit = if theme == Theme::Camp && name != "barricade" {
                FRONT
            } else {
                LOOSE
            };
            self.ring(clearing, name, turn(angle), stretch, fit)?;
        }
        match theme {
            Theme::Farm => {
                for (x, y) in [(1.35, 4.9), (3.2, 5.0), (5.05, 5.1)] {
                    let fence = center + Vec2::new(side * x, y);
                    self.put(
                        "wattle",
                        fence,
                        Fit {
                            flipped: Some(false),
                            ..FORCED
                        },
                    )?;
                }
                for x in [2.6, 4.7] {
                    self.put("garden", center + Vec2::new(side * x, 6.3), FRONT)?;
                }
                self.put("crop_sparse", center + Vec2::new(-side * 1.5, -3.0), FRONT)?;
            }
            Theme::Stones => {
                self.put("low_stone", center + Vec2::new(side * 0.6, 2.8), LOOSE)?;
                self.put("old_remains", center + Vec2::new(side * 3.0, -3.2), LOOSE)?;
            }
            Theme::Felled => {
                for name in ["wood_chips", "faggot", "twigs", "wood_chips"] {
                    self.drop_near(center, name)?;
                }
                self.drop_near(center, "shield")?;
            }
            Theme::Camp => {
                for name in ["shield", "helm", "arrows", "shield", "bones", "crow"] {
                    self.drop_near(center, name)?;
                }
                self.put("fallen", center + Vec2::new(-side * 4.0, -3.4), LOOSE)?;
            }
        }
        Ok(())
    }

    /// Drops something flat somewhere on a clearing's floor.
    fn drop_near(&mut self, center: Vec2, name: &str) -> MapResult<()> {
        let at = center + Vec2::new(self.random(-7.0, 7.0), self.random(-4.5, 3.5));
        self.put(name, at, LOOSE)?;
        Ok(())
    }

    /// Pinches each neck with something solid on both sides of the road.
    pub(super) fn dress_necks(&mut self) -> MapResult<()> {
        const NORTH: Mix = &[
            ("boulders", 1.0),
            ("boulder", 1.0),
            ("thicket", 1.0),
            ("hollow_log", 1.0),
        ];
        const SOUTH: Mix = &[
            ("boulder", 1.0),
            ("log", 1.0),
            ("stump_big", 0.6),
            ("rock_moss", 1.0),
        ];
        let close = Fit { road: 1.5, ..LOOSE };
        let land = self.land;
        for ends in land.clearings.windows(2) {
            let middle = f32::midpoint(ends[0].center.x, ends[1].center.x);
            for _ in 0..2 {
                let x = middle + self.random(-3.0, 3.0);
                let north = Vec2::new(x, land.forest_edge(x) - self.random(0.4, 1.1));
                let name = self.pick(NORTH);
                self.put(name, north, close)?;
                let x = middle + self.random(-3.5, 3.5);
                let south = Vec2::new(x, land.bank(x) + self.random(0.6, 1.1));
                let name = self.pick(SOUTH);
                self.put(name, south, close)?;
            }
        }
        Ok(())
    }

    /// What the Kingdom's soldiers left behind, thicker toward the gate.
    pub(super) fn drop_litter(&mut self) -> MapResult<()> {
        const LITTER: Mix = &[
            ("stump", 4.0),
            ("shield", 2.0),
            ("arrows", 2.0),
            ("helm", 1.0),
            ("bones", 1.0),
            ("stake", 1.0),
            ("crow", 1.0),
            ("burnt_sticks", 1.0),
        ];
        let land = self.land;
        for _ in 0..5 * land.clearings.len() {
            let x = 12.0 + (land.size.x - 22.0) * self.random(0.0, 1.0).sqrt();
            let at = Vec2::new(x, land.course_at(x) + self.random(-4.0, 4.0));
            if self.random(0.0, 1.0) < x / land.size.x {
                let name = self.pick(LITTER);
                self.put(name, at, LOOSE)?;
            }
        }
        let last = land.clearings[land.clearings.len() - 1].center.x;
        let x = f32::midpoint(last, land.gate_foot().x) - 1.0;
        let wreck = Vec2::new(x, land.forest_edge(x) - 1.6);
        self.put("cart_broken", wreck, LOOSE)?;
        Ok(())
    }

    /// Fills the thicket with trees, lines the far bank, and lets a few stand in the open.
    pub(super) fn grow_forest(&mut self) -> MapResult<()> {
        /// Rows of forest worth growing past what the player can see from open ground.
        const DEPTH: f32 = 12.0;
        const FAR_BANK: Mix = &[("oak", 4.0), ("thicket", 1.4), ("slim_tree", 0.5)];
        let land = self.land;
        let gate = land.gate_foot();
        let mut y = -1.2;
        while y < land.size.y + 2.5 {
            let mut x = self.random(-0.6, 0.4);
            while x < land.size.x + 0.6 {
                let at = Vec2::new(x + self.random(-0.5, 0.5), y + self.random(-0.45, 0.45));
                x += 2.15;
                let edge = land.forest_edge(at.x);
                // A trunk on the very edge would stand in a tile that does not block.
                let deep = land.in_forest(at - Vec2::new(0.0, 0.15));
                let on_way_out = (at.x - gate.x).abs() < 2.4 && at.y < gate.y + 5.0;
                if deep && !on_way_out && at.y < edge + DEPTH {
                    let front = at.y < edge + 2.5;
                    let dead = 5.0 * land.ash_at(at);
                    let crowded = front && (at.x - gate.x).abs() < 5.0;
                    let mix = [
                        ("pine", 3.0),
                        ("oak", if crowded { 0.0 } else { 2.6 }),
                        ("thicket", if front { 2.2 } else { 1.4 }),
                        ("slim_tree", if front { 1.8 } else { 0.5 }),
                        ("dead_tree", dead),
                        ("ember_tree", 0.25 * dead),
                    ];
                    let name = self.pick(&mix);
                    self.put(name, at, FORCED)?;
                } else if at.y < land.far_bank(at.x) - 3.0 && self.random(0.0, 1.0) < 0.8 {
                    let name = self.pick(FAR_BANK);
                    self.put(name, at, FORCED)?;
                }
            }
            y += 1.45;
        }
        for _ in 0..7 * land.clearings.len() {
            let x = self.random(13.0, land.size.x - 12.0);
            let at = Vec2::new(x, land.forest_edge(x) - self.random(0.8, 2.6));
            let mix = [
                ("slim_tree", 3.0),
                ("pine", 2.0),
                ("coppice", 1.5),
                ("stump", 1.5),
                ("shrub_flower", 1.5),
                ("dead_tree", 2.0 * x / land.size.x),
            ];
            let name = self.pick(&mix);
            self.put(name, at, Fit { gap: 40.0, ..LOOSE })?;
        }
        Ok(())
    }

    /// Grows grass, flowers and stones in drifts: thick along the forest and the water, thin
    /// where people fight, so enemies stay easy to read.
    pub(super) fn scatter_clutter(&mut self) -> MapResult<()> {
        const STEP: f32 = 0.72;
        const ROAD: Mix = &[
            ("pebbles", 5.0),
            ("pebble", 2.0),
            ("twigs", 1.0),
            ("gravel_heap", 0.4),
        ];
        let columns = (self.land.size.x / STEP) as i32;
        let rows = (self.land.size.y / STEP) as i32;
        for row in 0..rows {
            for column in 0..columns {
                let jitter = Vec2::new(self.random(0.0, 0.7), self.random(0.0, 0.7));
                let at = IVec2::new(column, row).as_vec2() * STEP + jitter;
                let Some(kind) = self.tiles.get(at.floor().as_ivec2()) else {
                    continue;
                };
                let roll = self.random(0.0, 1.0);
                let name = match kind {
                    TileKind::Water => {
                        let from_banks =
                            (self.land.bank(at.x) - at.y).min(at.y - self.land.far_bank(at.x));
                        (from_banks > 1.1 && roll < 0.022).then_some("lily")
                    }
                    TileKind::Ground | TileKind::Mud | TileKind::Cobblestone => {
                        (roll < 0.035).then(|| self.pick(ROAD))
                    }
                    TileKind::Grass | TileKind::Thicket => {
                        (roll < self.growth(at)).then(|| self.pick_growth(at))
                    }
                    _ => None,
                };
                if let Some(name) = name {
                    self.put(name, at, Fit { gap: 26.0, ..LOOSE })?;
                }
            }
        }
        Ok(())
    }

    /// Chance that something grows at a spot of grass.
    fn growth(&self, at: Vec2) -> f32 {
        let land = self.land;
        let bank = land.bank(at.x);
        let thickness = if at.y < bank {
            0.30
        } else {
            let edge = (land.forest_edge(at.x) - at.y)
                .min(at.x - land.west_edge(at.y))
                .min(land.east_edge(at.y) - at.x);
            if edge < -1.2 {
                return 0.0;
            }
            0.05 + 0.42 * ease(1.0 - edge.abs() / 2.6) + 0.30 * ease(1.0 - (at.y - bank) / 2.0)
        };
        let on_floor = land
            .clearings
            .iter()
            .any(|clearing| ((at - clearing.center) / Vec2::new(7.2, 5.2)).length_squared() < 1.0);
        let between_drifts = land.noise.at(at.x / 3.4 + 11.0, at.y / 3.4) < 0.45;
        let floor_share = if on_floor { 0.25 } else { 1.0 };
        let drift_share = if between_drifts { 0.25 } else { 1.0 };
        thickness * floor_share * drift_share
    }

    /// What grows at a spot: neighbours share a kind, so plants stand in families.
    fn pick_growth(&mut self, at: Vec2) -> &'static str {
        const BANK: Mix<'static> = &[
            ("cattail", 4.0),
            ("grass_green", 2.0),
            ("river_stones", 1.5),
            ("reeds", 1.2),
            ("rock_moss", 1.0),
        ];
        const WAR: Mix<'static> = &[
            ("grass_dead", 5.0),
            ("bush_burnt", 1.5),
            ("bush_dry", 1.5),
            ("pebbles", 2.0),
            ("burnt_sticks", 0.8),
            ("stump_burnt", 0.6),
            ("rock_grey", 1.0),
        ];
        const DRY: Mix<'static> = &[
            ("grass_tall", 3.0),
            ("grass_brown", 3.0),
            ("grass_dead", 2.0),
            ("bush_dry", 1.5),
            ("rock_grey", 0.8),
        ];
        const SHADY: Mix<'static> = &[
            ("fern", 4.0),
            ("mushrooms", 2.0),
            ("ground_leaf", 2.0),
            ("bush", 1.5),
            ("rock_moss", 1.0),
        ];
        const FLOWERS: Mix<'static> = &[
            ("grass_green", 3.0),
            ("flowers_white", 2.0),
            ("flowers_blue", 2.0),
            ("bush_flower", 1.0),
        ];
        const GREEN: Mix<'static> = &[
            ("grass_green", 4.0),
            ("grass_tall", 2.0),
            ("bush", 1.4),
            ("bush_round", 1.0),
            ("bush_berry", 1.0),
            ("flowers_yellow", 0.8),
        ];
        if self.land.ash_at(at) > 0.6 {
            return self.pick(WAR);
        }
        let bank = self.land.bank(at.x);
        let from_water = if at.y >= bank {
            at.y - bank
        } else {
            self.land.far_bank(at.x) - at.y
        };
        if from_water < 1.0 && self.random(0.0, 1.0) < 0.75 {
            return self.pick(BANK);
        }
        let family = self.land.noise.at(at.x / 7.5 + 40.0, at.y / 7.5 + 5.0);
        self.pick(if family < 0.36 {
            DRY
        } else if family < 0.5 {
            SHADY
        } else if family < 0.62 {
            FLOWERS
        } else {
            GREEN
        })
    }
}
