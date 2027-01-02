//! Everything drawn from a few loose pixels: sparks, dust, embers, smoke, petals, ash, gusts of
//! wind, light on the water.
//!
//! Effects draw them afresh every frame with [`Specks::draw`], and [`show_specks`] then moves a
//! shared pool of sprites to where they belong. They all show parts of one small picture. Nothing
//! outside the camera's view is drawn, so a map can hold any number of effects and pays for those
//! on screen.

use bevy::prelude::*;

use crate::prelude::*;

/// Most specks shown at once; whatever is drawn after that is left out.
const MOST: usize = 900;
/// How far past the view's edge a speck still counts as seen, in world units.
const MARGIN: f32 = 12.0;

/// The pictures a speck can be. A name's number is its size, 1 for the largest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Dot,
    /// Two by two.
    Clod,
    Chip,
    Blade,
    /// A short streak along the way it flies.
    Streak,
    Glint1,
    Glint2,
    Puff1,
    Puff2,
    Puff3,
    /// A puff coming apart.
    Wisp1,
    Wisp2,
    Flame1,
    Flame2,
    Flame3,
    /// More than a puff: what a hard push throws up.
    Cloud1,
    Cloud2,
    /// A cloud coming apart.
    Cloud3,
}

/// `#` is the speck's color, `+` its shaded side. In the order of [`Shape`]; the streaks for the
/// other three directions come last.
const PICTURES: [&[&str]; 21] = [
    &["#"],
    &["##", "#+"],
    &["##+", ".#+"],
    &["#", "#", "+"],
    &["###"],
    &["..#..", "..#..", "#####", "..#..", "..#.."],
    &[".#.", "###", ".#."],
    &[
        "...##....",
        ".#####.#.",
        "########.",
        "#########",
        "+####+##+",
        ".+++++++.",
    ],
    &["..##..", ".####.", "######", "+###++", ".++++."],
    &[".##.", "####", "+##+", ".++."],
    &[
        "..#.#.#..",
        ".#.#.#.#.",
        "#.#...#.#",
        ".+.#.#.+.",
        "..+.+.+..",
    ],
    &["..#...#..", ".........", "#...#...#", "..+...+.."],
    &[
        "...#..", "..##..", ".###..", ".####.", "#####+", "####++", ".##++.",
    ],
    &["..#.", ".##.", "###.", "###+", ".#+."],
    &[".#", "##", "#+"],
    &[
        "......####......",
        "..##.######.....",
        ".############.#.",
        "################",
        "######+########+",
        "+####+++######++",
        ".+++++.++####++.",
        "..+++....++++...",
    ],
    &[
        "....###....",
        ".#######.#.",
        "##########.",
        "###########",
        "+########++",
        ".+++##+++..",
        "...++......",
    ],
    &[
        "..#...##...",
        ".##..####..",
        "##.....##.#",
        "+.......#++",
        ".++..+...+.",
        "...+..++...",
    ],
    // Streaks: up and down, rising to the right, falling to the right.
    &["#", "#", "#"],
    &["..#", ".#.", "#.."],
    &["#..", ".#.", "..#"],
];
const UPRIGHT_STREAK: usize = 18;
/// How dark the shaded side is, in the picture's own gray.
const SHADED: u8 = 176;

impl Shape {
    /// The picture of a speck flying along `velocity` on screen.
    fn picture(self, velocity: Vec2) -> usize {
        if self != Self::Streak || velocity == Vec2::ZERO {
            return self as usize;
        }
        // Eighths of a turn from flying right.
        match (velocity.to_angle() * 4.0 / std::f32::consts::PI).round() as i32 & 3 {
            0 => self as usize,
            1 => UPRIGHT_STREAK + 1,
            2 => UPRIGHT_STREAK,
            _ => UPRIGHT_STREAK + 2,
        }
    }
}

/// The specks to show this frame.
#[derive(Resource)]
pub struct Specks {
    seen: Rect,
    queue: Vec<Speck>,
    /// The picture that holds every shape.
    sheet: Handle<Image>,
    /// Where each of the [`PICTURES`] lies in it.
    areas: Vec<Rect>,
}

struct Speck {
    middle: Vec3,
    size: Vec2,
    area: Rect,
    color: Color,
}

impl FromWorld for Specks {
    /// Draws the shapes side by side into one picture.
    fn from_world(world: &mut World) -> Self {
        let mut width = 0;
        let areas: Vec<URect> = PICTURES
            .iter()
            .map(|rows| {
                let left = width;
                width += rows[0].len() as u32;
                URect::new(left, 0, width, rows.len() as u32)
            })
            .collect();
        let height = areas.iter().map(|area| area.max.y).max().unwrap_or(1);
        let mut pixels = vec![0; (width * height * 4) as usize];
        for (rows, area) in PICTURES.iter().zip(&areas) {
            for (y, row) in rows.iter().enumerate() {
                for (x, letter) in row.bytes().enumerate() {
                    let gray = match letter {
                        b'#' => 255,
                        b'+' => SHADED,
                        _ => continue,
                    };
                    let pixel = (y * width as usize + area.min.x as usize + x) * 4;
                    pixels[pixel..pixel + 4].copy_from_slice(&[gray, gray, gray, 255]);
                }
            }
        }
        let sheet = pixel_image(UVec2::new(width, height), pixels);
        Self {
            seen: Rect::default(),
            queue: Vec::new(),
            sheet: world.resource_mut::<Assets<Image>>().add(sheet),
            areas: areas.iter().map(URect::as_rect).collect(),
        }
    }
}

impl Specks {
    /// The part of the world the camera shows, with a small margin.
    pub fn seen(&self) -> Rect {
        self.seen
    }

    /// Shows a rectangle of whole pixels this frame, given its lower left corner.
    pub fn draw(&mut self, corner: Vec2, size: Vec2, z: f32, color: Color) {
        self.show(
            self.areas[Shape::Dot as usize],
            corner.floor(),
            size,
            z,
            color,
        );
    }

    /// Shows a shape flying along `velocity`, its edges on the whole pixels nearest to where they
    /// belong around `middle`.
    pub fn draw_shape(&mut self, shape: Shape, velocity: Vec2, middle: Vec2, z: f32, color: Color) {
        let area = self.areas[shape.picture(velocity)];
        let size = area.size();
        self.show(area, (middle - size / 2.0).round(), size, z, color);
    }

    fn show(&mut self, area: Rect, corner: Vec2, size: Vec2, z: f32, color: Color) {
        if self.queue.len() < MOST && self.seen.contains(corner) {
            self.queue.push(Speck {
                middle: (corner + size / 2.0).extend(z),
                size,
                area,
                color,
            });
        }
    }
}

/// One sprite of the pool.
#[derive(Component)]
pub(super) struct SpeckSprite;

pub(super) fn follow_camera(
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

pub(super) fn show_specks(
    mut commands: Commands,
    mut specks: ResMut<Specks>,
    mut pool: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<SpeckSprite>>,
) {
    let sheet = specks.sheet.clone();
    let mut queue = specks.queue.drain(..);
    for (mut sprite, mut transform, mut visibility) in &mut pool {
        let Some(speck) = queue.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.translation = speck.middle;
        sprite.custom_size = Some(speck.size);
        sprite.rect = Some(speck.area);
        sprite.color = speck.color;
    }
    for speck in queue {
        commands.spawn((
            Name::new("Speck"),
            SpeckSprite,
            Sprite {
                image: sheet.clone(),
                rect: Some(speck.area),
                custom_size: Some(speck.size),
                color: speck.color,
                ..default()
            },
            Transform::from_translation(speck.middle),
            DespawnOnExit::<AppState>(AppState::Playing),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_lies_along_its_flight() {
        let level = Shape::Streak as usize;
        let pictures = [
            (Vec2::X, level),
            (Vec2::NEG_X, level),
            (Vec2::ONE, UPRIGHT_STREAK + 1),
            (Vec2::NEG_ONE, UPRIGHT_STREAK + 1),
            (Vec2::Y, UPRIGHT_STREAK),
            (Vec2::new(1.0, -1.0), UPRIGHT_STREAK + 2),
        ];
        for (velocity, picture) in pictures {
            assert_eq!(
                Shape::Streak.picture(velocity),
                picture,
                "flying {velocity}"
            );
        }
        assert_eq!(Shape::Cloud3 as usize + 1, UPRIGHT_STREAK, "shapes match");
        for rows in PICTURES {
            assert!(
                rows.iter().all(|row| row.len() == rows[0].len()),
                "rows of one length"
            );
        }
    }
}
