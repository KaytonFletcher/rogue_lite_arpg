//! Loose pixels: embers, smoke, falling leaves, ash, light on the water.
//!
//! Effects draw them afresh every frame with [`Specks::draw`] during [`VfxSystems::Animate`],
//! and one system then moves a shared pool of sprites to where they belong. Nothing outside the
//! camera's view is drawn, so a map can hold any number of effects and pays for those on screen.

use bevy::prelude::*;

use crate::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Specks>();
    app.add_systems(
        Update,
        (
            follow_camera.in_set(VfxSystems::Select),
            show_specks.in_set(VfxSystems::Tint),
        ),
    );
}

/// How far past the view's edge a speck still counts as seen, in world units.
const MARGIN: f32 = 12.0;

/// The specks to show this frame.
#[derive(Resource, Default)]
pub struct Specks {
    seen: Rect,
    queue: Vec<Speck>,
}

struct Speck {
    middle: Vec3,
    size: Vec2,
    color: Color,
}

impl Specks {
    /// The part of the world the camera shows, with a small margin.
    pub fn seen(&self) -> Rect {
        self.seen
    }

    /// Shows a rectangle of whole pixels this frame, given its lower left corner.
    pub fn draw(&mut self, corner: Vec2, size: Vec2, z: f32, color: Color) {
        if self.seen.contains(corner) {
            self.queue.push(Speck {
                middle: (corner.floor() + size / 2.0).extend(z),
                size,
                color,
            });
        }
    }
}

/// One sprite of the pool.
#[derive(Component)]
struct SpeckSprite;

fn follow_camera(
    camera: Single<(&GlobalTransform, &Projection), With<Camera2d>>,
    mut specks: ResMut<Specks>,
) {
    let (transform, projection) = *camera;
    if let Projection::Orthographic(projection) = projection {
        let middle = transform.translation().truncate();
        specks.seen = Rect::from_corners(
            middle + projection.area.min - MARGIN,
            middle + projection.area.max + MARGIN,
        );
    }
}

fn show_specks(
    mut commands: Commands,
    mut specks: ResMut<Specks>,
    mut pool: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<SpeckSprite>>,
) {
    let mut queue = specks.queue.drain(..);
    for (mut sprite, mut transform, mut visibility) in &mut pool {
        let Some(speck) = queue.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.translation = speck.middle;
        sprite.custom_size = Some(speck.size);
        sprite.color = speck.color;
    }
    for speck in queue {
        commands.spawn((
            SpeckSprite,
            Sprite::from_color(speck.color, speck.size),
            Transform::from_translation(speck.middle),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }
}
