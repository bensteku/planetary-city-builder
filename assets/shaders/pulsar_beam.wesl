import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

struct PulsarBeamUniform {
    axes: array<vec4<f32>, 2>,
    timing: vec4<f32>,
    beam: vec4<f32>,
    identity: vec4<u32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> pulsar_beam: PulsarBeamUniform;

fn beam_rotate(vector: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let sine = sin(angle);
    let cosine = cos(angle);
    return vector * cosine + cross(axis, vector) * sine
        + axis * dot(axis, vector) * (1.0 - cosine);
}

fn beam_hash(value: f32, seed: u32) -> f32 {
    let angle = value * 91.73 + f32(seed & 65535u) * 0.071;
    return fract(sin(angle) * 43758.5453);
}

fn beam_value_noise(value: f32, seed: u32) -> f32 {
    let cell = floor(value);
    let local = fract(value);
    let blend = local * local * (3.0 - 2.0 * local);
    return mix(beam_hash(cell, seed), beam_hash(cell + 1.0, seed), blend);
}

fn beam_turbulence(along: f32, around: f32, phase: f32, seed: u32) -> f32 {
    let broad = beam_value_noise(along * 5.2 + around * 1.3 - phase * 0.11, seed);
    let folds = beam_value_noise(
        along * 16.7 - around * 4.1 + phase * 0.23,
        seed ^ 0x165667b1u,
    );
    let grain = beam_hash(along * 79.0 + around * 23.0 - phase * 0.47, seed ^ 0x27d4eb2du);
    return clamp(broad * 0.52 + folds * 0.33 + grain * 0.15, 0.0, 1.0);
}

fn pulsar_beam_vertex_position(
    along: f32,
    around: f32,
    strand_index: u32,
    pole_index: u32,
) -> vec3<f32> {
    let spin_axis = normalize(pulsar_beam.axes[0].xyz);
    let magnetic_axis = normalize(pulsar_beam.axes[1].xyz);
    let current_phase = pulsar_beam.timing.x;
    let angular_rate = pulsar_beam.timing.y;
    let maximum_delay = pulsar_beam.timing.z;
    let phase_drift = pulsar_beam.timing.w;
    let half_angle = pulsar_beam.beam.x;
    let beam_length = pulsar_beam.beam.y;
    let source_radius = pulsar_beam.beam.z;
    let irregularity = bitcast<f32>(pulsar_beam.identity.w);
    let delay_curve = pow(along, 1.18);
    let global_pole_seed = pulsar_beam.identity.x ^ pulsar_beam.identity.y
        ^ (pole_index * 0x165667b1u);
    let seed = global_pole_seed ^ (strand_index * 0x27d4eb2du);
    let turbulence = beam_turbulence(along, around, current_phase * 0.17 + phase_drift, seed);
    let centered_turbulence = turbulence - 0.5;
    let global_axis_turbulence = beam_turbulence(
        along,
        0.0,
        current_phase * 0.17 + phase_drift,
        global_pole_seed,
    ) - 0.5;
    let bounded_phase_wobble = irregularity * half_angle * global_axis_turbulence * 0.72;
    let delayed_phase = current_phase - angular_rate * maximum_delay * delay_curve
        + irregularity * global_axis_turbulence * 0.14
        + bounded_phase_wobble;
    let relative_phase = delayed_phase - current_phase;
    let direction = normalize(beam_rotate(magnetic_axis, spin_axis, relative_phase));
    let current_direction = magnetic_axis;
    let radial = normalize(cross(direction, spin_axis));
    let tangent = normalize(cross(direction, radial));
    let current_radial = normalize(cross(current_direction, spin_axis));
    let pole_sign = select(1.0, -1.0, pole_index == 1u);
    let strand_offset = select(
        0.0,
        select(-0.34, 0.34, strand_index == 2u),
        strand_index != 0u,
    );
    let radial_wobble = centered_turbulence * irregularity * 0.72;
    let cone_angle = half_angle * (strand_offset + radial_wobble) * along;
    let cone_direction = normalize(direction * cos(cone_angle) + radial * sin(cone_angle));
    let global_seed = pulsar_beam.identity.x ^ pulsar_beam.identity.y;
    let global_dither_a = beam_value_noise(
        along * 3.1 + current_phase * 0.075 + phase_drift,
        global_seed ^ 0x9e3779b9u,
    ) - 0.5;
    let global_dither_b = beam_value_noise(
        along * 4.4 - current_phase * 0.061 + phase_drift * 1.7,
        global_seed ^ 0x85ebca6bu,
    ) - 0.5;
    let dither_growth = pow(along, 1.4);
    let mean_bias_a = 0.12 + 0.03 * cos(phase_drift);
    let mean_bias_b = -0.05 + 0.025 * sin(phase_drift);
    let global_offset_a = half_angle * dither_growth * (mean_bias_a + global_dither_a * 0.14);
    let global_offset_b = half_angle * dither_growth * (mean_bias_b + global_dither_b * 0.12);
    let travel_direction = normalize(
        cone_direction + radial * global_offset_a + tangent * global_offset_b,
    );
    let root_cone_angle = half_angle * (strand_offset + radial_wobble) * 0.012;
    let root_direction = normalize(
        current_direction * cos(root_cone_angle) + current_radial * sin(root_cone_angle),
    );
    let tube_direction = normalize(tangent * cos(around * 6.28318530718)
        + cross(travel_direction, tangent) * sin(around * 6.28318530718));
    let strand_width = select(0.18, 0.13, strand_index != 0u);
    let tube_radius = max(
        source_radius * 0.02,
        beam_length * tan(half_angle) * strand_width * along,
    ) * (0.92 + turbulence * 0.16);
    let turbulent_offset = centered_turbulence * irregularity * half_angle * beam_length * along * 0.38;
    let position = root_direction * source_radius
        + travel_direction * (along * beam_length)
        + radial * turbulent_offset
        + tube_direction * tube_radius;
    return position * pole_sign;
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    let strand_index = u32(clamp(floor(vertex.uv_b.x + 0.5), 0.0, 2.0));
    let pole_index = u32(clamp(floor(vertex.uv_b.y + 0.5), 0.0, 1.0));
    vertex.position = pulsar_beam_vertex_position(
        vertex.uv.x,
        vertex.uv.y,
        strand_index,
        pole_index,
    );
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
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let along = in.uv.x;
    let strand_index = u32(clamp(floor(in.uv_b.x + 0.5), 0.0, 2.0));
    let pole_index = u32(clamp(floor(in.uv_b.y + 0.5), 0.0, 1.0));
    let seed = pulsar_beam.identity.x ^ pulsar_beam.identity.y
        ^ (strand_index * 0x27d4eb2du) ^ (pole_index * 0x165667b1u);
    let phase = pulsar_beam.timing.x * 0.19 + pulsar_beam.timing.w;
    let flow = beam_turbulence(along, in.uv.y, phase, seed);
    let filament = smoothstep(0.22, 0.84, flow);
    let strand_weight = select(0.72, 1.0, strand_index == 0u);
    let pulse = 0.83 + 0.10 * sin(pulsar_beam.timing.x * 2.0 + along * 8.0 + flow * 4.0)
        + (flow - 0.5) * 0.14;
    let near_source = 0.62 + 0.38 * smoothstep(0.0, 0.14, along);
    let strand_end = 0.70 + beam_hash(f32(strand_index + pole_index * 3u), seed ^ 0x9e3779b9u) * 0.14;
    let edge_warp = (flow - 0.5) * 0.12;
    let local_end = strand_end + edge_warp;
    let tail_fade = 1.0 - smoothstep(local_end - 0.18, local_end + 0.10, along);
    let dissolution = smoothstep(strand_end - 0.24, strand_end - 0.02, along);
    let breakup_flow = beam_turbulence(along * 1.17, in.uv.y * 1.4, phase * 1.7, seed ^ 0x85ebca6bu);
    let fine_fragments = beam_hash(along * 113.0 + in.uv.y * 31.0 - phase * 0.83, seed ^ 0xc2b2ae35u);
    let ragged_density = mix(1.0, 0.12 + breakup_flow * 1.18, dissolution * 0.78);
    let filament_breakup = mix(1.0, 0.08 + smoothstep(0.24, 0.76, fine_fragments) * 1.30, dissolution * 0.86);
    let alpha = pulsar_beam.beam.w * strand_weight * pulse * near_source * tail_fade
        * ragged_density * filament_breakup * (0.70 + filament * 0.30);
    let cyan = vec3<f32>(0.12, 0.48, 1.0);
    let white_blue = vec3<f32>(0.67, 0.88, 1.0);
    let color = mix(cyan, white_blue, smoothstep(0.0, 0.86, along) * 0.74 + filament * 0.18);
    let emission = color * alpha * (0.74 + filament * 0.42);
    pbr_input.material.base_color = vec4<f32>(emission, clamp(alpha, 0.0, 0.94));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
