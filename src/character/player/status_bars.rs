use bevy::prelude::*;

use super::action_bar::{self, action_bar};
use crate::interval::fraction_of_max;
use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            update_experience_bar,
            track_mana,
            track_health,
            draw_attribute_bars,
            shrink_lost_amounts,
            dim_low_health,
        )
            .chain()
            .in_set(InGameSystems::HudOverlay)
            // Cooldown indicators and the bars are different UI nodes.
            .ambiguous_with(action_bar::update_cooldowns),
    );

    app.add_observer(despawn_all::<Restart, PlayerOverlay>);
}

#[derive(Component, Default, Clone)]
struct PlayerOverlay;

#[derive(Component, Default, Clone)]
struct ManaBar;

#[derive(Component, Default, Clone)]
struct HealthBar;

/// The attribute a bar shows, in points.
#[derive(Component, Clone)]
struct AttributeBar {
    current: f32,
    max: f32,
    /// Points lost lately, shown as a pale tail that shrinks away.
    lost: f32,
}

impl Default for AttributeBar {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
            lost: 0.0,
        }
    }
}

impl AttributeBar {
    /// Takes on the attribute's new values. What was lost since the last ones joins the tail.
    fn track(&mut self, current: f32, max: f32) {
        self.lost = (self.lost + self.current - current).max(0.0);
        self.current = current;
        self.max = max;
    }

    /// Length of the hollow the fill runs in, in art pixels.
    fn hollow_length(&self) -> f32 {
        self.max
            .round()
            .clamp(SHORTEST_HOLLOW_PIXELS, LONGEST_HOLLOW_PIXELS)
    }

    /// Lengths of the fill and of the tail behind it, in whole art pixels.
    fn fill_and_tail_lengths(&self) -> (f32, f32) {
        let hollow = self.hollow_length();
        let pixels = |points: f32| {
            fraction_of_max(points, self.max).map_or(0.0, |fraction| (fraction * hollow).round())
        };
        // The last point still shows.
        let shortest_fill = if self.current > 0.0 { 1.0 } else { 0.0 };
        let fill = pixels(self.current).max(shortest_fill);
        let tail = pixels(self.current + self.lost) - fill;
        (fill, tail.max(0.0))
    }
}

/// The part of a bar that is still full.
#[derive(Component, Default, Clone)]
struct BarFill;

/// The amount just lost, behind the fill.
#[derive(Component, Default, Clone)]
struct BarTail;

/// Darkens the health bar between heartbeats when health is low.
#[derive(Component, Default, Clone)]
struct LowHealthShade;

#[derive(Component, Debug, Default, Clone)]
struct ExperienceBar;

// An attribute of 100 points has a hollow 100 art pixels long.
const SHORTEST_HOLLOW_PIXELS: f32 = 24.0;
/// Larger attributes share this length, so a bar never leaves its corner of the screen.
const LONGEST_HOLLOW_PIXELS: f32 = 240.0;

/// Points per second by which the pale "amount lost" of health or mana shrinks.
const LOST_POINTS_PER_SECOND: f32 = 20.0;

/// Share of health below which the bar beats.
const LOW_HEALTH_FRACTION: f32 = 0.25;
const HEARTBEAT_SECONDS: f32 = 1.3;
/// When the two bright beats of a heartbeat start, and how long each lasts.
const BEAT_STARTS: [f32; 2] = [0.0, 0.26];
const BEAT_SECONDS: f32 = 0.14;
const LOW_HEALTH_SHADE_COLOR: Color = Color::srgba_u32(0x16_0A05_80);

/// How one attribute's bar looks: its frame, and its fills in `ui/fills.png`. In art pixels,
/// from `tools/ui/build_ui.py`.
#[derive(Clone, Copy)]
struct BarLook {
    frame: &'static str,
    frame_height: f32,
    /// The hollow in the frame the fill runs in.
    hollow_top: f32,
    hollow_height: f32,
    fill: FillLook,
    tail: FillLook,
}

/// Index of a pair of columns in `ui/fills.png`: the fill, and the lit column that ends it.
#[derive(Clone, Copy)]
struct FillLook(f32);

const HEALTH_LOOK: BarLook = BarLook {
    frame: "ui/health_frame.png",
    frame_height: 14.0,
    hollow_top: 4.0,
    hollow_height: 6.0,
    fill: FillLook(0.0),
    tail: FillLook(2.0),
};
const MANA_LOOK: BarLook = BarLook {
    frame: "ui/breath_frame.png",
    frame_height: 12.0,
    hollow_top: 4.0,
    hollow_height: 4.0,
    fill: FillLook(1.0),
    tail: FillLook(3.0),
};
const EXPERIENCE_FILL: FillLook = FillLook(4.0);

/// What the bar frames take up left and right of the hollow.
const FRAME_LEFT_PIXELS: f32 = 18.0;
const FRAME_RIGHT_PIXELS: f32 = 8.0;

pub(super) fn spawn_player_overlay(mut commands: Commands) {
    commands.spawn_scene(bsn! {
        PlayerOverlay
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            padding: art_px(8.0),
        }
        Children [
            // Top left container for health and mana bars
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: art_px(2.0),
            }
            Children [
                HealthBar
                @attribute_bar(HEALTH_LOOK)
                Children [
                    LowHealthShade
                    Node {
                        position_type: PositionType::Absolute,
                        left: art_px(FRAME_LEFT_PIXELS),
                        right: art_px(FRAME_RIGHT_PIXELS),
                        top: art_px({HEALTH_LOOK.hollow_top}),
                        height: art_px({HEALTH_LOOK.hollow_height}),
                    }
                    BackgroundColor(Color::NONE)
                ]
                --
                ManaBar
                @attribute_bar(MANA_LOOK)
            ]
            --
            @spacer()
            --
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexEnd,
            }
            Children [
                @experience_bar()
                --
                @action_bar()
            ]
        ]
    });
}

/// A framed bar showing an attribute, with a pale tail for the amount just lost.
fn attribute_bar(look: BarLook) -> impl Scene {
    let ends = BorderRect {
        min_inset: Vec2::new(FRAME_LEFT_PIXELS, 0.0),
        max_inset: Vec2::new(FRAME_RIGHT_PIXELS, 0.0),
    };
    let BarLook {
        hollow_top,
        hollow_height,
        ..
    } = look;
    bsn! {
        AttributeBar
        @sliced_art(look.frame, ends)
        Node { height: art_px({look.frame_height}) }
        Children [
            BarFill
            @bar_fill(look.fill, hollow_top, hollow_height)
            Node { left: art_px(FRAME_LEFT_PIXELS) }
            --
            BarTail
            @bar_fill(look.tail, hollow_top, hollow_height)
        ]
    }
}

/// A strip of `ui/fills.png` in a bar's hollow, closed by a lit column at its right end.
fn bar_fill(FillLook(index): FillLook, top: f32, height: f32) -> impl Scene {
    let column = |offset: f32| {
        let left = 2.0 * index + offset;
        Rect::new(left, 0.0, left + 1.0, height)
    };
    let (body, end) = (column(0.0), column(1.0));
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            top: art_px(top),
            height: art_px(height),
            overflow: Overflow::clip(),
        }
        Children [
            @cropped_art("ui/fills.png", body)
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
            }
            --
            @cropped_art("ui/fills.png", end)
            Node {
                position_type: PositionType::Absolute,
                right: px(0),
                width: art_px(1.0),
                height: percent(100),
            }
        ]
    }
}

fn track_health(
    player_health: Single<&Health, (With<Player>, Changed<Health>)>,
    mut health_bar: Single<&mut AttributeBar, With<HealthBar>>,
) {
    health_bar.track(player_health.hp, player_health.max_hp);
}

fn track_mana(
    player_mana: Single<&Mana, (With<Player>, Changed<Mana>)>,
    mut mana_bar: Single<&mut AttributeBar, With<ManaBar>>,
) {
    mana_bar.track(player_mana.current, player_mana.max);
}

fn draw_attribute_bars(
    mut bars: Query<
        (&AttributeBar, &mut Node, &Children),
        (Changed<AttributeBar>, Without<BarFill>, Without<BarTail>),
    >,
    mut fills: Query<&mut Node, (With<BarFill>, Without<BarTail>)>,
    mut tails: Query<&mut Node, (With<BarTail>, Without<BarFill>)>,
) {
    for (bar, mut frame, children) in &mut bars {
        frame.width = art_px(FRAME_LEFT_PIXELS + bar.hollow_length() + FRAME_RIGHT_PIXELS);
        let (fill_length, tail_length) = bar.fill_and_tail_lengths();
        for &child in children {
            if let Ok(mut fill) = fills.get_mut(child) {
                fill.width = art_px(fill_length);
            } else if let Ok(mut tail) = tails.get_mut(child) {
                tail.left = art_px(FRAME_LEFT_PIXELS + fill_length);
                tail.width = art_px(tail_length);
            }
        }
    }
}

fn shrink_lost_amounts(mut bars: Query<&mut AttributeBar>, time: Res<Time>) {
    for mut bar in &mut bars {
        if bar.lost > 0.0 {
            bar.lost = (bar.lost - LOST_POINTS_PER_SECOND * time.delta_secs()).max(0.0);
        }
    }
}

/// Shades the health bar while health is low, except on the two beats of a slow heartbeat.
fn dim_low_health(
    health_bar: Single<&AttributeBar, With<HealthBar>>,
    mut shade: Single<&mut BackgroundColor, With<LowHealthShade>>,
    time: Res<Time>,
) {
    let since_heartbeat = time.elapsed_secs() % HEARTBEAT_SECONDS;
    let on_beat = BEAT_STARTS
        .iter()
        .any(|start| (*start..start + BEAT_SECONDS).contains(&since_heartbeat));
    let low = fraction_of_max(health_bar.current, health_bar.max)
        .is_some_and(|fraction| fraction <= LOW_HEALTH_FRACTION);
    let color = if low && !on_beat {
        LOW_HEALTH_SHADE_COLOR
    } else {
        Color::NONE
    };
    shade.set_if_neq(BackgroundColor(color));
}

/// Size of `ui/experience_frame.png`, a bone with a notch at every tenth, and of its hollow, in
/// art pixels.
const EXPERIENCE_FRAME_PIXELS: Vec2 = Vec2::new(114.0, 11.0);
const EXPERIENCE_HOLLOW_LEFT: f32 = 7.0;
const EXPERIENCE_HOLLOW_TOP: f32 = 4.0;
const EXPERIENCE_HOLLOW_HEIGHT: f32 = 3.0;
const EXPERIENCE_HOLLOW_LENGTH: f32 = 100.0;

fn experience_bar() -> impl Scene {
    bsn! {
        ImageNode { image: "ui/experience_frame.png" }
        Node {
            width: art_px(EXPERIENCE_FRAME_PIXELS.x),
            height: art_px(EXPERIENCE_FRAME_PIXELS.y),
        }
        Children [
            ExperienceBar
            @bar_fill(EXPERIENCE_FILL, EXPERIENCE_HOLLOW_TOP, EXPERIENCE_HOLLOW_HEIGHT)
            Node {
                left: art_px(EXPERIENCE_HOLLOW_LEFT),
                width: px(0),
            }
        ]
    }
}

fn update_experience_bar(
    player: Single<&Player, Changed<Player>>,
    mut experience_bar: Single<&mut Node, With<ExperienceBar>>,
) {
    let length = EXPERIENCE_HOLLOW_LENGTH * player.progress_to_next_level();
    experience_bar.width = art_px(length.round());
}
