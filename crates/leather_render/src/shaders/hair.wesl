// One strand of hair or wool. `hair.rs` gives the layout.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{view, lights, light_probes, clustered_lights},
    mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE,
    view_transformations::{position_world_to_clip, position_world_to_view},
    clustered_forward::{
        get_clusterable_object_id, unpack_clusterable_object_index_ranges, view_fragment_cluster_index,
    },
    shadows::{fetch_directional_shadow, fetch_spot_shadow},
    pbr_lighting::getDistanceAttenuation,
    pbr_types::pbr_input_new,
    pbr_functions::main_pass_post_lighting_processing,
};
@if(ENVIRONMENT_MAP)
import bevy_pbr::render::mesh_view_bindings::environment_map_sampler;
@if(ENVIRONMENT_MAP && MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::diffuse_environment_maps;
@if(ENVIRONMENT_MAP && !MULTIPLE_LIGHT_PROBES_IN_ARRAY)
import bevy_pbr::render::mesh_view_bindings::diffuse_environment_map;
import bevy_render::maths::quat_rotate;

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let to_world = mesh_functions::get_world_from_local(packed.instance_index);
    let centre = (to_world * vec4<f32>(in.position, 1.0)).xyz;
    let along = normalize((to_world * vec4<f32>(in.normal, 0.0)).xyz);
    let eye = view.world_position.xyz - centre;
    let side = normalize(cross(along, eye) + vec3<f32>(1e-6, 0.0, 0.0));
    // A strand is never thinner than about one pixel. If not, it would flicker.
    let pixel = length(eye) / (view.clip_from_view[1][1] * view.viewport.w) * 2.0;
    let scale = length(to_world[0].xyz);
    let half = max(in.uv_b.x * scale, pixel * 0.55);
    out.world_position = vec4<f32>(centre + side * in.uv.x * half, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    // The direction of the strand. The fragment part makes it round.
    out.world_normal = along;
    out.uv = in.uv;
    // How many pixels wide the strand is.
    out.uv_b = vec2<f32>(half / pixel, in.uv_b.y);
    out.color = in.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
    return out;
}

// One place on a strand.
struct Place {
    world: vec4<f32>,
    // The normal and the direction to the camera.
    n: vec3<f32>,
    v: vec3<f32>,
    color: vec3<f32>,
    // The reflection at right angles. 0 is a strand that does not shine.
    shine: f32,
    // How much of the light around the strand gets to it.
    open: f32,
};

// The part of the light from the direction `l` that goes to the camera.
fn reflected(at: Place, l: vec3<f32>) -> vec3<f32> {
    let nl = saturate(dot(at.n, l));
    var out = at.color / 3.14159;
    if at.shine > 0.0 {
        // The same calculation as for leather, with one roughness for all strands.
        let a = 0.176;
        let h = normalize(l + at.v);
        let nh = saturate(dot(at.n, h));
        let nv = max(dot(at.n, at.v), 0.0001);
        let d = nh * nh * (a * a - 1.0) + 1.0;
        let f = at.shine + (1.0 - at.shine) * pow(1.0 - saturate(dot(l, h)), 5.0);
        out += a * a / (3.14159 * d * d) * 0.5 / mix(2.0 * nl * nv, nl + nv, a) * f;
    }
    return out * nl;
}

// The light of the room from the side of `n`.
fn room_light(n: vec3<f32>) -> vec3<f32> {
    var sum = lights.ambient_color.rgb;
    @if(ENVIRONMENT_MAP)
    if light_probes.view_cubemap_index >= 0 {
        var from_room = quat_rotate(light_probes.view_rotation, n);
        from_room.z = -from_room.z;
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        let room = textureSampleLevel(diffuse_environment_maps[light_probes.view_cubemap_index], environment_map_sampler, from_room, 0.0);
        @else
        let room = textureSampleLevel(diffuse_environment_map, environment_map_sampler, from_room, 0.0);
        sum += room.rgb * light_probes.intensity_for_view;
    }
    return sum;
}

// The light on a strand. The light of Bevy is right for all materials, but it is slow, and many
// strands lie on one pixel. This one has only the parts that a strand needs.
fn lit(at: Place, frag_coord: vec4<f32>) -> vec3<f32> {
    let sources = lights.n_directional_lights;
    let view_z = position_world_to_view(at.world.xyz).z;
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < sources; i += 1u) {
        let light = lights.directional_lights[i];
        let l = light.direction_to_light.xyz;
        if dot(at.n, l) > 0.0 {
            let shadow = fetch_directional_shadow(i, at.world, at.n, view_z, frag_coord.xy);
            sum += reflected(at, l) * light.color.rgb * shadow;
        }
    }
    let near = unpack_clusterable_object_index_ranges(view_fragment_cluster_index(frag_coord.xy, view_z, false));
    for (var i = near.first_spot_light_index_offset; i < near.first_rect_light_index_offset; i += 1u) {
        let id = get_clusterable_object_id(i);
        let light = &clustered_lights.data[id];
        let to_light = (*light).position_radius.xyz - at.world.xyz;
        let l = normalize(to_light);
        let custom = (*light).light_custom_data;
        var down = vec3<f32>(custom.x, 0.0, custom.y);
        down.y = sqrt(max(0.0, 1.0 - dot(down, down)));
        if ((*light).flags & POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u { down.y = -down.y; }
        let cone = saturate(dot(-down, l) * custom.z + custom.w);
        if cone > 0.0 && dot(at.n, l) > 0.0 {
            let shadow = fetch_spot_shadow(id, at.world, at.n, (*light).shadow_map_near_z, frag_coord.xy);
            let color = (*light).color_inverse_square_range;
            sum += reflected(at, l) * color.rgb * getDistanceAttenuation(dot(to_light, to_light), color.w) * cone * cone * shadow;
        }
    }
    sum += room_light(at.n) * at.color * (0.3 + 0.7 * at.open);
    if at.shine > 0.0 {
        // The strand is not a mirror, so the reflection comes from a wide part of the room.
        sum += room_light(reflect(-at.v, at.n)) * (at.shine + 0.006) * at.open * at.open;
    }
    return sum * view.exposure;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let along = normalize(in.world_normal);
    let eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let side = normalize(cross(along, eye) + vec3<f32>(1e-6, 0.0, 0.0));
    let front = cross(side, along);

    // The band shows some fibres side by side. Each one has its own waves and its own end.
    let count = floor(in.color.a);
    let own = fract(in.color.a) * 40.0;
    let t = in.uv.y;
    // Half of the width of one fibre, in pixels.
    let wide = in.uv_b.x / count;
    var cover = 0.0;
    var round = 0.0;
    var random = 0.5;
    // Two sets of fibres cross, so the band does not look combed.
    for (var layer = 0.0; layer < select(1.0, 2.0, count > 2.5); layer += 1.0) {
        let phase = own + layer * 2.6;
        let wave = 0.70 * sin(t * (19.0 + 8.0 * layer) + phase) + 0.40 * sin(t * (43.0 - 9.0 * layer) + phase * 2.3);
        let x = (in.uv.x * 0.5 + 0.5) * count + wave * step(2.5, count) + layer * 0.5;
        let number = floor(x);
        let own_random = fract(sin((number + layer * 9.0) * 12.99 + own * 7.7) * 437.5);
        let u = (x - number) * 2.0 - 1.0;
        let end = 0.74 + 0.26 * own_random;
        let thick = (select(0.72, 0.86, count > 2.5) - 0.28 * own_random) * (1.0 - smoothstep(end - 0.20, end, t) * step(1.5, count));
        let seen = clamp((thick - abs(u)) * wide + 0.5, 0.0, 1.0) * step(0.02, thick);
        // From far away, the fibres become one.
        let one = mix(min(1.25 * thick, 1.0), seen, smoothstep(0.3, 0.9, wide));
        if one > cover {
            cover = one;
            random = own_random;
            // A fibre is a thin cylinder. A very thin one gets the mean of its sides.
            round = clamp(u / max(thick, 0.1), -1.0, 1.0) * clamp((wide - 0.5) * 0.6, 0.0, 0.9);
        }
    }
    if cover < 0.06 { discard; }
    var at: Place;
    at.world = in.world_position;
    // A little shorter than 1. If not, some strands that face the camera get a colour that is not
    // a number, and make black dots.
    at.n = 0.9999 * normalize(side * round + front * sqrt(1.0 - round * round));
    at.v = eye;
    at.open = in.uv_b.y;
    // Light goes through the strands, so the shadow between them keeps some colour.
    let color = in.color.rgb * (0.84 + 0.30 * random);
    at.color = color * mix(vec3<f32>(0.34, 0.27, 0.22), vec3<f32>(1.0), at.open);
    // Wool does not shine.
    at.shine = select(0.028 * at.open * at.open, 0.0, count > 2.5);
    var rest = pbr_input_new();
    rest.frag_coord = in.position;
    rest.world_position = in.world_position;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(rest, vec4<f32>(lit(at, in.position), cover));
    out.color.a = cover;
    return out;
}
