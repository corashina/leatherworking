// The room. Its pictures hold colour and light together. This shader adds small detail and soft
// reflections. `room.rs` gives the data.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::{view, globals, light_probes, environment_map_sampler},
    view_transformations::position_world_to_clip,
    pbr_types::pbr_input_new,
    pbr_functions::main_pass_post_lighting_processing,
};
@if(ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::specular_environment_maps;
@if(ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::specular_environment_map;

// The cube is brighter than the room, because the light of the game is stronger there.
const MIRROR = 0.11;

struct RoomParams {
    light: f32,
    usual: f32,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> params: RoomParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var pages: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var page_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var detail: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var detail_sampler: sampler;

struct Point {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) detail: vec2<f32>,
    // The light of a point without a page, then the page. -1 is no page.
    @location(4) color: vec4<f32>,
    // Gloss, metal, kind of detail, strength of detail.
    @location(5) finish: vec4<f32>,
};

struct Pixel {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // `centroid`: at the edge of a leaf, a value outside the triangle can be black.
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(3) detail: vec2<f32>,
    @location(4) @interpolate(perspective, centroid) color: vec3<f32>,
    @location(5) @interpolate(flat) page: f32,
    @location(6) @interpolate(flat) finish: vec4<f32>,
};

// The leaves of the plants move a little in the air. Only leaves, bulbs and dark hidden sides have no
// page, and a bulb is much brighter than a leaf.
fn breeze(p: vec3<f32>, color: vec4<f32>) -> vec3<f32> {
    let light = max(color.r, max(color.g, color.b));
    if color.a >= 0.0 || light > 12.0 {
        return vec3<f32>(0.0);
    }
    let t = globals.time;
    let gust = 0.6 + 0.4 * sin(t * 0.37 + p.x * 0.01);
    let a = sin(t * 1.1 + p.x * 0.09 + p.y * 0.05) + 0.4 * sin(t * 2.7 + p.z * 0.17 + p.y * 0.11);
    let b = sin(t * 0.9 + p.z * 0.08 + p.y * 0.06);
    return vec3<f32>(a, 0.25 * b, 0.7 * b) * 0.55 * gust * smoothstep(0.06, 0.2, light);
}

// The place of the fire in the stove. `room.py` and `air.rs` have it too.
const FIRE = vec3<f32>(193.0, -39.0, -116.0);

// The light of the flames moves on all that is near the stove.
fn flicker(p: vec3<f32>) -> vec3<f32> {
    let t = globals.time;
    let away = distance(p, FIRE);
    let near = 1.0 / (1.0 + away * away / 3600.0);
    let beat = sin(t * 9.1) * sin(t * 5.3 + 1.0) + 0.6 * sin(t * 2.1 + 0.5) * sin(t * 13.7);
    return 1.0 + vec3<f32>(0.42, 0.30, 0.16) * beat * near;
}

@vertex
fn vertex(in: Point) -> Pixel {
    var out: Pixel;
    let to_world = mesh_functions::get_world_from_local(in.instance);
    out.world = (to_world * vec4<f32>(in.position, 1.0)).xyz + breeze(in.position, in.color);
    out.position = position_world_to_clip(out.world);
    out.normal = in.normal;
    out.uv = in.uv;
    out.detail = in.detail;
    out.color = in.color.rgb;
    out.page = in.color.a;
    out.finish = in.finish;
    return out;
}

// The room in the direction `r`, from the same cube as the reflections of the leather.
fn mirrored(r: vec3<f32>, rough: f32) -> vec3<f32> {
    @if(ENVIRONMENT_MAP) {
        let way = vec3<f32>(r.xy, -r.z);
        let level = rough * f32(light_probes.smallest_specular_mip_level_for_view);
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY) {
            if light_probes.view_cubemap_index >= 0 {
                return textureSampleLevel(specular_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, way, level).rgb;
            }
        }
        @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY) {
            return textureSampleLevel(specular_environment_map, environment_map_sampler, way, level).rgb;
        }
    }
    return vec3<f32>(0.0);
}

// The light that a thing adds to a surface, and the part of the old light that it stops.
@if(PATCH)
@fragment
fn fragment(in: Pixel) -> @location(0) vec4<f32> {
    var input = pbr_input_new();
    input.frag_coord = in.position;
    let light = main_pass_post_lighting_processing(input, vec4<f32>(in.color * params.light / params.usual, 1.0));
    // `things.py` writes the shadow in the place of the detail.
    return vec4<f32>(light.rgb, saturate(in.detail.x));
}

@if(!PATCH)
@fragment
fn fragment(in: Pixel) -> @location(0) vec4<f32> {
    let texel = textureSample(pages, page_sampler, in.uv, max(i32(in.page), 0)).rgb;
    @if(!SIMPLE)
    let small = textureSample(detail, detail_sampler, in.detail).rgb;
    var color = in.color * params.light / params.usual;
    if in.page >= 0.0 {
        // The file has more steps for dark places.
        color = texel * sqrt(texel) * params.light;
        @if(!SIMPLE) {
            let kind = in.finish.z * 2.0;
            let value = select(select(small.b, small.g, kind < 1.5), small.r, kind < 0.5);
            color *= 1.0 + in.finish.w * (value * 2.0 - 1.0);
        }
    }

    @if(!SIMPLE)
    color *= flicker(in.world);

    let gloss = in.finish.x;
    @if(!SIMPLE)
    if gloss > 0.02 {
        let v = normalize(view.world_position - in.world);
        let n = normalize(in.normal);
        let nv = max(dot(n, v), 0.0);
        let rough = mix(0.85, 0.22, gloss);
        let base = mix(0.035, 0.75, in.finish.y);
        let edge = (max(1.0 - rough, base) - base) * pow(1.0 - nv, 5.0);
        // A dark corner gets less of the reflection, because things are in front of it.
        let open = saturate(dot(color, vec3<f32>(1.4)) / params.light * params.usual);
        let tint = mix(vec3<f32>(1.0), color / max(max(color.r, max(color.g, color.b)), 0.001), in.finish.y);
        color += mirrored(reflect(-v, n), rough) * tint * (base + edge) * open * MIRROR * params.light / params.usual;
    }

    var input = pbr_input_new();
    input.frag_coord = in.position;
    return main_pass_post_lighting_processing(input, vec4<f32>(color, 1.0));
}
