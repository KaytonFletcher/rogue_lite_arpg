// Cloud shadows drifting over the land, faint wisps of light, and smoke trailing over burnt ground;
// and the warm light over a body that is tended.
// `src/world/map/sky.rs` moves and colors them, and multiplies the picture by twice this color.
//
// All of it is read at whole art pixels of the map, so it stays put when the camera moves and
// never shimmers.

import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;
@if(SRGB_OUTPUT)
import bevy_render::color_operations::linear_to_srgb;

struct Sky {
    // What is left of the light under a cloud, a wisp and smoke.
    shade: vec4<f32>,
    wisp: vec4<f32>,
    smoke: vec4<f32>,
    // How far the low clouds (xy) and the high ones (zw) have come.
    clouds: vec4<f32>,
    // How far the wisps have come (xy), height of the noise from which it is cloud (z).
    wisps: vec4<f32>,
    // Size of the map (xy).
    map: vec4<f32>,
    // Middle of a warm light (xy) and its reach (z), and what it adds there.
    warm_place: vec4<f32>,
    warms: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;
// How burnt the land is, one pixel to a tile.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var burnt_land: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var burnt_sampler: sampler;

fn scatter(cell: vec2<i32>) -> f32 {
    var hash = (bitcast<u32>(cell.x) * 0x9E3779B1u) ^ (bitcast<u32>(cell.y) * 0x85EBCA77u);
    hash = (hash ^ (hash >> 15u)) * 0xC2B2AE3Du;
    hash = (hash ^ (hash >> 13u)) * 0x27D4EB2Fu;
    return f32(hash >> 16u) / 65535.0;
}

// Smooth noise from 0 to 1 with one bump per unit.
fn noise(at: vec2<f32>) -> f32 {
    let corner = floor(at);
    let part = at - corner;
    let t = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    let cell = vec2<i32>(corner);
    let low = mix(scatter(cell), scatter(cell + vec2(1, 0)), t.x);
    let high = mix(scatter(cell + vec2(0, 1)), scatter(cell + vec2(1, 1)), t.x);
    return mix(low, high, t.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = floor(in.world_position.xy);
    let from_middle = place / sky.map.xy * vec2(1.0, -1.0);
    let burnt = textureSample(burnt_land, burnt_sampler, from_middle + 0.5).r;

    // One slow noise bends all the others, so no edge runs straight.
    let bend = noise((place - sky.clouds.zw) / vec2(110.0, 80.0) + 40.0) - 0.5;

    // The low clouds have edges one can see; the high ones only dim the light.
    let low = (place - sky.clouds.xy) / vec2(180.0, 115.0) + bend * vec2(0.6, -0.8);
    let high = (place - sky.clouds.zw) / vec2(330.0, 220.0) + bend * vec2(-0.5, 0.5) + 7.0;
    let near = noise(low) * 0.72 + noise(low * 2.7 + 13.0) * 0.28;
    let edge = sky.wisps.z;
    let shadow = smoothstep(edge - 0.035, edge + 0.035, near) * 0.8
        + smoothstep(0.54, 0.66, noise(high)) * 0.3;

    // Wisps are long and thin, and lie along the wind.
    let strand = (place - sky.wisps.xy) / vec2(150.0, 24.0) + bend * vec2(1.2, 2.6);
    let veil = smoothstep(0.66, 0.98, noise(strand));

    // The ground is seen at a slant, so the light on it is wider than high.
    let off = (place - sky.warm_place.xy) * vec2(1.0, 1.2) / max(sky.warm_place.z, 1.0);
    let warm = pow(max(1.0 - dot(off, off), 0.0), 2.0);

    let light = mix(vec3(1.0), sky.shade.rgb, min(shadow, 1.0))
        * mix(vec3(1.0), mix(sky.wisp.rgb, sky.smoke.rgb, burnt), veil)
        * (vec3(1.0) + sky.warms.rgb * warm);
@if(SRGB_OUTPUT)
    return vec4(linear_to_srgb(light) * 0.5, 1.0);
@else
    return vec4(light * 0.5, 1.0);
}
