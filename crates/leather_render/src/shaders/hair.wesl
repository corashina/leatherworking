// One strand of hair or wool. `hair.rs` gives the layout.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let along = normalize(in.world_normal);
    let side = normalize(cross(along, pbr.V) + vec3<f32>(1e-6, 0.0, 0.0));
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
    // A little shorter than 1. If not, some strands that face the camera get a colour that is not
    // a number, and make black dots.
    pbr.N = 0.9999 * normalize(side * round + front * sqrt(1.0 - round * round));
    let matte = step(2.5, count);
    let open = in.uv_b.y;
    // Light goes through the strands, so the shadow between them keeps some colour.
    let color = in.color.rgb * (0.84 + 0.30 * random);
    pbr.material.base_color = vec4<f32>(color * mix(vec3<f32>(0.34, 0.27, 0.22), vec3<f32>(1.0), open), cover);
    pbr.material.perceptual_roughness = mix(0.42, 0.85, matte);
    pbr.material.reflectance = vec3<f32>(mix(0.42, 0.2, matte) * open);
    pbr.diffuse_occlusion = vec3<f32>(0.3 + 0.7 * open);
    pbr.specular_occlusion = open * open;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    out.color.a = cover;
    return out;
}
