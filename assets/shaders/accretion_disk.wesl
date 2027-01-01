import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

const OUTSIDE_VOLUME_STEPS: u32 = 32u;
const INSIDE_VOLUME_STEPS: u32 = 64u;
const BLACK_HOLE_OUTSIDE_VOLUME_STEPS: u32 = 64u;
const BLACK_HOLE_INSIDE_VOLUME_STEPS: u32 = 48u;
const BLACK_HOLE_SAMPLE_COUNT_MULTIPLIER: f32 = 1.15;

struct AccretionDiskUniform {
    timing: vec4<f32>,
    profile: vec4<f32>,
    outer_color: vec4<f32>,
    inner_color: vec4<f32>,
    identity: vec4<u32>,
    camera_local: vec4<f32>,
    lensing: vec4<f32>,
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
    let local_rotation = phase / pow(max(radius, 0.15), 1.5);
    let sheared_angle = angle - local_rotation;
    let ring = vec2<f32>(cos(sheared_angle), sin(sheared_angle));
    let radial = radius * radial_frequency;
    let point = vec2<f32>(
        ring.x * angular_frequency + radial,
        ring.y * angular_frequency - radial * 0.73,
    );
    return disk_noise(point, seed);
}

fn disk_flow(radius: f32, angle: f32, phase: f32, seed: u32, inside_view: bool) -> f32 {
    let broad = disk_polar_noise(radius, angle, phase, 3.8, 2.7, seed);
    let fold_radial_frequency = select(18.0, 14.0, inside_view);
    let fold_angular_frequency = select(12.0, 9.0, inside_view);
    let grain_radial_frequency = select(34.0, 22.0, inside_view);
    let grain_angular_frequency = select(20.0, 14.0, inside_view);
    let turbulence = accretion_disk.profile.z;
    let warp_radius = radius + (broad - 0.5) * (0.018 + turbulence * 0.034);
    let warp_angle = angle
        + (broad - 0.5) * (0.16 + turbulence * 0.20) / max(radius, 0.18);
    let folds = disk_polar_noise(
        warp_radius,
        warp_angle,
        phase,
        fold_radial_frequency,
        fold_angular_frequency,
        seed ^ 0x9e3779b9u,
    );
    let grain_radius = warp_radius + (folds - 0.5) * (0.004 + turbulence * 0.009);
    let grain_angle = warp_angle
        + (folds - 0.5) * (0.04 + turbulence * 0.08) / max(radius, 0.18);
    let grain = disk_polar_noise(
        grain_radius,
        grain_angle,
        phase,
        grain_radial_frequency,
        grain_angular_frequency,
        seed ^ 0x85ebca6bu,
    );
    return clamp(broad * 0.38 + folds * 0.52 + grain * 0.10, 0.0, 1.0);
}

fn position_in_lensing_space(local_position: vec3<f32>, proxy_half_height: f32) -> vec3<f32> {
    return vec3<f32>(local_position.xy, local_position.z * proxy_half_height);
}

fn box_exit_distance(
    origin: vec3<f32>,
    direction: vec3<f32>,
    half_height: f32,
) -> f32 {
    let half_size = vec3<f32>(1.0, 1.0, half_height);
    let reciprocal_sign = select(vec3<f32>(1.0), vec3<f32>(-1.0), direction < vec3<f32>(0.0));
    let reciprocal = reciprocal_sign / max(abs(direction), vec3<f32>(0.00001));
    let first = (-half_size - origin) * reciprocal;
    let second = (half_size - origin) * reciprocal;
    let far_side = max(first, second);
    return max(0.0, min(far_side.x, min(far_side.y, far_side.z)));
}

fn position_inside_proxy(position: vec3<f32>, proxy_half_height: f32) -> bool {
    return all(abs(position.xy) <= vec2<f32>(1.001))
        && abs(position.z) <= proxy_half_height * 1.001;
}

fn segment_hits_shadow(start: vec3<f32>, end: vec3<f32>, shadow_radius: f32) -> bool {
    let segment = end - start;
    let segment_length_squared = max(dot(segment, segment), 0.0000001);
    let closest_fraction = clamp(-dot(start, segment) / segment_length_squared, 0.0, 1.0);
    let closest_position = start + segment * closest_fraction;
    return dot(closest_position, closest_position) <= shadow_radius * shadow_radius;
}

fn bend_light_direction(
    position: vec3<f32>,
    direction: vec3<f32>,
    travel_distance: f32,
    lensing_strength: f32,
    shadow_radius: f32,
) -> vec3<f32> {
    let radius_squared = dot(position, position);
    let radial_direction = position * inverseSqrt(max(radius_squared, 0.0000001));
    let transverse_direction = radial_direction - direction * dot(radial_direction, direction);
    let softened_radius_squared = max(radius_squared, shadow_radius * shadow_radius);
    let curvature = 1.15 * lensing_strength * shadow_radius / softened_radius_squared;
    return normalize(direction - transverse_direction * curvature * travel_distance);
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
    let camera_local = accretion_disk.camera_local.xyz;
    let camera_inside = all(abs(camera_local) < vec3<f32>(1.0));
    if ((!camera_inside && !is_front) || (camera_inside && is_front)) {
        discard;
    }

    let proxy_half_height = max(accretion_disk.lensing.z, accretion_disk.profile.y);
    let camera_position = position_in_lensing_space(camera_local, proxy_half_height);
    let surface_local = vec3<f32>(in.uv, in.uv_b.x);
    let surface_position = position_in_lensing_space(surface_local, proxy_half_height);
    var ray_origin = surface_position;
    var ray_direction = normalize(surface_position - camera_position);
    if (camera_inside) {
        ray_origin = camera_position;
    }

    let path_length = box_exit_distance(ray_origin, ray_direction, proxy_half_height);
    if (path_length <= 0.0001) {
        discard;
    }

    let has_lensing = accretion_disk.lensing.x > 0.001;
    let sample_count = select(
        select(OUTSIDE_VOLUME_STEPS, BLACK_HOLE_OUTSIDE_VOLUME_STEPS, has_lensing),
        select(INSIDE_VOLUME_STEPS, BLACK_HOLE_INSIDE_VOLUME_STEPS, has_lensing),
        camera_inside,
    );
    let step_length = path_length / f32(sample_count);
    let maximum_sample_count = u32(ceil(
        f32(sample_count) * select(1.0, BLACK_HOLE_SAMPLE_COUNT_MULTIPLIER, has_lensing),
    ));
    let seed = accretion_disk.identity.x ^ accretion_disk.identity.y;
    let shadow_radius = accretion_disk.lensing.y;
    var transmittance = 1.0;
    var accumulated_color = vec3<f32>(0.0);

    for (var step_index = 0u; step_index < maximum_sample_count; step_index += 1u) {
        if (!camera_inside && transmittance < 0.025) {
            break;
        }
        if (!position_inside_proxy(ray_origin, proxy_half_height)) {
            break;
        }

        let half_step = step_length * 0.5;
        let midpoint_direction = bend_light_direction(
            ray_origin,
            ray_direction,
            half_step,
            accretion_disk.lensing.x,
            shadow_radius,
        );
        let sample_position = ray_origin + midpoint_direction * half_step;
        let next_direction = bend_light_direction(
            sample_position,
            midpoint_direction,
            half_step,
            accretion_disk.lensing.x,
            shadow_radius,
        );
        let next_position = sample_position + next_direction * half_step;
        if (has_lensing && segment_hits_shadow(ray_origin, next_position, shadow_radius)) {
            transmittance = 0.0;
            break;
        }

        let radius = length(sample_position.xy);
        let angle = atan2(sample_position.y, sample_position.x);
        let vertical_position = sample_position.z / max(accretion_disk.profile.y, 0.001);
        let phase = accretion_disk.timing.x;
        let outer_edge_noise = disk_polar_noise(
            0.96,
            angle,
            phase * 0.72 + vertical_position * 0.35,
            4.0,
            5.0,
            seed ^ 0xc2b2ae35u,
        );
        let inner_edge_noise = disk_polar_noise(
            max(accretion_disk.profile.x, 0.15),
            angle,
            phase * 0.12 + vertical_position * 0.06,
            5.0,
            6.0,
            seed ^ 0x27d4eb2du,
        );
        let outer_limit = 0.91 + (outer_edge_noise - 0.5) * accretion_disk.profile.z * 0.13;
        let inner_limit = accretion_disk.profile.x
            + (inner_edge_noise - 0.5) * accretion_disk.profile.z * 0.016;
        if (radius >= outer_limit) {
            ray_origin = next_position;
            ray_direction = next_direction;
            continue;
        }

        let flow = disk_flow(
            radius + vertical_position * 0.003,
            angle,
            phase + vertical_position * 0.31,
            seed,
            camera_inside,
        );
        let turbulence = accretion_disk.profile.z;
        let filament_angle = angle
            + (flow - 0.5) * (0.08 + turbulence * 0.16) / max(radius, 0.18);
        let filament_radial_frequency = select(26.0, 18.0, camera_inside);
        let filament_angular_frequency = select(15.0, 11.0, camera_inside);
        let filaments = disk_polar_noise(
            radius + (flow - 0.5) * (0.014 + turbulence * 0.022) + vertical_position * 0.004,
            filament_angle,
            phase * 0.82 + vertical_position * 0.67,
            filament_radial_frequency,
            filament_angular_frequency,
            seed ^ 0x85ebca6bu,
        );
        let fine_grain_angle = filament_angle
            + (filaments - 0.5) * (0.035 + turbulence * 0.075) / max(radius, 0.18);
        let fine_radial_frequency = select(36.0, 24.0, camera_inside);
        let fine_angular_frequency = select(20.0, 15.0, camera_inside);
        let fine_grain = disk_polar_noise(
            radius + (filaments - 0.5) * (0.003 + turbulence * 0.006) - vertical_position * 0.003,
            fine_grain_angle,
            phase * 1.13 - vertical_position * 0.49,
            fine_radial_frequency,
            fine_angular_frequency,
            seed ^ 0x27d4eb2du,
        );
        let cloud = smoothstep(0.30, 0.70, flow * 0.50 + filaments * 0.44 + fine_grain * 0.06);
        let inner_edge_start = select(inner_limit + 0.002, inner_limit - 0.060, camera_inside);
        let inner_edge_end = select(inner_limit + 0.014, inner_limit + 0.060, camera_inside);
        let radial_in = smoothstep(inner_edge_start, inner_edge_end, radius);
        let radial_out = 1.0 - smoothstep(outer_limit - 0.09, outer_limit, radius);
        let vertical_density = exp(-vertical_position * vertical_position * 7.0);
        let band_radial_frequency = select(25.0, 17.0, camera_inside);
        let banding = 0.5 + 0.5 * sin(
            radius * band_radial_frequency + sin(angle * 4.0 - phase) * 2.4 + flow * 5.0,
        );
        let band_density = 0.92 + banding * 0.08;
        let disk_density = vertical_density * radial_in * radial_out * (0.10 + cloud * 0.90) * band_density;
        if (disk_density > 0.001) {
            let sample_alpha = 1.0 - exp(-disk_density * step_length * 4.8);
            let inner_heat = pow(1.0 - smoothstep(inner_limit, 1.0, radius), 1.45);
            let hot_mix = clamp(inner_heat * 0.82 + banding * 0.18, 0.0, 1.0);
            let color = mix(accretion_disk.outer_color.rgb, accretion_disk.inner_color.rgb, hot_mix);
            let local_brightness = (0.55 + flow * 0.38 + inner_heat * 0.90) * accretion_disk.profile.w;
            accumulated_color += transmittance * sample_alpha * color * local_brightness;
            transmittance *= 1.0 - sample_alpha;
        }

        ray_origin = next_position;
        ray_direction = next_direction;
    }

    let optical_opacity = 1.0 - transmittance;
    let transition_visibility = clamp(accretion_disk.timing.z, 0.0, 1.0);
    let opacity = optical_opacity * transition_visibility;
    if (opacity < 0.003) {
        discard;
    }
    let straight_color = accumulated_color / max(optical_opacity, 0.003);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4<f32>(straight_color, opacity);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
