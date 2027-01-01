// A fighter's sprite, bent by the blow it just took and with the blood of its wounds on it, and what
// happens to the dead: something pulls at their head and chest, and what they lost soaks back into them.
// All of it happens on whole pixels of the picture.
import bevy_sprite_render::{
    mesh2d::vertex_output::VertexOutput,
    mesh2d::view_bindings::globals,
    sprite_mesh::bindings::material as sprite,
    sprite_mesh::functions::{get_final_color, sample_sprite_texture},
};

struct Flesh {
    // Lean of the head in pixels, how many the body is pressed down, and its shudder.
    bend: vec4<f32>,
    // How bad the wounds are from 0 to 1, the number their places are drawn from, and where the
    // trunk of a body on the ground lies in the picture; zero for one on its feet.
    wounds: vec4<f32>,
    dark: vec4<f32>,
    middle: vec4<f32>,
    light: vec4<f32>,
    // Each cut's place in the picture, and how far blood runs down from it before the body ends; all
    // zero for a sheet nobody has marked.
    cuts: array<vec4<f32>, 7>,
    // How far the head is pulled from its place, and the chest, in pixels.
    pull: vec4<f32>,
    // How high something has soaked into it, in pixels; whether that runs up it rather than down; a number
    // that sets one body apart from the next; and seconds.
    soak: vec4<f32>,
    // The tones of what has: dark, middle, light and its glint.
    soak_tones: array<vec4<f32>, 4>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(20) var<uniform> flesh: Flesh;

const GASHES: i32 = 7;
// Darker than this is outline, which stays.
const OUTLINE: f32 = 0.013;

fn scatter(seed: vec2<f32>) -> vec3<f32> {
    let spread = fract(vec3(seed.xyx) * vec3(0.1031, 0.1030, 0.0973));
    let mixed = spread + dot(spread, spread.yxz + 33.33);
    return fract((mixed.xxy + mixed.yzz) * mixed.zyx);
}

// How bright the blood on this pixel is: 0 for none, 1 to 3.
fn blood_at(pixel: vec2<f32>, cell: f32) -> i32 {
    // The trunk of a standing body: 96 pixel sheets, the older 64 pixel ones, a bat.
    var trunk = vec4(50.0, 51.0, 7.0, 9.0);
    if cell > 150.0 {
        trunk = vec4(80.0, 79.0, 16.0, 7.0);
    }
    if cell < 90.0 {
        trunk = vec4(32.0, 40.0, 9.0, 9.0);
    }
    if cell < 60.0 {
        trunk = vec4(16.0, 18.0, 6.0, 4.0);
    }
    let is_lying = flesh.wounds.z > 0.0;
    if is_lying {
        trunk = vec4(flesh.wounds.zw, trunk.z + 3.0, trunk.w * 0.6);
    }
    var tone = 0;
    for (var index = 0; index < GASHES; index++) {
        let place = scatter(vec2(f32(index) * 7.0 + 1.0, flesh.wounds.y));
        let opens_at = f32(index) / f32(GASHES) * 0.8;
        let open = clamp((flesh.wounds.x - opens_at) / 0.35, 0.0, 1.0);
        if open <= 0.0 {
            continue;
        }
        let cut = flesh.cuts[index];
        let is_marked = cut.x > 0.0;
        let gash = select(floor(trunk.xy + (place.xy * 2.0 - 1.0) * trunk.zw), cut.xy, is_marked);
        let most = select(19.0, cut.z, is_marked);
        let away = pixel - gash;
        let ragged = scatter(pixel + flesh.wounds.y).x;
        // A cut, longer than wide, leaning one way or the other.
        let lean = (place.z - 0.5) * 2.4;
        let along = away.x * cos(lean) + away.y * sin(lean);
        let across = away.y * cos(lean) - away.x * sin(lean);
        if length(vec2(along / (1.0 + 2.1 * open), across / (0.6 + 0.6 * open))) < 0.8 + ragged * 0.4 {
            tone = max(tone, 2);
        }
        // On its feet it bleeds down: one long run, and a short one once wide open.
        if is_lying {
            continue;
        }
        let long = min(floor(open * (6.0 + 13.0 * place.z)), most);
        let short = min(floor(max(open - 0.5, 0.0) * 14.0 * place.x), most - 2.0);
        let side = select(-1.0, 1.0, place.y > 0.5);
        let on_long = away.x == 0.0 && away.y >= 0.0 && away.y <= long;
        let on_short = away.x == side * 2.0 && away.y >= 0.0 && away.y <= short;
        if on_long || on_short {
            // Drops follow each other down it.
            let drop = floor(fract(globals.time * 0.45 + place.z) * (long + 4.0));
            tone = max(tone, select(2, 3, away.y == drop || away.y == long));
        }
    }
    return tone;
}

// The pixel of the picture, clear outside of it. It samples, so never call it inside a branch or
// after && and ||: browsers refuse that.
fn picture(pixel: vec2<f32>, cell: vec2<f32>, instance: u32) -> vec4<f32> {
    let color = sample_sprite_texture((pixel + 0.5) / cell, instance);
    let is_outside = any(pixel < vec2(0.0)) || any(pixel >= cell);
    return select(color, vec4(0.0), is_outside);
}

// Row of the soles on a sheet of 96 pixel cells, the neck and the waist, as shares of the cell.
const SOLES: f32 = 0.823;
const NECK: f32 = 0.42;
const WAIST: f32 = 0.6;

// Rows from the trunk of a body on the ground to the sword that lies before it. It stays straight and where
// it is, whatever the body does.
const SWORD: f32 = 9.0;

// How far off a pixel is read: head and chest jerk as one piece each, and one on the ground arches
// its back.
fn pulled(shown: vec2<f32>, cell: vec2<f32>) -> vec2<f32> {
    if flesh.wounds.z > 0.0 {
        let along = (shown.x - flesh.wounds.z) / 15.0;
        let bow = max(1.0 - along * along, 0.0);
        let head = select(vec2(0.0), flesh.pull.xy, shown.x < flesh.wounds.z - 13.0);
        return round(vec2(flesh.pull.z * bow, -flesh.pull.w * bow)) + head;
    }
    if shown.y < NECK * cell.y {
        return flesh.pull.xy + flesh.pull.zw;
    }
    return select(vec2(0.0), flesh.pull.zw, shown.y < WAIST * cell.y);
}

// What has soaked into a body, from below up to `soak.x` pixels. 0 is nothing, 1 to 4 its tones from dark
// to the glint on it.
fn soaked(pixel: vec2<f32>, cell: vec2<f32>, brightness: f32) -> i32 {
    let level = flesh.soak.x;
    let is_lying = flesh.wounds.z > 0.0;
    let ground = select(SOLES * cell.y, flesh.wounds.w + 9.0, is_lying);
    let height = ground - pixel.y;
    let grain = scatter(vec2(floor(pixel.x * 0.5), 3.0 + flesh.soak.z));
    let edge = level * (0.72 + 0.5 * grain.x);
    var tone = 0;
    if height < edge {
        tone = 1 + i32(brightness > 0.025);
        if edge - height < 1.0 {
            tone = 3;
        }
    }
    // Every few columns one of it runs on ahead, up or down.
    let run = scatter(vec2(pixel.x, 11.0 + flesh.soak.z));
    let reach = edge + 4.0 + 13.0 * run.y;
    if run.x < 0.2 && height < reach && level > 2.0 {
        let share = fract(flesh.soak.w * (0.35 + 0.3 * run.z) + run.y);
        let up = select(1.0 - share, share, flesh.soak.y > 0.0);
        let drop = floor(up * (reach + 3.0));
        if height >= edge {
            tone = max(tone, 1);
        }
        if abs(height - drop) < 1.0 {
            tone = 4;
        }
    }
    return tone;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let cell = sprite.vertex_scale;
    // A fighter stands on half pixels at times. Where the screen has one pixel for each of his, every one of it
    // then falls on the line between two of them, and which it takes is chance: a blade lost a column here and
    // got one there. A hair to one side they all take the same.
    let shown = floor(mesh.uv * cell + 0.02);

    // Which pixel of the picture is seen here. The feet stand still.
    let height = clamp((0.79 * cell.y - shown.y) / (0.42 * cell.y), 0.0, 1.0);
    var pixel = shown - flesh.bend.zw;
    pixel.x -= round(flesh.bend.x * height);
    if shown.y < 0.62 * cell.y {
        pixel.y -= flesh.bend.y;
    }
    let sword = select(cell.y, flesh.wounds.w + SWORD, flesh.wounds.z > 0.0 && cell.x < 100.0);
    if shown.y < sword {
        pixel -= pulled(shown, cell);
        // Nor does the body show any of it.
        if pixel.y >= sword {
            pixel = vec2(-1.0);
        }
    }
    var color = picture(pixel, cell, mesh.instance_index);

    let brightness = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    if flesh.wounds.x > 0.0 && color.a > 0.5 && brightness > OUTLINE {
        var tone = blood_at(pixel, cell.x);
        if tone > 0 {
            // It takes the shading of what it runs over.
            if brightness < 0.045 {
                tone -= 1;
            }
            let wet = select(flesh.light.rgb, flesh.middle.rgb, tone < 3);
            color = vec4(select(wet, flesh.dark.rgb, tone < 2), color.a);
        }
    }
    // The brightest parts, linen and both sides of his blade, keep their own color, or he can't be read against
    // the ground.
    if flesh.soak.x > 0.0 && color.a > 0.5 && brightness > OUTLINE && brightness < 0.23 {
        let tone = soaked(pixel, cell, brightness);
        if tone > 0 {
            color = vec4(flesh.soak_tones[tone - 1].rgb, color.a);
        }
    }
    // The flash of a hit lies over all of it. Multiplied, it would leave blood red or purple, which
    // has no green in it to turn white.
    let flash = get_final_color(vec4(1.0), mesh.instance_index);
    let shown_color = get_final_color(color, mesh.instance_index);
    return select(shown_color, vec4(0.737, 0.784, 0.831, color.a), flash.r > 100.0 && color.a > 0.5);
}
