use bevy::prelude::*;

use super::action_bar::{self, action_bar};
use super::hud_fade::FadesOverPlayer;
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

/// The two strips in an [`AttributeBar`].
#[derive(Component, Default, Clone, Copy, PartialEq, Eq)]
enum BarStrip {
    /// What is left of the attribute.
    #[default]
    Fill,
    /// The amount just lost, behind the fill.
    Tail,
}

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

// Sizes in `assets/ui/`, in art pixels, from `tools/ui/build_ui.py`.
/// What an attribute bar's frame takes up left and right of the hollow.
const FRAME_LEFT_PIXELS: f32 = 18.0;
const FRAME_RIGHT_PIXELS: f32 = 8.0;
/// How far below a frame's upper edge its hollow starts, in every frame.
const HOLLOW_TOP_PIXELS: f32 = 4.0;
const HEALTH_HOLLOW_HEIGHT: f32 = 6.0;
const MANA_HOLLOW_HEIGHT: f32 = 4.0;
const EXPERIENCE_HOLLOW: Vec2 = Vec2::new(100.0, 3.0);

/// The pairs of columns in `ui/fills.png`: a strip's body, and the lit column that ends it.
#[derive(Clone, Copy)]
enum StripArt {
    Health,
    Mana,
    LostHealth,
    LostMana,
    Experience,
}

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
            FadesOverPlayer
            Node {
                align_self: AlignSelf::FlexStart,
                flex_direction: FlexDirection::Column,
                row_gap: art_px(2.0),
            }
            Children [
                HealthBar
                @attribute_bar(
                    "ui/health_frame.png",
                    StripArt::Health,
                    StripArt::LostHealth,
                    HEALTH_HOLLOW_HEIGHT,
                )
                Node { height: art_px(14.0) }
                Children [
                    LowHealthShade
                    Node {
                        position_type: PositionType::Absolute,
                        left: art_px(FRAME_LEFT_PIXELS),
                        right: art_px(FRAME_RIGHT_PIXELS),
                        top: art_px(HOLLOW_TOP_PIXELS),
                        height: art_px(HEALTH_HOLLOW_HEIGHT),
                    }
                    BackgroundColor(Color::NONE)
                ]
                --
                ManaBar
                @attribute_bar(
                    "ui/breath_frame.png",
                    StripArt::Mana,
                    StripArt::LostMana,
                    MANA_HOLLOW_HEIGHT,
                )
                Node { height: art_px(12.0) }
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

/// A bar showing an attribute, with a pale tail for the amount just lost.
fn attribute_bar(
    frame: &'static str,
    fill: StripArt,
    tail: StripArt,
    hollow_height: f32,
) -> impl Scene {
    let ends = BorderRect {
        min_inset: Vec2::new(FRAME_LEFT_PIXELS, 0.0),
        max_inset: Vec2::new(FRAME_RIGHT_PIXELS, 0.0),
    };
    bsn! {
        AttributeBar
        @sliced_art(frame, ends)
        Children [
            ~BarStrip::Fill
            @strip(fill, FRAME_LEFT_PIXELS, hollow_height)
            --
            ~BarStrip::Tail
            @strip(tail, FRAME_LEFT_PIXELS, hollow_height)
        ]
    }
}

/// A strip of `ui/fills.png` in a bar's hollow, closed by a lit column at its right end.
fn strip(art: StripArt, left: f32, height: f32) -> impl Scene {
    let column = |index: u8| {
        Rect::from_corners(
            Vec2::new(f32::from(index), 0.0),
            Vec2::new(f32::from(index) + 1.0, height),
        )
    };
    let body = column(art as u8 * 2);
    let end = column(art as u8 * 2 + 1);
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: art_px(left),
            top: art_px(HOLLOW_TOP_PIXELS),
            width: px(0),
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
        (Changed<AttributeBar>, Without<BarStrip>),
    >,
    mut strips: Query<(&BarStrip, &mut Node)>,
) {
    for (bar, mut frame, children) in &mut bars {
        frame.width = art_px(FRAME_LEFT_PIXELS + bar.hollow_length() + FRAME_RIGHT_PIXELS);
        let (fill_length, tail_length) = bar.fill_and_tail_lengths();
        for &child in children {
            let Ok((strip, mut node)) = strips.get_mut(child) else {
                continue;
            };
            match strip {
                BarStrip::Fill => node.width = art_px(fill_length),
                BarStrip::Tail => {
                    node.left = art_px(FRAME_LEFT_PIXELS + fill_length);
                    node.width = art_px(tail_length);
                }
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

/// A bone with a notch at every tenth, filling as the player nears the next level.
fn experience_bar() -> impl Scene {
    bsn! {
        FadesOverPlayer
        ImageNode { image: "ui/experience_frame.png" }
        Node {
            width: art_px(114.0),
            height: art_px(11.0),
        }
        Children [
            ExperienceBar
            @strip(StripArt::Experience, 7.0, {EXPERIENCE_HOLLOW.y})
        ]
    }
}

fn update_experience_bar(
    player: Single<&Player, Changed<Player>>,
    mut experience_bar: Single<&mut Node, With<ExperienceBar>>,
) {
    let length = EXPERIENCE_HOLLOW.x * player.progress_to_next_level();
    experience_bar.width = art_px(length.round());
}
