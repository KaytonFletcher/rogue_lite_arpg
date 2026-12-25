use std::f32::consts::PI;

use bevy::prelude::*;
use rand::RngExt;
use serde::Deserialize;

use crate::prelude::*;
use crate::world::specks::Specks;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, move_critters.in_set(VfxSystems::Animate));
}

/// Small animals that keep out of the player's way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CritterKind {
    /// Hops about its find and flies off when someone comes near.
    Crow,
    /// Pecks about the yard and scurries aside.
    Hen,
}

/// Its frames, in sheet order: standing, pecking, then two of wings or of legs.
const STAND: usize = 0;
const PECK: usize = 1;
const MOVE: [usize; 2] = [2, 3];

#[derive(Component)]
pub(super) struct Critter {
    kind: CritterKind,
    frames: Vec<Rect>,
    home: Vec2,
    foot: Vec2,
    faces_right: bool,
    doing: Doing,
    /// Seconds spent on it.
    spent: f32,
}

#[derive(Clone, Copy)]
enum Doing {
    Rest {
        until: f32,
    },
    Peck {
        until: f32,
    },
    Hop {
        from: Vec2,
        to: Vec2,
        lasts: f32,
    },
    Fly {
        velocity: Vec2,
    },
    /// Out of sight until the player has gone.
    Away,
}

impl Critter {
    pub(super) fn new(kind: CritterKind, frames: Vec<Rect>, home: Vec2, faces_right: bool) -> Self {
        Self {
            kind,
            frames,
            home,
            foot: home,
            faces_right,
            doing: Doing::Rest {
                until: (home.x * 0.37).rem_euclid(2.0),
            },
            spent: 0.0,
        }
    }

    fn start(&mut self, doing: Doing) {
        self.doing = doing;
        self.spent = 0.0;
    }

    fn hop_to(&mut self, to: Vec2, lasts: f32) {
        let to = to.round();
        self.faces_right = to.x > self.foot.x;
        self.start(Doing::Hop {
            from: self.foot,
            to,
            lasts,
        });
    }

    /// Picks what to do next when nothing disturbs it.
    fn idle(&mut self) {
        let mut random = rand::rng();
        if random.random_bool(0.5) {
            self.start(Doing::Peck {
                until: random.random_range(0.6..1.6),
            });
            return;
        }
        let (step, roams, lasts) = match self.kind {
            CritterKind::Crow => (9.0, 16.0, 0.2),
            CritterKind::Hen => (18.0, 34.0, 0.9),
        };
        let mut to = self.foot
            + Vec2::new(
                random.random_range(-1.0..1.0),
                random.random_range(-0.5..0.5),
            ) * step;
        if to.distance(self.home) > roams {
            to = self.foot.move_towards(self.home, step);
        }
        self.hop_to(to, lasts);
    }

    /// Carries on for `seconds`. Returns the frame to show and the height above the ground.
    fn go_on(&mut self, seconds: f32, home_in_view: bool) -> (usize, f32) {
        self.spent += seconds;
        let spent = self.spent;
        let mut random = rand::rng();
        match self.doing {
            Doing::Rest { until } => {
                if spent > until {
                    self.idle();
                }
                (STAND, 0.0)
            }
            Doing::Peck { until } => {
                if spent > until {
                    self.start(Doing::Rest {
                        until: random.random_range(0.5..2.5),
                    });
                }
                let is_down = (spent * 2.0).fract() < 0.5;
                (if is_down { PECK } else { STAND }, 0.0)
            }
            Doing::Hop { from, to, lasts } => {
                let along = (spent / lasts).min(1.0);
                self.foot = from.lerp(to, along);
                if along >= 1.0 {
                    self.start(Doing::Rest {
                        until: random.random_range(0.4..2.0),
                    });
                }
                match self.kind {
                    CritterKind::Crow => (STAND, ((along * PI).sin() * 3.0).round()),
                    CritterKind::Hen => {
                        let steps = if lasts < 0.5 { 14.0 } else { 7.0 };
                        (MOVE[(spent * steps) as usize % 2], 0.0)
                    }
                }
            }
            Doing::Fly { velocity } => {
                self.foot.x += velocity.x * seconds;
                if spent > FLIGHT {
                    self.start(Doing::Away);
                }
                (
                    MOVE[(spent * 9.0) as usize % 2],
                    (velocity.y * spent).round(),
                )
            }
            Doing::Away => {
                if spent > STAYS_AWAY && !home_in_view {
                    self.foot = self.home;
                    self.start(Doing::Rest { until: 1.0 });
                }
                (STAND, 0.0)
            }
        }
    }

    fn flee(&mut self, from_player: Vec2) {
        let side = if from_player.x < 0.0 { -1.0 } else { 1.0 };
        match self.kind {
            CritterKind::Crow => {
                self.faces_right = side > 0.0;
                self.start(Doing::Fly {
                    velocity: Vec2::new(side * 120.0, 85.0),
                });
            }
            CritterKind::Hen => {
                // Round the player rather than off into the river.
                let mut to = self.foot + from_player.normalize_or(Vec2::X) * 26.0;
                if to.distance(self.home) > 60.0 {
                    to = self.home + from_player.normalize_or(Vec2::X).perp() * 20.0;
                }
                self.hop_to(to, 0.3);
            }
        }
    }
}

/// How near the player may come, in world units.
fn shy_of(kind: CritterKind) -> f32 {
    match kind {
        CritterKind::Crow => 58.0,
        CritterKind::Hen => 28.0,
    }
}

/// Seconds a crow is seen flying before it has left.
const FLIGHT: f32 = 2.6;
/// How soon a crow dares to come back, once its spot is out of sight.
const STAYS_AWAY: f32 = 15.0;
/// Shadows lie on the ground, over the baked ones.
const SHADOW_Z: f32 = 1.15;

fn move_critters(
    time: Res<Time>,
    player: Single<&Transform, With<Player>>,
    map: Res<TileToWorld>,
    mut specks: ResMut<Specks>,
    mut critters: Query<(&mut Critter, &mut Transform, &mut Sprite), Without<Player>>,
) {
    let player_feet = player.translation.truncate() + Vec2::Y * CHARACTER_FEET_POS_OFFSET;
    let map_height = map.map_size.y as f32 * map.tile_size.y;
    for (mut critter, mut transform, mut sprite) in &mut critters {
        let is_gone = matches!(critter.doing, Doing::Away | Doing::Fly { .. });
        if !is_gone && !specks.seen().contains(critter.foot) {
            continue;
        }
        let from_player = critter.foot - player_feet;
        let is_calm = matches!(critter.doing, Doing::Rest { .. } | Doing::Peck { .. });
        if is_calm && from_player.length() < shy_of(critter.kind) {
            critter.flee(from_player);
        }
        let home_in_view = specks.seen().contains(critter.home);
        let (frame, height) = critter.go_on(time.delta_secs(), home_in_view);

        // Fliers pass over everything that stands.
        let is_flying = matches!(critter.doing, Doing::Fly { .. });
        let z = if is_flying {
            ZLayer::InAir.z()
        } else {
            ZLayer::OnGround.z() - YSort::sort_depth(critter.foot.y, map_height)
        };
        let region = critter.frames[frame];
        let foot = critter.foot.round();
        // Frames of an odd width stand with their middle column on the foot.
        let middle = Vec2::new(region.width() % 2.0 / 2.0, region.height() / 2.0 + height);
        transform.translation = (foot + middle).extend(z);
        sprite.rect = Some(region);
        sprite.flip_x = critter.faces_right;
        let is_away = matches!(critter.doing, Doing::Away);
        sprite.color.set_alpha(if is_away { 0.0 } else { 1.0 });
        if !is_away {
            // The higher it is, the fainter its shadow and the further from the sun.
            let shade = Color::srgb_u8(6, 10, 18).with_alpha(0.3 / (1.0 + height / 30.0));
            let shadow = foot + Vec2::new(height * 0.8, height * -0.1);
            for (corner, width) in [
                ((-4.0, 0.0), 8.0),
                ((-3.0, -1.0), 10.0),
                ((-1.0, -2.0), 8.0),
            ] {
                specks.draw(
                    shadow + Vec2::from(corner),
                    Vec2::new(width, 1.0),
                    SHADOW_Z,
                    shade,
                );
            }
        }
    }
}
