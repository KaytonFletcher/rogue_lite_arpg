//! Blood on the ground: drops, splashes, smears, scraps, and the pools under the dead.
//!
//! No pictures are involved. A mark is a quad of one mesh and says when it fell, what it is, how
//! large, and a seed; `stains.wesl` draws it from that, spreads it, and lets it settle and dry. So
//! no two look alike, and all of them together are a single draw that costs nothing while nothing
//! new falls.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use rand::{Rng, RngExt};

use super::blood::{Filling, Mark};
use super::particles::{Landed, Particles};
use crate::prelude::*;
use crate::tuning::{MOST_POOLS, MOST_STAINS};

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "stains.wesl");
    app.add_plugins(Material2dPlugin::<Tones>::default())
        .init_resource::<Stains>()
        .add_systems(OnEnter(AppState::Playing), forget_stains);
}

/// Over everything flat on the ground, under every shadow.
const STAIN_Z: f32 = 2.2;
/// A drop landing faster than this smears.
const SMEAR_SPEED: f32 = 80.0;
/// Half the size of a pool.
const POOL_REACH: Vec2 = Vec2::new(28.0, 13.5);
/// A bat, or a body with water or a wall close by, leaves only this much of one.
const SMALL_POOL: f32 = 0.4;
/// It runs out to one side, where it shows.
const POOL_ASIDE: Vec2 = Vec2::new(9.0, -5.0);

/// What the shader calls each kind of mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Splash,
    Pool,
    Flesh,
    Cloth,
}

#[derive(Clone, Copy, Debug)]
struct Stain {
    place: Vec2,
    born: f32,
    seed: f32,
    filling: Filling,
    kind: Kind,
    /// Half its length and width.
    reach: Vec2,
    turn: f32,
    /// When it began to go back where it came from, never if that is zero. Negative if it goes
    /// into the ground, which takes longer.
    goes_at: f32,
}

/// Every mark on this map, in two rings in which the oldest make room.
#[derive(Resource, Default)]
pub(super) struct Stains {
    drops: Vec<Stain>,
    next_drop: usize,
    pools: Vec<Stain>,
    next_pool: usize,
    has_changed: bool,
}

fn lay(ring: &mut Vec<Stain>, next: &mut usize, most: usize, stain: Stain) {
    if ring.len() < most {
        ring.push(stain);
    } else {
        ring[*next] = stain;
    }
    *next = (*next + 1) % most;
}

/// The mark `landed` leaves at `now`.
fn stain_of(landed: &Landed, now: f32, rng: &mut impl Rng) -> Stain {
    let speed = landed.drift.length();
    let (kind, reach, turn) = match landed.mark {
        Mark::Drop if speed > SMEAR_SPEED => {
            let long = 3.5 + (speed / 40.0).min(4.5) * rng.random_range(0.6..1.0);
            let wide = rng.random_range(1.2..1.9);
            let turn = landed.drift.to_angle();
            (Kind::Splash, Vec2::new(long, wide), turn)
        }
        Mark::Drop => {
            let size = rng.random_range(1.1..2.3);
            (Kind::Splash, Vec2::new(size, size * 0.8), 0.0)
        }
        Mark::Splat => {
            let size = rng.random_range(3.2..5.6);
            let turn = rng.random_range(-0.3..0.3);
            (Kind::Splash, Vec2::new(size, size * 0.6), turn)
        }
        Mark::Flesh | Mark::Cloth => {
            let kind = if landed.mark == Mark::Flesh {
                Kind::Flesh
            } else {
                Kind::Cloth
            };
            let turn = rng.random_range(-1.5..1.5);
            (kind, Vec2::new(3.6, 2.5), turn)
        }
    };
    Stain {
        place: landed.place.round(),
        born: now,
        seed: rng.random(),
        filling: landed.filling,
        kind,
        reach,
        turn,
        goes_at: 0.0,
    }
}

impl Stains {
    /// Lets a pool run out from under a body whose trunk lies at `trunk`.
    pub fn run_out(&mut self, filling: Filling, trunk: Vec2, ground: &Ground, now: f32) {
        let mut rng = rand::rng();
        let has_room = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .into_iter()
            .all(|side| ground.takes_stains(trunk + side * (POOL_REACH + 6.0)));
        let share = if has_room && filling != Filling::Bat {
            rng.random_range(0.85..1.1)
        } else {
            SMALL_POOL
        };
        let side = if rng.random() { 1.0 } else { -1.0 };
        let pool = Stain {
            place: (trunk + POOL_ASIDE * share * Vec2::new(side, 1.0)).round(),
            born: now,
            seed: rng.random(),
            filling,
            kind: Kind::Pool,
            reach: POOL_REACH * share,
            turn: 0.0,
            goes_at: 0.0,
        };
        lay(&mut self.pools, &mut self.next_pool, MOST_POOLS, pool);
        self.has_changed = true;
    }
}

/// Where blood goes that doesn't stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goes {
    Back,
    IntoTheGround,
}

impl Stains {
    /// Has every mark of blood within `reach` of `trunk` go, and calls `each` with the places of
    /// those that start to. The ground is seen at a slant, and so is that reach.
    pub fn let_go(
        &mut self,
        trunk: Vec2,
        reach: f32,
        goes: Goes,
        now: f32,
        mut each: impl FnMut(Vec2),
    ) {
        for stain in self.drops.iter_mut().chain(&mut self.pools) {
            let away = (stain.place - trunk) * Vec2::new(1.0, 1.6);
            let stays = stain.filling != Filling::Blood || stain.goes_at != 0.0;
            if stays || away.length() > reach || now - stain.born < 0.5 {
                continue;
            }
            stain.goes_at = match goes {
                Goes::Back => now,
                Goes::IntoTheGround => -now,
            };
            self.has_changed = true;
            each(stain.place);
        }
    }
}

/// The mesh of all marks: drops first, so that pools run over them.
fn mesh_of(stains: &Stains) -> Mesh {
    let count = (stains.drops.len() + stains.pools.len()) * 6;
    let mut places: Vec<[f32; 3]> = Vec::with_capacity(count);
    let mut pixels: Vec<[f32; 2]> = Vec::with_capacity(count);
    let mut lives: Vec<[f32; 4]> = Vec::with_capacity(count);
    let mut shapes: Vec<[f32; 4]> = Vec::with_capacity(count);
    for stain in stains.drops.iter().chain(&stains.pools) {
        // Room for its arms and for the drops thrown clear of it, whichever way it lies.
        let room = if stain.kind == Kind::Pool {
            stain.reach
        } else {
            Vec2::splat(stain.reach.max_element())
        };
        let room = (room * 1.5 + 3.0).ceil();
        let corners = [
            Vec2::new(-room.x, -room.y),
            Vec2::new(room.x, -room.y),
            Vec2::new(room.x, room.y),
            Vec2::new(-room.x, room.y),
        ];
        for corner in [0, 1, 2, 0, 2, 3].map(|index| corners[index]) {
            places.push((stain.place + corner).extend(0.0).to_array());
            pixels.push(corner.to_array());
            let (filling, kind) = (stain.filling as u8, stain.kind as u8);
            lives.push([stain.born, stain.seed, filling.into(), kind.into()]);
            shapes.push([stain.reach.x, stain.reach.y, stain.turn, stain.goes_at]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pixels)
    // The stock vertex shader hands these two on as they are, whatever they mean.
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, lives)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, shapes)
}

/// The colors of each [`Filling`]: edge, body, rim and glint as it spurts, settled and dry, and
/// then the meat, light and cloth of scraps. From `tools/art/palette.py`.
const TONES: [u32; 45] = [
    0x32_0006, 0x6C_000D, 0xA6_0011, 0xD6_1E22, // blood
    0x27_0D0A, 0x32_0006, 0x6C_000D, 0xA6_0011, //
    0x16_0A05, 0x27_0D0A, 0x34_160C, 0x4E_2218, //
    0x0C_0A0E, 0x20_1A21, 0x57_4B4E, 0x8F_857D, // ichor
    0x0C_0A0E, 0x20_1A21, 0x3B_3237, 0x72_6862, //
    0x20_1A21, 0x20_1A21, 0x3B_3237, 0x3B_3237, //
    0x13_0B1C, 0x33_223E, 0x57_3D5D, 0x79_5E7F, // bat
    0x13_0B1C, 0x33_223E, 0x33_223E, 0x57_3D5D, //
    0x13_0B1C, 0x13_0B1C, 0x33_223E, 0x33_223E, //
    0x6C_000D, 0x8F_7367, 0x38_3F67, // scraps of each
    0x8F_857D, 0xAE_A39A, 0x1F_2646, //
    0x57_3D5D, 0x79_5E7F, 0x33_223E, //
];

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(super) struct Tones {
    #[uniform(0)]
    tones: [Vec4; TONES.len()],
}

impl Default for Tones {
    fn default() -> Self {
        Self {
            tones: TONES.map(|color| Color::srgb_u32(color).to_linear().to_vec4()),
        }
    }
}

impl Material2d for Tones {
    fn fragment_shader() -> ShaderRef {
        "embedded://baba_yaga/vfx/stains.wesl".into()
    }

    /// Sorted by depth with the sprites around it; the shader leaves out what isn't blood.
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The one mesh all marks are in, from the first drop on.
#[derive(Component)]
pub(super) struct StainedGround;

/// The last map's marks went with it.
fn forget_stains(mut stains: ResMut<Stains>) {
    *stains = Stains::default();
}

/// Marks where drops and scraps came to rest this frame, and shows them.
pub(super) fn leave_stains(
    time: Res<Time>,
    mut commands: Commands,
    mut particles: ResMut<Particles>,
    mut stains: ResMut<Stains>,
    ground: Ground,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Tones>>,
    stained_ground: Option<Single<&Mesh2d, With<StainedGround>>>,
) {
    let mut rng = rand::rng();
    let now = time.elapsed_secs_wrapped();
    let stains = &mut *stains;
    for landed in particles.landed.drain(..) {
        if ground.takes_stains(landed.place) {
            let stain = stain_of(&landed, now, &mut rng);
            lay(&mut stains.drops, &mut stains.next_drop, MOST_STAINS, stain);
            stains.has_changed = true;
        }
    }
    if !std::mem::take(&mut stains.has_changed) {
        return;
    }
    if let Some(stained_ground) = stained_ground {
        if let Some(mut mesh) = meshes.get_mut(&stained_ground.0) {
            *mesh = mesh_of(stains);
        }
    } else {
        commands.spawn((
            Name::new("Stained ground"),
            StainedGround,
            Mesh2d(meshes.add(mesh_of(stains))),
            MeshMaterial2d(materials.add(Tones::default())),
            Transform::from_xyz(0.0, 0.0, STAIN_Z),
            // Its bounds change with every drop, and it is drawn in one go anyway.
            NoFrustumCulling,
            DespawnOnExit(AppState::Playing),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn landed(mark: Mark, drift: Vec2) -> Landed {
        Landed {
            place: Vec2::new(3.4, -7.6),
            drift,
            mark,
            filling: Filling::Blood,
        }
    }

    #[test]
    fn a_fast_drop_smears_along_its_flight_and_a_slow_one_just_drops() {
        let mut rng = rand::rng();
        let fast = stain_of(&landed(Mark::Drop, Vec2::new(-90.0, 90.0)), 0.0, &mut rng);
        assert!(fast.reach.x > fast.reach.y * 1.8, "longer than wide");
        assert!(
            (fast.turn - 135.0_f32.to_radians()).abs() < 0.01,
            "along its way"
        );
        let slow = stain_of(&landed(Mark::Drop, Vec2::X * 20.0), 0.0, &mut rng);
        assert!(slow.reach.x < 3.0, "small and round");
        assert_eq!(slow.place, Vec2::new(3.0, -8.0), "on whole pixels");
    }

    #[test]
    fn blood_near_goes_once_and_the_rest_stays() {
        let mut stains = Stains::default();
        let mut rng = rand::rng();
        for x in [5.0, 30.0, 90.0] {
            let mut near = landed(Mark::Splat, Vec2::ZERO);
            near.place = Vec2::new(x, 0.0);
            stains.drops.push(stain_of(&near, 0.0, &mut rng));
        }
        let mut gone = Vec::new();
        for _ in 0..2 {
            stains.let_go(Vec2::ZERO, 40.0, Goes::Back, 3.0, |place| {
                let x = place.x;
                gone.push(x);
            });
        }
        assert_eq!(gone, [5.0, 30.0]);
    }

    #[test]
    fn the_oldest_marks_make_room() {
        let mut stains = Stains::default();
        let mut rng = rand::rng();
        for born in 0..MOST_STAINS + 10 {
            let stain = stain_of(&landed(Mark::Splat, Vec2::ZERO), born as f32, &mut rng);
            lay(&mut stains.drops, &mut stains.next_drop, MOST_STAINS, stain);
        }
        assert_eq!(stains.drops.len(), MOST_STAINS, "no more than that");
        assert!(
            stains.drops.iter().all(|stain| stain.born > 9.0),
            "the first ten are gone"
        );
        assert_eq!(
            mesh_of(&stains).count_vertices(),
            MOST_STAINS * 6,
            "a quad for each"
        );
    }
}
