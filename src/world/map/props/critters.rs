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
        critter.spent += time.delta_secs();
        let spent = critter.spent;
        let from_player = critter.foot - player_feet;
        let is_calm = matches!(critter.doing, Doing::Rest { .. } | Doing::Peck { .. });
        if is_calm && from_player.length() < shy_of(critter.kind) {
            critter.flee(from_player);
        }

        let mut height = 0.0;
        let mut frame = STAND;
        match critter.doing {
            Doing::Rest { until } => {
                if spent > until {
                    critter.idle();
                }
            }
            Doing::Peck { until } => {
                if (spent * 4.0) as u32 % 2 == 0 {
                    frame = PECK;
                }
                if spent > until {
                    critter.start(Doing::Rest {
                        until: rand::rng().random_range(0.5..2.5),
                    });
                }
            }
            Doing::Hop { from, to, lasts } => {
                let along = (spent / lasts).min(1.0);
                critter.foot = from.lerp(to, along).round();
                match critter.kind {
                    CritterKind::Crow => height = (along * std::f32::consts::PI).sin() * 3.0,
                    CritterKind::Hen => {
                        let pace = 26.0 * from.distance(to) / 18.0 / lasts.max(0.5);
                        frame = MOVE[(spent * pace.clamp(6.0, 14.0)) as usize % 2];
                    }
                }
                if along >= 1.0 {
                    critter.start(Doing::Rest {
                        until: rand::rng().random_range(0.4..2.0),
                    });
                }
            }
            Doing::Fly { velocity } => {
                height = velocity.y * spent;
                critter.foot.x += velocity.x * time.delta_secs();
                frame = MOVE[(spent * 9.0) as usize % 2];
                if spent > FLIGHT {
                    critter.start(Doing::Away);
                }
            }
            Doing::Away => {
                if spent > STAYS_AWAY && !specks.seen().contains(critter.home) {
                    critter.foot = critter.home;
                    critter.start(Doing::Rest { until: 1.0 });
                }
            }
        }

        let shown = if matches!(critter.doing, Doing::Away) {
            0.0
        } else {
            1.0
        };
        if sprite.color.alpha() != shown {
            sprite.color.set_alpha(shown);
        }
        let size = critter.frames[frame].size();
        // Fliers pass over everything that stands.
        let z = if matches!(critter.doing, Doing::Fly { .. }) {
            ZLayer::InAir.z()
        } else {
            ZLayer::OnGround.z() - YSort::sort_depth(critter.foot.y, map_height)
        };
        let middle = critter.foot + Vec2::new(0.0, (size.y / 2.0 + height).round());
        transform.translation = middle.extend(z);
        sprite.rect = Some(critter.frames[frame]);
        sprite.flip_x = critter.faces_right;
        if shown > 0.0 {
            // Higher up, a smaller and fainter shadow further from the sun.
            let shade = Color::srgba_u8(6, 10, 18, 77).with_alpha(0.3 / (1.0 + height / 30.0));
            let away = Vec2::new((height * 0.8).round(), -(height * 0.1).round());
            let corner = critter.foot + away;
            specks.draw(
                corner - Vec2::new(4.0, 1.0),
                Vec2::new(10.0, 2.0),
                SHADOW_Z,
                shade,
            );
            specks.draw(
                corner - Vec2::new(2.0, 2.0),
                Vec2::new(9.0, 1.0),
                SHADOW_Z,
                shade,
            );
        }
    }
}
