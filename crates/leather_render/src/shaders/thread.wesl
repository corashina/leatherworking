// Waxed linen thread. uv.x goes around one strand (0 to 1), uv.y goes along it in mm.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import leather_render::shaders::noise::{value, visible};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let pixel = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz))) * 10.0;
    let show = visible(0.06, pixel);
    // The fibres of a strand twist too.
    let across = abs(fract(in.uv.x + in.uv.y * 0.35) * 2.0 - 1.0) * 9.0;
    let fibre = value(vec2<f32>(across, in.uv.y * 1.6), 61u);
    let wax = value(in.world_position.xz * 9.0, 62u);
    let deep = clamp(in.uv_b.x, 0.0, 1.0);
    let shade = mix(0.88, 0.62 + 0.5 * fibre, show) * (0.93 + 0.14 * wax);
    pbr.material.base_color = vec4<f32>(pbr.material.base_color.rgb * shade * mix(0.35, 1.0, deep), 1.0);
    pbr.material.perceptual_roughness = 0.50 + 0.16 * wax;
    pbr.diffuse_occlusion = vec3<f32>(mix(0.25, 1.0, deep));
    pbr.specular_occlusion = deep;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
