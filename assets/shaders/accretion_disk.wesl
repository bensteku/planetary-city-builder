import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

const VOLUME_STEPS: u32 = 32u;

struct AccretionDiskUniform {
    timing: vec4<f32>,
    profile: vec4<f32>,
    outer_color: vec4<f32>,
    inner_color: vec4<f32>,
    identity: vec4<u32>,
    camera_local: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> accretion_disk: AccretionDiskUniform;

fn disk_hash(cell: vec2<f32>, seed: u32) -> f32 {
    let value = dot(cell, vec2<f32>(127.1, 311.7)) + f32(seed & 65535u) * 0.071;
    return fract(sin(value) * 43758.5453);
}

fn disk_noise(point: vec2<f32>, seed: u32) -> f32 {
    let cell = floor(point);
    let local = fract(point);
    let blend = local * local * (3.0 - 2.0 * local);
    let lower = mix(
        disk_hash(cell, seed),
        disk_hash(cell + vec2<f32>(1.0, 0.0), seed),
        blend.x,
    );
    let upper = mix(
        disk_hash(cell + vec2<f32>(0.0, 1.0), seed),
        disk_hash(cell + vec2<f32>(1.0, 1.0), seed),
        blend.x,
    );
    return mix(lower, upper, blend.y);
}

fn disk_polar_noise(
    radius: f32,
    angle: f32,
    phase: f32,
    radial_frequency: f32,
    angular_frequency: f32,
    seed: u32,
) -> f32 {
    let local_rotation = phase / pow(max(radius, 0.15), 1.22);
    let sheared_angle = angle - local_rotation;
    let ring = vec2<f32>(cos(sheared_angle), sin(sheared_angle));
    let radial = radius * radial_frequency;
    let point = vec2<f32>(
        ring.x * angular_frequency + radial,
        ring.y * angular_frequency - radial * 0.73,
    );
    return disk_noise(point, seed);
}

fn disk_flow(radius: f32, angle: f32, phase: f32, seed: u32) -> f32 {
    let broad = disk_polar_noise(radius, angle, phase, 7.0, 5.0, seed);
    let folds = disk_polar_noise(radius, angle, phase, 19.0, 13.0, seed ^ 0x9e3779b9u);
    let grain = disk_polar_noise(radius, angle, phase, 42.0, 24.0, seed ^ 0x85ebca6bu);
    return clamp(broad * 0.42 + folds * 0.36 + grain * 0.22, 0.0, 1.0);
}

fn box_exit_distance(origin: vec3<f32>, direction: vec3<f32>) -> f32 {
    let reciprocal_sign = select(vec3<f32>(1.0), vec3<f32>(-1.0), direction < vec3<f32>(0.0));
    let reciprocal = reciprocal_sign / max(abs(direction), vec3<f32>(0.00001));
    let first = (vec3<f32>(-1.0) - origin) * reciprocal;
    let second = (vec3<f32>(1.0) - origin) * reciprocal;
    let far_side = max(first, second);
    return max(0.0, min(far_side.x, min(far_side.y, far_side.z)));
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    let vertex = decompress_vertex(vertex_input, vertex_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    let world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    var out: VertexOutput;
    out.world_position = world_position;
    out.position = position_world_to_clip(world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
@if(VERTEX_UVS_A)
    out.uv = vertex.position.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(vertex.position.z, 0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let camera = accretion_disk.camera_local.xyz;
    let camera_inside = all(abs(camera) < vec3<f32>(1.0));
    if ((!camera_inside && !is_front) || (camera_inside && is_front)) {
        discard;
    }

    let surface_position = vec3<f32>(in.uv, in.uv_b.x);
    var ray_origin = surface_position;
    var ray_direction = normalize(surface_position - camera);
    var path_length = 0.0;
    if (camera_inside) {
        ray_origin = camera;
        path_length = length(surface_position - camera);
    } else {
        path_length = box_exit_distance(ray_origin, ray_direction);
    }
    if (path_length <= 0.0001) {
        discard;
    }

    let step_length = path_length / f32(VOLUME_STEPS);
    let seed = accretion_disk.identity.x ^ accretion_disk.identity.y;
    var transmittance = 1.0;
    var accumulated_color = vec3<f32>(0.0);
    for (var step_index = 0u; step_index < VOLUME_STEPS; step_index += 1u) {
        if (transmittance < 0.025) {
            break;
        }
        let distance = (f32(step_index) + 0.5) * step_length;
        let sample_position = ray_origin + ray_direction * distance;
        let radius = length(sample_position.xy);
        let angle = atan2(sample_position.y, sample_position.x);
        let phase = accretion_disk.timing.x;
        let outer_edge_noise = disk_polar_noise(
            0.96,
            angle,
            phase * 0.72 + sample_position.z * 0.35,
            4.0,
            5.0,
            seed ^ 0xc2b2ae35u,
        );
        let inner_edge_noise = disk_polar_noise(
            max(accretion_disk.profile.x, 0.15),
            angle,
            phase * 0.12 + sample_position.z * 0.06,
            5.0,
            6.0,
            seed ^ 0x27d4eb2du,
        );
        let outer_limit = 0.91 + (outer_edge_noise - 0.5) * accretion_disk.profile.z * 0.13;
        let inner_limit = accretion_disk.profile.x
            + (inner_edge_noise - 0.5) * accretion_disk.profile.z * 0.016;
        if (radius >= outer_limit || abs(sample_position.z) > 1.0) {
            continue;
        }

        let flow = disk_flow(
            radius + sample_position.z * 0.003,
            angle,
            phase + sample_position.z * 0.31,
            seed,
        );
        let filaments = disk_polar_noise(
            radius + (flow - 0.5) * 0.018 + sample_position.z * 0.004,
            angle,
            phase * 0.82 + sample_position.z * 0.67,
            28.0,
            17.0,
            seed ^ 0x85ebca6bu,
        );
        let fine_grain = disk_polar_noise(
            radius + (filaments - 0.5) * 0.009 - sample_position.z * 0.003,
            angle,
            phase * 1.13 - sample_position.z * 0.49,
            58.0,
            31.0,
            seed ^ 0x27d4eb2du,
        );
        let cloud = smoothstep(0.26, 0.76, flow * 0.45 + filaments * 0.39 + fine_grain * 0.16);
        let inner_edge_start = select(inner_limit + 0.002, inner_limit - 0.060, camera_inside);
        let inner_edge_end = select(inner_limit + 0.014, inner_limit + 0.060, camera_inside);
        let radial_in = smoothstep(inner_edge_start, inner_edge_end, radius);
        let radial_out = 1.0 - smoothstep(outer_limit - 0.09, outer_limit, radius);
        let vertical_density = exp(-sample_position.z * sample_position.z * 7.0);
        let banding = 0.5 + 0.5 * sin(radius * 37.0 + sin(angle * 4.0 - phase) * 2.4 + flow * 5.0);
        let band_density = 0.84 + banding * 0.16;
        let density = vertical_density * radial_in * radial_out * (0.16 + cloud * 0.84) * band_density;
        if (density <= 0.001) {
            continue;
        }

        let sample_alpha = 1.0 - exp(-density * step_length * 4.8);
        let inner_heat = pow(1.0 - smoothstep(inner_limit, 1.0, radius), 1.45);
        let hot_mix = clamp(inner_heat * 0.82 + banding * 0.18, 0.0, 1.0);
        let color = mix(accretion_disk.outer_color.rgb, accretion_disk.inner_color.rgb, hot_mix);
        let local_brightness = (0.55 + flow * 0.38 + inner_heat * 0.90) * accretion_disk.profile.w;
        accumulated_color += transmittance * sample_alpha * color * local_brightness;
        transmittance *= 1.0 - sample_alpha;
    }

    let opacity = 1.0 - transmittance;
    if (opacity < 0.003) {
        discard;
    }
    let straight_color = accumulated_color / max(opacity, 0.003);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4<f32>(straight_color, opacity);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
