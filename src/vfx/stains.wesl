// Blood on the ground, all of it in one mesh: every mark is a quad that says when it fell, what it
// is and how large, and this draws it: it spurts, runs out, settles and dries. Everything happens on
// whole pixels of the art, in the colors handed in.
import bevy_sprite_render::{
    mesh2d::vertex_output::VertexOutput,
    mesh2d::view_bindings::globals,
};
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

// For each filling the edge, body, rim and wet glint, as it spurts, once settled and dry; then, for
// each, the meat, light and cloth of the scraps that lie in it.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tones: array<vec4<f32>, 75>;

// What the vertices carry. Kinds: a drop or splash, a pool, a bit of flesh, a bit of cloth, a
// patch of dead ground, a line drawn into it.
struct Mark {
    born: f32,
    seed: f32,
    filling: i32,
    kind: i32,
    // Half its length and width, and which way it lies.
    reach: vec2<f32>,
    turn: f32,
    // How much of it is left, from 1 to 0, once it goes back into a body or down into the ground.
    left: f32,
}

const POOL: i32 = 1;
const PATCH: i32 = 4;
const GROOVE: i32 = 5;
const TAU: f32 = 6.2831853;

fn scatter(at: vec2<f32>, seed: f32) -> f32 {
    let cell = vec2<i32>(floor(at));
    var hash = (bitcast<u32>(cell.x) * 0x9E3779B1u) ^ (bitcast<u32>(cell.y) * 0x85EBCA77u)
        ^ (u32(seed * 65535.0) * 0xD6E8FEB9u);
    hash = (hash ^ (hash >> 15u)) * 0xC2B2AE3Du;
    hash = (hash ^ (hash >> 13u)) * 0x27D4EB2Fu;
    return f32(hash >> 16u) / 65535.0;
}

fn turned(at: vec2<f32>, by: f32) -> vec2<f32> {
    return vec2(at.x * cos(by) + at.y * sin(by), at.y * cos(by) - at.x * sin(by));
}

// How far it has run out, 0 to 1.
fn spread(mark: Mark, age: f32) -> f32 {
    if mark.kind == POOL {
        return (0.26 + 0.74 * (1.0 - exp(-age * 0.85))) * mark.left;
    }
    return min(0.55 + age * 7.0, 1.0) * mark.left;
}

// What is left of one that began to go at `goes_at`, negative for one that goes into the ground.
fn left_of(goes_at: f32, kind: i32) -> f32 {
    if goes_at == 0.0 {
        return 1.0;
    }
    let takes = select(0.8, 2.6, kind == POOL || kind == PATCH) * select(1.0, 1.6, goes_at < 0.0);
    return 1.0 - clamp((globals.time - abs(goes_at)) / takes, 0.0, 1.0);
}

// Where on its way from the middle (0) to the edge (1) this pixel lies; over 1 is dry ground.
fn depth(mark: Mark, pixel: vec2<f32>, run: f32) -> f32 {
    let at = turned(pixel + 0.5, mark.turn) / mark.reach;
    let around = atan2(at.y, at.x);
    let roll = mark.seed * TAU;
    // It runs out farther along a few arms than between them, a big one more unevenly.
    let uneven = clamp(mark.reach.x / 10.0, 0.15, 1.0);
    let arms = sin(around * 2.0 + roll) * 0.06
        + sin(around * (3.0 + floor(mark.seed * 2.99)) + roll * 3.0) * 0.12
        + sin(around * (6.0 + floor(fract(mark.seed * 7.0) * 3.99)) + roll * 5.0) * 0.09;
    let grain = (scatter(pixel, mark.seed) - 0.5) * 0.16;
    let edge = run * (0.9 + arms * uneven * (0.5 + run * 0.5));
    return (length(at) + grain * uneven) / edge;
}

fn is_wet(mark: Mark, pixel: vec2<f32>, run: f32) -> bool {
    if depth(mark, pixel, run) < 1.0 {
        return true;
    }
    // A few drops thrown clear of anything larger than a drop.
    if mark.reach.x < 3.0 || run < 0.6 {
        return false;
    }
    for (var drop = 0; drop < 4; drop++) {
        let roll = vec2(scatter(vec2(f32(drop), 1.0), mark.seed), scatter(vec2(f32(drop), 2.0), mark.seed));
        let far = 1.12 + roll.y * 0.3;
        let place = vec2(cos(roll.x * TAU), sin(roll.x * TAU)) * far * mark.reach;
        let away = pixel - floor(turned(place, -mark.turn));
        let wide = select(0.0, 1.0, roll.y > 0.5);
        if away.y == 0.0 && away.x >= 0.0 && away.x <= wide {
            return true;
        }
    }
    return false;
}

// Grass dies out from the middle, blade by blade, over the time a body lies there.
fn withered(mark: Mark, pixel: vec2<f32>, age: f32) -> vec4<f32> {
    let run = clamp(age / 7.5, 0.0, 1.0) * mark.left;
    let at = pixel / mark.reach;
    let around = atan2(at.y, at.x);
    let uneven = 1.0 + 0.16 * sin(around * 3.0 + mark.seed * TAU) + 0.1 * sin(around * 7.0 + mark.seed * 40.0);
    let depth = length(at) / max(run * uneven, 0.001);
    // Clumps of two by two hang together.
    let clump = scatter(floor(pixel / vec2(4.0, 2.0)), mark.seed);
    let blade = scatter(pixel, mark.seed + 0.7);
    if depth > 1.0 || clump * 0.72 + blade * 0.28 > 1.16 - depth * 0.95 {
        discard;
    }
    // Yellow where it is dying, black where it is dead.
    let is_dead = depth + (clump - 0.5) * 0.5 < 0.52;
    let tone = select(select(2, 3, blade > 0.72), select(0, 1, blade > 0.4), is_dead);
    return tones[(mark.filling * 3) * 4 + tone];
}

// A line cut into the ground: dark, with a lip of thrown up earth on its lower side.
fn grooved(mark: Mark, pixel: vec2<f32>) -> vec4<f32> {
    let at = turned(pixel + 0.5, mark.turn);
    let ragged = scatter(pixel, mark.seed) - 0.5;
    let along = abs(at.x) / mark.reach.x;
    // It thins out toward both ends.
    let wide = mark.reach.y * (1.05 - along * along * 0.8);
    if along > 1.0 || abs(at.y) > wide + 0.9 + ragged * 0.5 {
        discard;
    }
    let is_lip = abs(at.y) > wide;
    if is_lip && (pixel.y > 0.0 || ragged < -0.1) {
        discard;
    }
    return tones[(mark.filling * 3) * 4 + select(0, 2, is_lip)];
}

fn tone_of(mark: Mark, pixel: vec2<f32>, age: f32) -> vec4<f32> {
    if mark.kind == PATCH {
        return withered(mark, pixel, age);
    }
    if mark.kind == GROOVE {
        return grooved(mark, pixel);
    }
    let run = spread(mark, age);
    if run < 0.04 {
        discard;
    }
    if !is_wet(mark, pixel, run) {
        discard;
    }
    let roll = scatter(pixel, mark.seed + 0.37);

    // A scrap lies in the middle of its own small splash.
    if mark.kind > POOL && mark.kind < PATCH {
        let bit = turned(pixel + 0.5, mark.turn + 0.6) / mark.reach;
        if length(bit * vec2(1.5, 1.9)) < 0.9 + roll * 0.15 {
            let is_lit = pixel.y > 0.0 && pixel.x < 1.0;
            let part = select(select(0, 1, is_lit), 2, mark.kind == 3);
            return tones[60 + mark.filling * 3 + part];
        }
    }

    // Light from the upper left: a dark edge below and to the right, a rim within the other two.
    var tone = 1;
    let up = is_wet(mark, pixel + vec2(0.0, 1.0), run);
    let left = is_wet(mark, pixel + vec2(-1.0, 0.0), run);
    let down = is_wet(mark, pixel + vec2(0.0, -1.0), run);
    let right = is_wet(mark, pixel + vec2(1.0, 0.0), run);
    if !down || !right {
        tone = 0;
    } else if up && left && roll < 0.6 {
        let is_rim = !is_wet(mark, pixel + vec2(0.0, 2.0), run)
            || !is_wet(mark, pixel + vec2(-2.0, 0.0), run);
        if is_rim {
            tone = 2;
            // The wet surface catches the light here and there, never for long.
            let shines = sin(globals.time * 1.7 + roll * 60.0) > 0.8;
            tone = select(2, 3, shines && mark.reach.x > 5.0);
        }
    }

    // It settles and dries from the edge in.
    let middle = clamp(1.0 - depth(mark, pixel, run), 0.0, 1.0);
    let slow = select(1.0, 1.7, mark.kind == POOL);
    var state = 0;
    if age > (1.0 + mark.seed + middle * 2.4 + roll * 0.5) * slow {
        state = 1;
    }
    if age > (8.0 + mark.seed * 7.0 + middle * 9.0 + roll * 3.0) * slow {
        state = 2;
        tone = min(tone, 2);
    }
    return tones[(mark.filling * 3 + state) * 4 + tone];
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Every corner of a quad carries the same numbers, so what arrives here is one of them again.
    let mark = Mark(
        in.color.x,
        in.color.y,
        i32(round(in.color.z)),
        i32(round(in.color.w)),
        in.world_tangent.xy,
        in.world_tangent.z,
        left_of(in.world_tangent.w, i32(round(in.color.w))),
    );
    let color = tone_of(mark, floor(in.uv), max(globals.time - mark.born, 0.0));
@if(SRGB_OUTPUT)
    return vec4(linear_to_srgb(color.rgb), 1.0);
@else
    return vec4(color.rgb, 1.0);
}
