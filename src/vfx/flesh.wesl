// A fighter's sprite, bent by the blow it just took and with the blood of its wounds on it, and what
// the infection does to the dead: they writhe, rows of the picture slip out of place, and specks of its
// colors flicker on it. All of it happens on whole pixels of the picture.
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
    // How broken the picture is, from 0 to 1; how many pixels the body writhes; a number that sets one
    // body apart from the next; and seconds.
    glitch: vec4<f32>,
    // How far the infection has spread, from 0 to 1.
    infection: vec4<f32>,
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

// The infection's own colors, which nothing else in the world has. Only ever single specks.
const PURPLE: vec3<f32> = vec3(0.468, 0.018, 1.0);
const GREEN: vec3<f32> = vec3(0.045, 1.0, 0.107);
// How often a second the picture breaks anew.
const BREAKS: f32 = 20.0;

// The pixel of the picture, clear outside of it. It samples, so never call it inside a branch or
// after && and ||: browsers refuse that.
fn picture(pixel: vec2<f32>, cell: vec2<f32>, instance: u32) -> vec4<f32> {
    let color = sample_sprite_texture((pixel + 0.5) / cell, instance);
    let is_outside = any(pixel < vec2(0.0)) || any(pixel >= cell);
    return select(color, vec4(0.0), is_outside);
}

// How far off a pixel is read: the body winds like a snake, and rows of the picture slip sideways, other
// ones every time.
fn slip(shown: vec2<f32>, cell: vec2<f32>) -> vec2<f32> {
    let seed = flesh.glitch.z;
    let clock = flesh.glitch.w;
    // The feet wind least.
    let free = clamp((0.83 * cell.y - shown.y) / (0.3 * cell.y), 0.0, 1.0);
    let wave = sin(shown.y * 0.21 - clock * 11.0 + seed) + 0.6 * sin(shown.y * 0.09 + clock * 6.3);
    var off = vec2(round(flesh.glitch.y * free * wave * 0.65), 0.0);

    let broken = flesh.glitch.x;
    let tick = floor(clock * BREAKS) + seed;
    let now = scatter(vec2(tick, 3.0));
    // Rows hang together in twos to fives, and which do changes too.
    let strip = floor((shown.y + floor(now.z * 7.0)) / (2.0 + floor(now.y * 4.0)));
    let roll = scatter(vec2(strip, tick));
    if roll.x < broken * 0.55 {
        let far = select(1.0, 2.2, roll.z < 0.14);
        off.x += round((roll.y * 2.0 - 1.0) * (1.5 + 7.0 * broken) * far);
    }
    // One on the ground has few rows, so it also tears from head to foot.
    if flesh.wounds.z > 0.0 {
        let slice = scatter(vec2(floor((shown.x + floor(now.x * 9.0)) / (3.0 + floor(now.z * 5.0))), tick + 9.0));
        if slice.x < (broken - 0.25) * 0.6 {
            off.y += round((slice.y * 2.0 - 1.0) * 6.0 * broken);
        }
    }
    return off;
}

// Specks on a pixel in this moment: 0 for none, 1 purple, 2 green. They come in a few loose clusters that
// are somewhere else the next.
fn speck(shown: vec2<f32>) -> i32 {
    let tick = floor(flesh.glitch.w * BREAKS) + flesh.glitch.z;
    let cluster = scatter(floor((shown + floor(scatter(vec2(tick, 5.0)).xy * 9.0)) / 9.0) + tick * 0.37);
    if cluster.x > 0.3 {
        return 0;
    }
    let roll = scatter(shown * vec2(1.3, 1.7) + tick * 0.61);
    if roll.x > 0.05 * flesh.infection.x + 0.09 * flesh.glitch.x {
        return 0;
    }
    return select(2, 1, roll.y < 0.6);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let cell = sprite.vertex_scale;
    let shown = floor(mesh.uv * cell);

    // Which pixel of the picture is seen here. The feet stand still.
    let height = clamp((0.79 * cell.y - shown.y) / (0.42 * cell.y), 0.0, 1.0);
    var pixel = shown - flesh.bend.zw;
    pixel.x -= round(flesh.bend.x * height);
    if shown.y < 0.62 * cell.y {
        pixel.y -= flesh.bend.y;
    }
    if flesh.glitch.x > 0.0 || flesh.glitch.y > 0.0 {
        pixel -= slip(shown, cell);
    }
    var color = picture(pixel, cell, mesh.instance_index);
    let ahead = picture(pixel + vec2(4.0, 0.0), cell, mesh.instance_index).a;
    let behind = picture(pixel - vec2(4.0, 0.0), cell, mesh.instance_index).a;
    let is_near = max(ahead, behind) > 0.5;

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
    if flesh.infection.x > 0.0 {
        // On him, and now and then one just beside him.
        let is_here = color.a > 0.5 || (is_near && scatter(shown + flesh.glitch.w).z < 0.3);
        let kind = speck(shown);
        if is_here && kind > 0 {
            color = vec4(select(GREEN, PURPLE, kind == 1), 1.0);
        }
    }
    return get_final_color(color, mesh.instance_index);
}
