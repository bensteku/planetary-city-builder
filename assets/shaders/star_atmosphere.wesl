import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

struct StarAtmosphereUniform {
    color: vec4<f32>,
    animation: vec4<f32>,
    profile: vec4<f32>,
    identity: vec4<u32>,
    active_centers: array<vec4<f32>, 5>,
    active_profiles: array<vec4<f32>, 5>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> star_atmosphere: StarAtmosphereUniform;

fn atmosphere_hash(point: vec3<i32>, seed: u32) -> f32 {
    var value = bitcast<u32>(point.x) * 0x8da6b343u;
    value = value ^ (bitcast<u32>(point.y) * 0xd8163841u);
    value = value ^ (bitcast<u32>(point.z) * 0xcb1ab31fu);
    value = value ^ (seed * 0x9e3779b9u);
    value = (value ^ (value >> 16u)) * 0x7feb352du;
    value = (value ^ (value >> 15u)) * 0x846ca68bu;
    value = value ^ (value >> 16u);
    return f32(value & 0x00ffffffu) * (1.0 / 16777215.0);
}

fn atmosphere_noise(point: vec3<f32>, seed: u32) -> f32 {
    let cell = vec3<i32>(floor(point));
    let fraction = fract(point);
    let blend = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - vec3<f32>(15.0)) + vec3<f32>(10.0));
    let x00 = mix(
        atmosphere_hash(cell, seed),
        atmosphere_hash(cell + vec3<i32>(1, 0, 0), seed),
        blend.x,
    );
    let x10 = mix(
        atmosphere_hash(cell + vec3<i32>(0, 1, 0), seed),
        atmosphere_hash(cell + vec3<i32>(1, 1, 0), seed),
        blend.x,
    );
    let x01 = mix(
        atmosphere_hash(cell + vec3<i32>(0, 0, 1), seed),
        atmosphere_hash(cell + vec3<i32>(1, 0, 1), seed),
        blend.x,
    );
    let x11 = mix(
        atmosphere_hash(cell + vec3<i32>(0, 1, 1), seed),
        atmosphere_hash(cell + vec3<i32>(1, 1, 1), seed),
        blend.x,
    );
    return mix(mix(x00, x10, blend.y), mix(x01, x11, blend.y), blend.z);
}

fn loop_centerline(
    center: vec3<f32>,
    tangent: vec3<f32>,
    side: vec3<f32>,
    along: f32,
    half_arc: f32,
    apex_height: f32,
    phase: f32,
    sway: f32,
) -> vec3<f32> {
    let angle = (along * 2.0 - 1.0) * half_arc;
    let arch = max(sin(along * 3.14159265359), 0.0);
    let lateral = side * arch * sway * sin(phase + along * 6.28318530718);
    let surface_direction = normalize(center * cos(angle) + tangent * sin(angle) + lateral);
    let changing_apex = 1.0 + 0.07 * sin(phase * 0.61 + along * 4.3982297) * arch;
    return surface_direction * (1.0 + apex_height * arch * changing_apex);
}

fn star_loop_vertex_position(along: f32, around: f32, loop_index: u32) -> vec3<f32> {
    let anchor = star_atmosphere.active_centers[loop_index];
    let traits = star_atmosphere.active_profiles[loop_index];
    let center = normalize(anchor.xyz);
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(center.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(center, reference_axis));
    let side = normalize(cross(center, tangent_a));
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y;
    let loop_seed = atmosphere_hash(vec3<i32>(i32(loop_index), 17, 29), seed);
    let phase = star_atmosphere.animation.x * 0.22 + traits.y + loop_seed * 6.28318530718;
    let azimuth = loop_seed * 6.28318530718
        + 0.055 * sin(star_atmosphere.animation.y * 0.14 + traits.y);
    let tangent = tangent_a * cos(azimuth) + side * sin(azimuth);
    let half_arc = 0.055 + anchor.w * 1.0;
    let apex_height = (0.13 + traits.x * 0.58) * (1.0 + 0.045 * sin(phase * 0.57));
    let previous_t = max(along - 0.008, 0.0);
    let next_t = min(along + 0.008, 1.0);
    let point = loop_centerline(center, tangent, side, along, half_arc, apex_height, phase, star_atmosphere.profile.z);
    let previous = loop_centerline(center, tangent, side, previous_t, half_arc, apex_height, phase, star_atmosphere.profile.z);
    let next = loop_centerline(center, tangent, side, next_t, half_arc, apex_height, phase, star_atmosphere.profile.z);
    let path_tangent = normalize(next - previous);
    let radial = normalize(point);
    let tube_normal = normalize(radial - path_tangent * dot(radial, path_tangent));
    let tube_binormal = normalize(cross(path_tangent, tube_normal));
    let angle = around * 6.28318530718;
    let normal = tube_normal * cos(angle) + tube_binormal * sin(angle);
    let arch = max(sin(along * 3.14159265359), 0.0);
    let tube_radius = (0.0045 + traits.x * 0.008) * mix(0.7, 1.25, sqrt(arch));
    return point + normal * tube_radius;
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    let loop_index = u32(clamp(floor(vertex.uv_b.x + 0.5), 0.0, 3.0));
    vertex.position = star_loop_vertex_position(vertex.uv.x, vertex.uv.y, loop_index);
    vertex.normal = normalize(vertex.position);

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var color = star_atmosphere.color.rgb;
    let loop_index = u32(clamp(floor(in.uv_b.x + 0.5), 0.0, 3.0));
    let along = in.uv.x;
    let traits = star_atmosphere.active_profiles[loop_index];
    let footpoint_fade = smoothstep(0.0, 0.08, along)
        * (1.0 - smoothstep(0.91, 1.0, along));
    let pulse = 0.9 + 0.1 * sin(star_atmosphere.animation.y * 0.12 + traits.y + along * 3.4);
    let view_edge = 0.70 + 0.30 * abs(dot(normalize(pbr_input.N), normalize(pbr_input.V)));
    let alpha = star_atmosphere.profile.y * footpoint_fade * pulse * view_edge;
    color *= 1.55 + pulse * 0.45;

    let glow_contribution = clamp(alpha, 0.0, 0.28);
    pbr_input.material.base_color = vec4<f32>(color * glow_contribution, glow_contribution);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
