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
    corona_motion: vec4<f32>,
    profile: vec4<f32>,
    identity: vec4<u32>,
    complex: vec4<f32>,
    complex_profile: vec4<f32>,
    site_centers: array<vec4<f32>, 8>,
    site_profiles: array<vec4<f32>, 8>,
    eruption: vec4<f32>,
    jets: array<vec4<f32>, 3>,
    coronal_holes: array<vec4<f32>, 2>,
    coronal_hole_profiles: array<vec4<f32>, 2>,
    streamers: array<vec4<f32>, 3>,
    streamer_profiles: array<vec4<f32>, 3>,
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
    short_noise: f32,
    slow_noise: f32,
    eruption: f32,
    eruption_progress: f32,
) -> vec3<f32> {
    let arch = max(sin(along * 3.14159265359), 0.0)
        * (1.0 + 0.13 * short_noise + 0.10 * slow_noise);
    let asymmetry = 0.08 * slow_noise * arch * (along - 0.5);
    let angle = (along * 2.0 - 1.0) * half_arc + asymmetry;
    let lateral = side * arch * sway
        * (0.62 * sin(phase + along * 6.28318530718) + 0.38 * short_noise);
    let surface_direction = normalize(center * cos(angle) + tangent * sin(angle) + lateral);
    let changing_apex = 1.0 + 0.08 * slow_noise * arch;
    let eruption_lift = eruption * (0.10 + 0.42 * arch)
        * (0.55 + 0.45 * eruption_progress);
    return surface_direction * (1.0 + apex_height * arch * changing_apex + eruption_lift);
}

fn star_loop_vertex_position(along: f32, around: f32, loop_index: u32) -> vec3<f32> {
    let site_index = loop_index;
    let anchor = star_atmosphere.site_centers[site_index];
    let traits = star_atmosphere.site_profiles[site_index];
    let center = normalize(anchor.xyz);
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(center.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(center, reference_axis));
    let side = normalize(cross(center, tangent_a));
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
    let loop_seed = atmosphere_hash(vec3<i32>(i32(loop_index), 17, 29), seed);
    let phase = star_atmosphere.animation.x * 1.15 + loop_seed * 6.28318530718;
    let base_axis = tangent_a * cos(traits.x) + side * sin(traits.x);
    let cross_axis = normalize(cross(center, base_axis));
    let loop_angle = loop_seed * 6.28318530718;
    let azimuth = loop_angle + 0.055 * star_atmosphere.animation.z + 0.025 * star_atmosphere.animation.y;
    let tangent = base_axis * cos(azimuth) + cross_axis * sin(azimuth);
    let strand_scale = 0.72 + loop_seed * 0.58;
    let eruptive_strand = select(0.0, 1.0, loop_index == 0u);
    let half_arc = traits.y * strand_scale * (1.0 + star_atmosphere.eruption.x * eruptive_strand * 1.7);
    let strand_activity = 0.65 + 0.35 * fract(loop_seed * 17.31);
    let slow_shape = 1.0 + 0.045 * star_atmosphere.animation.z + 0.025 * star_atmosphere.animation.y;
    let apex_height = (0.025 + 0.07 * strand_activity) * (0.82 + traits.z * 0.28) * slow_shape;
    let short_noise = atmosphere_noise(
        vec3<f32>(
            along * 8.0 + star_atmosphere.animation.x * 0.26,
            around * 2.0 + loop_angle + star_atmosphere.animation.x * 0.26,
            star_atmosphere.animation.y * 0.31 + star_atmosphere.animation.z * 0.17,
        ),
        seed ^ (loop_index * 0x9e3779b9u),
    ) * 2.0 - 1.0;
    let slow_noise = atmosphere_noise(
        vec3<f32>(
            along * 3.0 + loop_angle + star_atmosphere.animation.z * 0.38,
            around * 0.7 + star_atmosphere.animation.z * 0.24,
            star_atmosphere.animation.z * 0.23 + star_atmosphere.animation.x * 0.19,
        ),
        seed ^ 0x85ebca6bu,
    ) * 2.0 - 1.0;
    let eruption_lift = star_atmosphere.eruption.x * eruptive_strand;
    let previous_t = max(along - 0.008, 0.0);
    let next_t = min(along + 0.008, 1.0);
    let eruption_progress = star_atmosphere.eruption.y * eruptive_strand;
    let point = loop_centerline(center, tangent, cross_axis, along, half_arc, apex_height, phase, star_atmosphere.profile.z, short_noise, slow_noise, eruption_lift, eruption_progress);
    let previous = loop_centerline(center, tangent, cross_axis, previous_t, half_arc, apex_height, phase, star_atmosphere.profile.z, short_noise, slow_noise, eruption_lift, eruption_progress);
    let next = loop_centerline(center, tangent, cross_axis, next_t, half_arc, apex_height, phase, star_atmosphere.profile.z, short_noise, slow_noise, eruption_lift, eruption_progress);
    let path_tangent = normalize(next - previous);
    let radial = normalize(point);
    let tube_normal = normalize(radial - path_tangent * dot(radial, path_tangent));
    let tube_binormal = normalize(cross(path_tangent, tube_normal));
    let angle = around * 6.28318530718;
    let normal = tube_normal * cos(angle) + tube_binormal * sin(angle);
    let arch = max(sin(along * 3.14159265359), 0.0);
    let outline_noise = atmosphere_noise(
        vec3<f32>(
            along * 13.0 + loop_angle + star_atmosphere.animation.x * 0.2,
            around * 4.0 + star_atmosphere.animation.x * 0.2,
            star_atmosphere.animation.y * 0.27 + star_atmosphere.animation.z * 0.11,
        ),
        seed ^ 0xc2b2ae35u,
    ) * 2.0 - 1.0;
    let tube_radius = (0.0018 + traits.z * 0.0042)
        * mix(0.55, 1.22, sqrt(arch))
        * (1.0 + 0.28 * outline_noise + eruption_lift * 0.22);
    return point + normal * tube_radius;
}

fn star_jet_vertex_position(along: f32, around: f32, jet_index: u32) -> vec3<f32> {
    let site_index = jet_index * 3u;
    let anchor = star_atmosphere.site_centers[site_index];
    let traits = star_atmosphere.site_profiles[site_index];
    let jet = star_atmosphere.jets[jet_index];
    let center = normalize(anchor.xyz);
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(center.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(center, reference_axis));
    let side = normalize(cross(center, tangent_a));
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
    let jet_seed = atmosphere_hash(vec3<i32>(i32(jet_index), 43, 71), seed);
    let azimuth = jet.w + jet_seed * 6.28318530718;
    let root_tangent = tangent_a * cos(azimuth) + side * sin(azimuth);
    let root_offset = anchor.w * (0.12 + jet_seed * 0.42);
    let base = normalize(center * cos(root_offset) + root_tangent * sin(root_offset));
    let base_side = normalize(cross(base, root_tangent));
    let base_tangent = normalize(cross(base_side, base));
    let event_progress = jet.y;
    let launch = smoothstep(0.0, 0.28, event_progress);
    let apex_height = (0.055 + jet_seed * 0.15) * jet.z * (0.32 + launch * 0.68);
    let flow = atmosphere_noise(
        vec3<f32>(
            along * 6.0 + jet_seed * 9.0 + star_atmosphere.animation.x * 0.24,
            jet_seed * 13.0 + star_atmosphere.animation.y * 0.21,
            star_atmosphere.animation.z * 0.31 + event_progress * 3.0,
        ),
        seed ^ (jet_index * 0x85ebca6bu),
    ) * 2.0 - 1.0;
    let bend = along * along * (0.025 + 0.055 * jet_seed) * jet.z;
    let lateral = bend + flow * along * (0.004 + 0.008 * jet_seed);
    let curl = sin(along * (3.4 + jet_seed * 2.8) + azimuth + star_atmosphere.animation.x * 0.16)
        * along * (0.006 + 0.012 * jet_seed) * jet.z;
    let point = base * (1.0 + apex_height * along)
        + base_tangent * lateral
        + base_side * curl;
    let previous_t = max(along - 0.008, 0.0);
    let next_t = min(along + 0.008, 1.0);
    let previous = base * (1.0 + apex_height * previous_t)
        + base_tangent * (bend * previous_t + flow * previous_t * 0.004)
        + base_side * sin(previous_t * 4.0 + azimuth) * previous_t * 0.01;
    let next = base * (1.0 + apex_height * next_t)
        + base_tangent * (bend * next_t + flow * next_t * 0.004)
        + base_side * sin(next_t * 4.0 + azimuth) * next_t * 0.01;
    let path_tangent = normalize(next - previous);
    let radial = normalize(point);
    let tube_normal = normalize(radial - path_tangent * dot(radial, path_tangent));
    let tube_binormal = normalize(cross(path_tangent, tube_normal));
    let angle = around * 6.28318530718;
    let normal = tube_normal * cos(angle) + tube_binormal * sin(angle);
    let rise = smoothstep(0.0, 0.12, along);
    let fall = 1.0 - smoothstep(0.76, 1.0, along);
    let roughness = 1.0 + 0.28 * flow
        + 0.12 * sin(around * 12.0 + azimuth + star_atmosphere.animation.y * 0.17);
    let tube_radius = (0.0012 + jet_seed * 0.0012) * (0.42 + rise * 0.72) * fall * roughness;
    return point + normal * tube_radius;
}

fn star_filament_vertex_position(along: f32, around: f32, filament_index: u32) -> vec3<f32> {
    let site_index = filament_index * 2u;
    let anchor = star_atmosphere.site_centers[site_index];
    let traits = star_atmosphere.site_profiles[site_index];
    let region_center = normalize(anchor.xyz);
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(region_center.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(region_center, reference_axis));
    let side = normalize(cross(region_center, tangent_a));
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
    let filament_seed = atmosphere_hash(vec3<i32>(i32(filament_index), 59, 97), seed);
    let azimuth = traits.x + filament_seed * 6.28318530718;
    let offset_direction = tangent_a * cos(azimuth) + side * sin(azimuth);
    let center_offset = anchor.w * (0.72 + filament_seed * 0.42);
    let center = normalize(region_center * cos(center_offset) + offset_direction * sin(center_offset));
    let tangent = normalize(cross(center, offset_direction));
    let cross_axis = normalize(cross(center, tangent));
    let phase = filament_seed * 6.28318530718 + star_atmosphere.animation.x * 0.12;
    let half_span = clamp(max(anchor.w * 2.8, traits.y * 2.7), 0.11, 0.30);
    let angle = (along * 2.0 - 1.0) * half_span;
    let outline_noise = atmosphere_noise(
        vec3<f32>(
            along * 9.0 + filament_seed * 13.0 + star_atmosphere.animation.x * 0.12,
            around * 2.0 + filament_seed * 7.0 + star_atmosphere.animation.y * 0.10,
            star_atmosphere.animation.z * 0.17 + phase,
        ),
        seed ^ (filament_index * 0x9e3779b9u),
    ) * 2.0 - 1.0;
    let slow_drift = atmosphere_noise(
        vec3<f32>(
            along * 3.0 + filament_seed * 5.0 + star_atmosphere.animation.z * 0.08,
            around * 0.8 + star_atmosphere.animation.z * 0.05,
            phase + star_atmosphere.animation.y * 0.07,
        ),
        seed ^ 0x85ebca6bu,
    ) * 2.0 - 1.0;
    let arch = max(sin(along * 3.14159265359), 0.0);
    let irregular_angle = angle + arch * (0.010 * outline_noise + 0.008 * slow_drift);
    let waviness = arch * (0.008 * outline_noise + 0.006 * slow_drift);
    let surface_direction = normalize(
        center * cos(irregular_angle) + tangent * sin(irregular_angle) + cross_axis * waviness,
    );
    let lift = 0.0015 + arch * (0.0025 + 0.0035 * (0.5 + 0.5 * slow_drift));
    let point = surface_direction * (1.0 + lift);
    let path_tangent = normalize(
        -center * sin(irregular_angle) + tangent * cos(irregular_angle)
            + cross_axis * (0.012 * outline_noise),
    );
    let radial = normalize(point);
    let tube_normal = normalize(radial - path_tangent * dot(radial, path_tangent));
    let tube_binormal = normalize(cross(path_tangent, tube_normal));
    let tube_angle = around * 6.28318530718;
    let normal = tube_normal * cos(tube_angle) + tube_binormal * sin(tube_angle);
    let radius_noise = atmosphere_noise(
        vec3<f32>(
            along * 19.0 + filament_seed * 11.0 + star_atmosphere.animation.x * 0.2,
            around * 5.0 + star_atmosphere.animation.x * 0.2,
            star_atmosphere.animation.y * 0.13 + phase,
        ),
        seed ^ 0xc2b2ae35u,
    ) * 2.0 - 1.0;
    let end_taper = 0.48 + 0.52 * sqrt(arch);
    let tube_radius = (0.0007 + 0.0008 * filament_seed)
        * end_taper * (1.0 + 0.48 * radius_noise + 0.28 * outline_noise);
    return point + normal * tube_radius;
}

fn star_streamer_vertex_position(along: f32, across: f32, fan_index: u32) -> vec3<f32> {
    let fan = star_atmosphere.streamers[fan_index];
    let profile = star_atmosphere.streamer_profiles[fan_index];
    let root = normalize(fan.xyz);
    var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
    if abs(root.z) > 0.88 {
        reference_axis = vec3<f32>(1.0, 0.0, 0.0);
    }
    let tangent_a = normalize(cross(root, reference_axis));
    let tangent_b = normalize(cross(root, tangent_a));
    let tangent = tangent_a * cos(profile.x) + tangent_b * sin(profile.x);
    let side = normalize(cross(root, tangent));
    let width_coordinate = across - 0.5;
    let root_offset = width_coordinate * fan.w;
    let root_direction = normalize(root * cos(root_offset) + side * sin(root_offset));
    let fan_seed = star_atmosphere.identity.x ^ (fan_index * 0x9e3779b9u);
    let flow_noise = atmosphere_noise(
        vec3<f32>(
            along * 4.0 + f32(fan_index) * 7.0 + star_atmosphere.corona_motion.x * 0.07,
            across * 3.0 + f32(fan_index) * 2.0 + star_atmosphere.corona_motion.y * 0.05,
            star_atmosphere.corona_motion.z * 0.035 + profile.x,
        ),
        fan_seed,
    );
    let bend = along * along * (0.035 + (flow_noise - 0.5) * 0.06);
    let radial_scale = 1.0 + along * profile.y * (0.92 + flow_noise * 0.16);
    let fan_spread = width_coordinate * profile.z * along * (0.72 + flow_noise * 0.42);
    let point = root_direction * radial_scale + tangent * bend + side * fan_spread;
    let radial_noise = atmosphere_noise(
        vec3<f32>(
            along * 10.0 + f32(fan_index) * 5.0 + star_atmosphere.corona_motion.x * 0.12,
            across * 5.0 + star_atmosphere.corona_motion.y * 0.08,
            star_atmosphere.corona_motion.z * 0.04 + profile.x * 1.7,
        ),
        fan_seed ^ 0x85ebca6bu,
    ) * 2.0 - 1.0;
    return point + side * radial_noise * along * 0.018;
}

fn star_chromosphere_vertex_position(direction: vec3<f32>) -> vec3<f32> {
    var active_region = 0.0;
    for (var site_index = 0u; site_index < 8u; site_index += 1u) {
        let anchor = star_atmosphere.site_centers[site_index];
        let region_radius = max(2.0 * sin(anchor.w * 0.5), 0.008);
        let region_distance = distance(direction, normalize(anchor.xyz));
        let region = (1.0 - smoothstep(region_radius * 0.55, region_radius * 2.3, region_distance))
            * star_atmosphere.site_profiles[site_index].z;
        active_region = max(active_region, region);
    }
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
    let texture = atmosphere_noise(
        direction * 24.0 + vec3<f32>(
            star_atmosphere.animation.x * 0.22,
            star_atmosphere.animation.y * 0.15,
            star_atmosphere.animation.z * 0.08,
        ),
        seed ^ 0x165667b1u,
    );
    let irregular_activity = active_region * smoothstep(0.22, 0.72, texture);
    let displacement = (texture - 0.5) * 0.0014
        + irregular_activity * (0.002 + star_atmosphere.eruption.x * 0.003);
    return direction * (1.006 + displacement);
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    if star_atmosphere.profile.x < 0.5 {
        let direction = normalize(vertex.position);
        vertex.position = star_chromosphere_vertex_position(direction);
        vertex.normal = direction;
        vertex.uv = direction.xy;
        vertex.uv_b = vec2<f32>(direction.z, 0.0);
    } else if star_atmosphere.profile.x > 2.5 {
        let fan_index = u32(clamp(floor(vertex.uv_b.x + 0.5), 0.0, 2.0));
        vertex.position = star_streamer_vertex_position(vertex.uv.x, vertex.uv.y, fan_index);
        vertex.normal = normalize(vertex.position);
        vertex.uv_b = vec2<f32>(
            f32(fan_index) + clamp(length(vertex.position) - 1.0, 0.0, 0.999),
            3.0,
        );
    } else if star_atmosphere.profile.x > 1.5 {
        let filament_index = u32(clamp(floor(vertex.uv_b.x + 0.5), 0.0, 3.0));
        vertex.position = star_filament_vertex_position(vertex.uv.x, vertex.uv.y, filament_index);
        vertex.normal = normalize(vertex.position);
        vertex.uv_b = vec2<f32>(
            f32(filament_index) + clamp(length(vertex.position) - 1.0, 0.0, 0.999),
            2.0,
        );
    } else {
        let strand_index = u32(floor(vertex.uv_b.x + 0.5));
        if vertex.uv_b.y > 0.5 {
            let jet_index = u32(clamp(f32(strand_index), 0.0, 2.0));
            vertex.position = star_jet_vertex_position(vertex.uv.x, vertex.uv.y, jet_index);
        } else {
            let loop_index = u32(clamp(f32(strand_index), 0.0, 7.0));
            vertex.position = star_loop_vertex_position(vertex.uv.x, vertex.uv.y, loop_index);
        }
        vertex.normal = normalize(vertex.position);
    }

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
    if star_atmosphere.profile.x < 0.5 {
        let direction = normalize(vec3<f32>(in.uv, in.uv_b.x));
        let view_cosine = clamp(abs(dot(normalize(pbr_input.N), normalize(pbr_input.V))), 0.0, 1.0);
        let limb_glow = pow(1.0 - view_cosine, 1.35);
        let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
        let texture = atmosphere_noise(
            direction * 30.0 + vec3<f32>(
                star_atmosphere.animation.x * 0.22,
                star_atmosphere.animation.y * 0.15,
                star_atmosphere.animation.z * 0.08,
            ),
            seed ^ 0x85ebca6bu,
        );
        let broken_network = smoothstep(0.28, 0.78, texture);
        let quiet_network = 0.012 + texture * 0.016 + broken_network * 0.008;
        var coronal_hole_mask = 0.0;
        for (var hole_index = 0u; hole_index < 2u; hole_index += 1u) {
            let hole = star_atmosphere.coronal_holes[hole_index];
            let hole_profile = star_atmosphere.coronal_hole_profiles[hole_index];
            let chord_distance = distance(direction, normalize(hole.xyz));
            let edge_noise = atmosphere_noise(
                direction * 13.0 + vec3<f32>(
                    star_atmosphere.corona_motion.x * 0.025,
                    star_atmosphere.corona_motion.y * 0.018,
                    star_atmosphere.corona_motion.z * 0.012,
                ),
                seed ^ (hole_index * 0x9e3779b9u),
            );
            let irregular_radius = 2.0 * sin(hole.w * 0.5)
                * (0.90 + (edge_noise - 0.5) * 0.24);
            let hole_shape = 1.0
                - smoothstep(irregular_radius * 0.72, irregular_radius * 1.12, chord_distance);
            coronal_hole_mask = max(coronal_hole_mask, hole_shape * hole_profile.x);
        }
        var activity_glow = 0.0;
        for (var site_index = 0u; site_index < 8u; site_index += 1u) {
            let anchor = star_atmosphere.site_centers[site_index];
            let region_radius = max(2.0 * sin(anchor.w * 0.5), 0.008);
            let region_distance = distance(direction, normalize(anchor.xyz));
            let active_region = 1.0
                - smoothstep(region_radius * 0.6, region_radius * 2.5, region_distance);
            let local_glow = active_region * star_atmosphere.site_profiles[site_index].z
                * (0.35 + broken_network * 0.65);
            activity_glow = max(activity_glow, local_glow);
        }
        let alpha = star_atmosphere.profile.y * star_atmosphere.profile.w
            * (quiet_network + activity_glow * 0.09
                + limb_glow * (0.08 + texture * 0.13))
            * (1.0 - coronal_hole_mask * 0.78);
        let chromosphere_color = color * vec3<f32>(1.28, 0.58, 0.30);
        let glow_contribution = clamp(alpha, 0.0, 0.30);
        pbr_input.material.base_color = vec4<f32>(chromosphere_color * glow_contribution, glow_contribution);
        var out: FragmentOutput;
        out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
        return out;
    }
    if star_atmosphere.profile.x > 2.5 {
        let fan_index = u32(clamp(floor(in.uv_b.x), 0.0, 2.0));
        let fan_profile = star_atmosphere.streamer_profiles[fan_index];
        let fan_radius = 1.0 + fract(in.uv_b.x);
        let view_cosine = clamp(abs(dot(normalize(pbr_input.N), normalize(pbr_input.V))), 0.0, 1.0);
        let projected_radius = fan_radius * sqrt(max(1.0 - view_cosine * view_cosine, 0.0));
        let off_limb_weight = smoothstep(0.985, 1.075, projected_radius);
        let fan_seed = star_atmosphere.identity.x ^ (fan_index * 0x27d4eb2du);
        let fan_noise = atmosphere_noise(
            vec3<f32>(
                in.uv.x * 5.0 + f32(fan_index) * 7.0 + star_atmosphere.corona_motion.x * 0.06,
                in.uv.y * 5.0 + f32(fan_index) * 3.0 + star_atmosphere.corona_motion.y * 0.04,
                star_atmosphere.corona_motion.z * 0.035 + fan_profile.x,
            ),
            fan_seed,
        );
        let streamer_flow = atmosphere_noise(
            vec3<f32>(
                in.uv.x * 2.0 + f32(fan_index) * 4.0 + star_atmosphere.corona_motion.y * 0.025,
                in.uv.y * 2.0 + star_atmosphere.corona_motion.z * 0.018,
                star_atmosphere.corona_motion.x * 0.035 + fan_profile.x * 0.5,
            ),
            fan_seed ^ 0x85ebca6bu,
        );
        let edge_distance = min(in.uv.y, 1.0 - in.uv.y);
        let soft_edge = smoothstep(0.0, 0.11, edge_distance);
        let long_fade = smoothstep(0.0, 0.07, in.uv.x)
            * (1.0 - smoothstep(0.86, 1.0, in.uv.x));
        let broken_density = smoothstep(0.28, 0.82, fan_noise * 0.68 + streamer_flow * 0.32);
        let streamer_lanes = 0.30 + 0.70 * pow(
            max(0.0, 0.5 + 0.5 * sin(in.uv.y * 18.0 + streamer_flow * 3.0 + fan_profile.x)),
            1.8,
        );
        let disk_transmission = mix(0.17, 0.92, off_limb_weight);
        let alpha = star_atmosphere.profile.y * star_atmosphere.profile.w
            * fan_profile.w * disk_transmission * soft_edge * long_fade
            * (0.03 + broken_density * 0.20) * streamer_lanes;
        color *= vec3<f32>(1.02, 0.83 + streamer_flow * 0.06, 0.65)
            * (0.32 + broken_density * 0.38 + off_limb_weight * 0.12);
        let glow_contribution = clamp(alpha, 0.0, 0.16);
        pbr_input.material.base_color = vec4<f32>(color * glow_contribution, glow_contribution);
        var out: FragmentOutput;
        out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
        return out;
    }
    if star_atmosphere.profile.x > 1.5 {
        let filament_index = u32(clamp(floor(in.uv_b.x), 0.0, 3.0));
        let site_index = filament_index * 2u;
        let traits = star_atmosphere.site_profiles[site_index];
        let strand_radius = 1.0 + fract(in.uv_b.x);
        let view_cosine = clamp(abs(dot(normalize(pbr_input.N), normalize(pbr_input.V))), 0.0, 1.0);
        let projected_radius = strand_radius * sqrt(max(1.0 - view_cosine * view_cosine, 0.0));
        let limb_emission = smoothstep(0.984, 1.024, projected_radius);
        let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
        let strand_noise = atmosphere_noise(
            vec3<f32>(
                in.uv.x * 24.0 + f32(filament_index) * 7.0 + star_atmosphere.animation.x * 0.18,
                in.uv.y * 4.0 + f32(filament_index) * 3.0 + star_atmosphere.animation.y * 0.12,
                star_atmosphere.animation.z * 0.13 + f32(filament_index) * 2.1,
            ),
            seed ^ (filament_index * 0x27d4eb2du),
        );
        let filament_flow = atmosphere_noise(
            vec3<f32>(
                in.uv.x * 6.0 + f32(filament_index) * 5.0 + star_atmosphere.animation.y * 0.16,
                in.uv.y * 1.7 + star_atmosphere.animation.z * 0.08,
                star_atmosphere.animation.x * 0.09 + f32(filament_index),
            ),
            seed ^ 0x165667b1u,
        );
        let thread_density = smoothstep(0.27, 0.84, strand_noise * 0.72 + filament_flow * 0.28);
        let ragged_cross_section = 0.08 + 0.92 * pow(
            max(0.0, 0.5 + 0.5 * cos(in.uv.y * 6.28318530718 + filament_flow * 2.1)),
            1.8,
        );
        let root_fade = 0.48 + 0.52 * smoothstep(0.0, 0.10, in.uv.x)
            * (1.0 - smoothstep(0.88, 1.0, in.uv.x));
        let view_treatment = mix(
            0.06 + thread_density * 0.34,
            0.04 + thread_density * 0.32,
            limb_emission,
        );
        let alpha = star_atmosphere.profile.y * star_atmosphere.profile.w
            * traits.z * view_treatment * ragged_cross_section * root_fade;
        let disk_absorption_color = star_atmosphere.color.rgb * vec3<f32>(0.34, 0.19, 0.12);
        let off_limb_color = star_atmosphere.color.rgb
            * vec3<f32>(1.04, 0.62 + filament_flow * 0.08, 0.42)
            * (0.42 + thread_density * 0.34);
        color = mix(disk_absorption_color, off_limb_color, limb_emission);
        pbr_input.material.base_color = vec4<f32>(color, clamp(alpha, 0.0, 0.82));
        var out: FragmentOutput;
        out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
        return out;
    }
    if in.uv_b.y > 0.5 {
        let jet_index = u32(clamp(floor(in.uv_b.x + 0.5), 0.0, 2.0));
        let jet = star_atmosphere.jets[jet_index];
        let along_jet = in.uv.x;
        let strand_seed = star_atmosphere.identity.x
            ^ star_atmosphere.identity.y
            ^ (jet_index * 0x27d4eb2du);
        let jet_plasma = atmosphere_noise(
            vec3<f32>(
                along_jet * 19.0 + star_atmosphere.animation.x * 0.21 + jet.w,
                in.uv.y * 3.2 + star_atmosphere.animation.y * 0.24,
                star_atmosphere.animation.z * 0.34 + jet.y * 2.0,
            ),
            strand_seed,
        );
        let jet_flow = atmosphere_noise(
            vec3<f32>(
                along_jet * 7.0 + jet.w + star_atmosphere.animation.y * 0.16,
                in.uv.y * 1.6 + star_atmosphere.animation.z * 0.2,
                star_atmosphere.animation.x * 0.25 + jet.y,
            ),
            strand_seed ^ 0x165667b1u,
        );
        let luminous_spine = smoothstep(0.53, 0.91, jet_plasma * 0.68 + jet_flow * 0.32);
        let cross_section = 0.48 + 0.52 * pow(
            max(0.0, 0.5 + 0.5 * cos(in.uv.y * 6.28318530718 + jet.w)),
            2.0,
        );
        let tail_fade = 1.0 - smoothstep(0.82, 1.0, along_jet);
        let alpha = star_atmosphere.profile.y * star_atmosphere.profile.w * jet.x
            * (0.12 + jet_plasma * 0.42 + luminous_spine * 0.54)
            * cross_section * tail_fade;
        color *= vec3<f32>(1.34, 0.74, 0.42) * (0.72 + jet_flow * 0.42 + luminous_spine * 0.48);
        let glow_contribution = clamp(alpha, 0.0, 0.30);
        pbr_input.material.base_color = vec4<f32>(color * glow_contribution, glow_contribution);
        var out: FragmentOutput;
        out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
        return out;
    }

    let loop_index = u32(clamp(floor(in.uv_b.x + 0.5), 0.0, 7.0));
    let site_index = loop_index;
    let along = in.uv.x;
    let traits = star_atmosphere.site_profiles[site_index];
    let footpoint_fade = smoothstep(0.0, 0.08, along)
        * (1.0 - smoothstep(0.91, 1.0, along));
    let seed = star_atmosphere.identity.x ^ star_atmosphere.identity.y ^ star_atmosphere.identity.z;
    let plasma_noise = atmosphere_noise(
        vec3<f32>(
            along * 14.0 + f32(loop_index) * 3.0 + star_atmosphere.animation.x * 0.18,
            in.uv.y * 5.0 + star_atmosphere.animation.x * 0.18,
            star_atmosphere.animation.y * 0.3 + star_atmosphere.animation.z * 0.2,
        ),
        seed ^ (loop_index * 0x27d4eb2du),
    );
    let plasma_flow = atmosphere_noise(
        vec3<f32>(
            along * 5.0 + f32(loop_index) * 7.0 + star_atmosphere.animation.y * 0.28,
            in.uv.y * 2.0 + star_atmosphere.animation.y * 0.28,
            star_atmosphere.animation.z * 0.4 + star_atmosphere.animation.x * 0.2,
        ),
        seed ^ 0x165667b1u,
    );
    let plasma_density = smoothstep(0.16, 0.84, plasma_noise * 0.58 + plasma_flow * 0.42);
    let hot_ridge = smoothstep(0.54, 0.90, plasma_noise);
    let pulse = 0.82 + 0.10 * star_atmosphere.animation.x + 0.04 * star_atmosphere.animation.y
        + 0.16 * (plasma_noise - 0.5);
    let view_edge = 0.70 + 0.30 * abs(dot(normalize(pbr_input.N), normalize(pbr_input.V)));
    let eruption_strand = select(0.0, 1.0, loop_index == 0u);
    let eruption_glow = star_atmosphere.eruption.x * eruption_strand;
    let alpha = star_atmosphere.profile.y * star_atmosphere.profile.w * footpoint_fade
        * pulse * view_edge * traits.z * (0.18 + plasma_density * 0.95)
        * (1.0 + eruption_glow * 0.85);
    color *= mix(0.62, 1.48, hot_ridge) * (1.1 + pulse * 0.30 + eruption_glow * 0.65);

    let glow_contribution = clamp(alpha, 0.0, 0.28);
    pbr_input.material.base_color = vec4<f32>(color * glow_contribution, glow_contribution);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
