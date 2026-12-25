// The one way everything in the 3D game is drawn. A phone's chip works this out for every dot of the
// picture, so it does as little as it can: the light on the town was worked out once, when it was
// built, and comes with each corner; only the figures are lit here.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

const LAMPS: u32 = 9u;

struct Paint {
    // How strongly its own light shows, and in w what it is: 0 lit, 1 light itself, 2 shade, 3 sky,
    // and from 4 on something that flows, as fast as it is over 4. The haze is in the fourth places of
    // sky, moon and moon_from.
    glow: vec4<f32>,
    sky: vec4<f32>,
    moon: vec4<f32>,
    moon_from: vec4<f32>,
    lamp_at: array<vec4<f32>, 9>,
    lamp_light: array<vec4<f32>, 9>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> paint: Paint;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var glow_picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var glow_sampler: sampler;

// Stephen Hill's fit of the ACES film curve, as the engine's own.
fn film(c: vec3<f32>) -> vec3<f32> {
    let a = vec3<f32>(dot(vec3<f32>(0.59719, 0.35458, 0.04823), c), dot(vec3<f32>(0.07600, 0.90834, 0.01566), c), dot(vec3<f32>(0.02840, 0.13383, 0.83777), c));
    let b = (a * (a + 0.0245786) - 0.000090537) / (a * (0.983729 * a + 0.4329510) + 0.238081);
    return saturate(vec3<f32>(dot(vec3<f32>(1.60475, -0.53108, -0.07367), b), dot(vec3<f32>(-0.10208, 1.10813, -0.00605), b), dot(vec3<f32>(-0.00327, -0.07276, 1.07602), b)));
}

// What falls on one place of a figure.
fn light_on(at: vec3<f32>, out: vec3<f32>, to_eye: vec3<f32>, far: f32) -> vec3<f32> {
    var sum = paint.sky.rgb + paint.moon.rgb * max(dot(out, paint.moon_from.xyz), 0.0);
    for (var i = 0u; i < LAMPS; i++) {
        let to = paint.lamp_at[i].xyz - at;
        let d2 = max(dot(to, to), 0.2);
        let edge = max(1.0 - d2 * d2 * paint.lamp_at[i].w, 0.0);
        sum += paint.lamp_light[i].rgb * (max(dot(out, to) * inverseSqrt(d2), 0.0) * edge * edge / d2);
    }
    // A warm light over the left shoulder of whoever is looking, so that nobody fights in the dark and
    // every form has a lit side and a shaded one; a little from the eye itself fills the shade.
    let near = saturate(1.5 - far * 0.13);
    let key = max((dot(out, key_from(to_eye)) + 0.25) / 1.25, 0.0);
    sum += vec3<f32>(1.35, 1.08, 0.80) * (key * key * near) + vec3<f32>(0.34, 0.30, 0.34) * (max(dot(out, to_eye), 0.0) * near);
    // Less light reaches what is down near the floor.
    return sum * mix(0.62, 1.05, saturate(at.y / 1.5));
}

fn key_from(to_eye: vec3<f32>) -> vec3<f32> {
    return normalize(to_eye - view.world_from_view[0].xyz * 0.85 + view.world_from_view[1].xyz * 0.75);
}

// What glances off: a violet edge that lifts a figure off the wall behind it, and the gleam of metal,
// which is brighter where the paint is.
fn shine(seen: vec3<f32>, out: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    let edge = 1.0 - saturate(dot(out, to_eye));
    let half_way = normalize(key_from(to_eye) + to_eye);
    let gleam = pow(saturate(dot(out, half_way)), 28.0) * dot(seen, seen);
    return vec3<f32>(0.20, 0.11, 0.42) * (edge * edge * edge) + vec3<f32>(1.0, 0.86, 0.62) * (gleam * 0.55);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = in.uv;
    if paint.glow.w > 3.5 {
        let along = globals.time * (paint.glow.w - 4.0) * 0.12;
        uv += vec2<f32>(sin(globals.time * 0.5 + uv.y * 5.0) * 0.012, along + sin(globals.time * 0.37 + uv.x * 4.0) * 0.012);
    }
    let seen = textureSample(picture, picture_sampler, uv);
@if(VERTEX_COLORS) {
    if paint.glow.w > 2.5 && paint.glow.w < 3.5 {
        return vec4<f32>(film(seen.rgb * paint.glow.rgb), 1.0);
    }
    if paint.glow.w > 1.5 && paint.glow.w < 2.5 {
        return vec4<f32>(in.color.r, in.color.g, in.color.b + 0.008, seen.r * in.color.a);
    }
    if paint.glow.w > 0.5 && paint.glow.w < 1.5 {
        // Nothing covers what is behind it: it is only added.
        return vec4<f32>(film(seen.rgb * in.color.rgb), 0.0);
    }
}
    let to_eye = view.world_position - in.world_position.xyz;
    let far = length(to_eye);
@if(VERTEX_COLORS)
    // The share of the light that is fire's comes along as well, and flickers.
    let flicker = 0.10 * sin(globals.time * 9.0 + in.world_position.x) + 0.07 * sin(globals.time * 15.7 + in.world_position.z);
@if(VERTEX_COLORS)
    let light = in.color.rgb * (1.0 + flicker * in.color.a);
@if(VERTEX_COLORS)
    let own = textureSample(glow_picture, glow_sampler, uv).rgb * paint.glow.rgb;
@if(!VERTEX_COLORS)
    let light = light_on(in.world_position.xyz, normalize(in.world_normal), to_eye / far, far);
@if(!VERTEX_COLORS)
    let own = seen.rgb * paint.glow.rgb + shine(seen.rgb, normalize(in.world_normal), to_eye / far);
    let thick = far * 0.022;
    let clear = exp(-thick * thick);
    let haze = vec3<f32>(paint.sky.w, paint.moon.w, paint.moon_from.w);
    return vec4<f32>(film(mix(haze, seen.rgb * light + own, clear)), 1.0);
}
