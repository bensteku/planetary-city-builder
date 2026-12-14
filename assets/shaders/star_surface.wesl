import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};
struct StarSurfaceUniform {
    color: vec4<f32>,
    animation: vec4<f32>,
    surface: vec4<f32>,
    lod: vec4<f32>,
    identity: vec4<u32>,
    active_centers: array<vec4<f32>, 5>,
    active_profiles: array<vec4<f32>, 5>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> star_surface: StarSurfaceUniform;

fn star_hash(point: vec3<i32>, seed: u32) -> f32 {
    var value = bitcast<u32>(point.x) * 0x8da6b343u;
    value = value ^ (bitcast<u32>(point.y) * 0xd8163841u);
    value = value ^ (bitcast<u32>(point.z) * 0xcb1ab31fu);
    value = value ^ (seed * 0x9e3779b9u);
    value = (value ^ (value >> 16u)) * 0x7feb352du;
    value = (value ^ (value >> 15u)) * 0x846ca68bu;
    value = value ^ (value >> 16u);
    return f32(value & 0x00ffffffu) * (1.0 / 16777215.0);
}

fn star_noise(point: vec3<f32>, seed: u32) -> f32 {
    let cell = vec3<i32>(floor(point));
    let fraction = fract(point);
    let blend = fraction * fraction * (vec3<f32>(3.0) - 2.0 * fraction);
    let x00 = mix(
        star_hash(cell, seed),
        star_hash(cell + vec3<i32>(1, 0, 0), seed),
        blend.x,
    );
    let x10 = mix(
        star_hash(cell + vec3<i32>(0, 1, 0), seed),
        star_hash(cell + vec3<i32>(1, 1, 0), seed),
        blend.x,
    );
    let x01 = mix(
        star_hash(cell + vec3<i32>(0, 0, 1), seed),
        star_hash(cell + vec3<i32>(1, 0, 1), seed),
        blend.x,
    );
    let x11 = mix(
        star_hash(cell + vec3<i32>(0, 1, 1), seed),
        star_hash(cell + vec3<i32>(1, 1, 1), seed),
        blend.x,
    );
    return mix(mix(x00, x10, blend.y), mix(x01, x11, blend.y), blend.z);
}

fn star_displaced_position(direction: vec3<f32>) -> vec3<f32> {
    let phase = star_surface.animation.x;
    let flow_offset = vec3<f32>(phase, phase * 0.73, phase * -0.41);
    let broad = star_noise(direction * 5.2 + flow_offset, (star_surface.identity.x ^ star_surface.identity.y));
    let macro_field = star_noise(
        direction * 2.4 + flow_offset.zxy + vec3<f32>(13.1, -7.7, 4.3),
        (star_surface.identity.x ^ star_surface.identity.y) ^ 0xa511e9b3u,
    );
    let height = ((broad - 0.5) * 0.72 + (macro_field - 0.5) * 0.28) * star_surface.surface.x;
    return direction * (1.0 + height);
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    let body_local_direction = normalize(vertex.position);
    let parent_a_raw = vertex.color.xyz * 2.0 - vec3<f32>(1.0);
    let parent_b_raw = vec3<f32>(
        vertex.uv * 2.0 - vec2<f32>(1.0),
        vertex.uv_b.x * 2.0 - 1.0,
    );
    let parent_a = normalize(parent_a_raw);
    let parent_b = normalize(parent_b_raw);
    let parent_delta = parent_a_raw - parent_b_raw;
    let morph = star_surface.lod.x;

    if dot(parent_delta, parent_delta) < 0.00000001 {
        vertex.position = star_displaced_position(parent_a);
        vertex.normal = parent_a;
    } else if morph < 0.9999 {
        let parent_position_a = star_displaced_position(parent_a);
        var parent_position_b = parent_position_a;
        if distance(parent_a, parent_b) > 0.000001 {
            parent_position_b = star_displaced_position(parent_b);
        }
        let parent_position = (parent_position_a + parent_position_b) * 0.5;
        let fine_position = star_displaced_position(body_local_direction);
        vertex.position = mix(parent_position, fine_position, clamp(morph, 0.0, 1.0));
        vertex.normal = normalize(mix(normalize(parent_a + parent_b), body_local_direction, morph));
    } else {
        vertex.position = star_displaced_position(body_local_direction);
        vertex.normal = body_local_direction;
    }

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.position = position_world_to_clip(out.world_position.xyz);
@if(PREPASS_PIPELINE) {
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
        out.unclipped_depth = out.position.z;
        out.position.z = min(out.position.z, 1.0);
    }
}
@if(PREPASS_PIPELINE) {
    @if(NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
        out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
    }
} @else {
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_index);
}
@if(VERTEX_UVS_A)
    out.uv = body_local_direction.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(body_local_direction.z, 0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

fn star_filter_visibility(coordinate: vec3<f32>) -> f32 {
    let footprint = max(length(dpdx(coordinate)), length(dpdy(coordinate)));
    return 1.0 - smoothstep(0.45, 1.5, footprint);
}

fn star_surface_color(direction: vec3<f32>, normal: vec3<f32>, view_direction: vec3<f32>) -> vec3<f32> {
    let seed = star_surface.identity.x ^ star_surface.identity.y;
    let broad_warp = vec3<f32>(
        star_noise(direction * 3.2 + vec3<f32>(star_surface.animation.x, 3.1, -8.7), seed),
        star_noise(direction * 3.2 + vec3<f32>(-4.3, star_surface.animation.x, 12.2), seed ^ 0x6d2b79f5u),
        star_noise(direction * 3.2 + vec3<f32>(9.2, -15.4, star_surface.animation.x), seed ^ 0x1b56c4e9u),
    ) * 2.0 - vec3<f32>(1.0);
    let broad_coordinate = direction * 6.5 + broad_warp * 1.35
        + vec3<f32>(star_surface.animation.x, -star_surface.animation.x * 0.6, star_surface.animation.x * 0.35);
    let broad_field = star_noise(broad_coordinate, seed ^ 0x27d4eb2du);

    let medium_coordinate = direction * 19.0 + broad_warp * 0.9
        + vec3<f32>(star_surface.animation.y * 0.55, star_surface.animation.y * -0.8, star_surface.animation.y);
    let medium_field = star_noise(medium_coordinate, seed ^ 0x165667b1u);

    let granule_coordinate = direction * 48.0 + broad_warp * 1.7
        + vec3<f32>(star_surface.animation.z, star_surface.animation.z * -0.7, star_surface.animation.z * 0.43);
    let granule_field = star_noise(granule_coordinate, seed ^ 0xd3a2646cu);
    let granule_visibility = star_filter_visibility(granule_coordinate);

    var brightness = 1.0
        + (broad_field - 0.5) * 0.48
        + (medium_field - 0.5) * 0.36
        + (granule_field - 0.5) * 0.72 * granule_visibility;
    var plage = 0.0;
    var spot_shadow = 0.0;
    for (var index = 0u; index < 5u; index += 1u) {
        let active_region = star_surface.active_centers[index];
        let profile = star_surface.active_profiles[index];
        let chord_distance = distance(direction, active_region.xyz);
        let chord_radius = 2.0 * sin(active_region.w * 0.5);
        if chord_radius > 0.0 {
            let core = 1.0 - smoothstep(chord_radius * 0.42, chord_radius * 1.18, chord_distance);
            let halo = smoothstep(chord_radius * 1.12, chord_radius * 1.65, chord_distance)
                * (1.0 - smoothstep(chord_radius * 1.65, chord_radius * 3.1, chord_distance));
            let activity = 0.72 + 0.28 * sin(profile.w + star_surface.animation.w);
            spot_shadow = max(spot_shadow, core * profile.x * activity);
            plage = max(plage, halo * profile.x * 0.5 * activity);
        }
    }
    brightness = clamp(brightness + plage - spot_shadow * 1.35, 0.28, 1.8);

    let view_cosine = clamp(dot(normalize(normal), normalize(view_direction)), 0.0, 1.0);
    let limb_darkening = 0.20 + 0.80 * pow(view_cosine, 0.42);
    let temperature_tint = vec3<f32>(1.0, 1.0, 1.0);
    let photosphere = star_surface.color.rgb * temperature_tint * brightness * limb_darkening;
    return photosphere * 1.9;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let alpha_accepted_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let direction = normalize(vec3<f32>(in.uv, in.uv_b.x));
    let photosphere_color = star_surface_color(direction, pbr_input.N, pbr_input.V);
    pbr_input.material.base_color = vec4<f32>(photosphere_color, alpha_accepted_color.a);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = main_pass_post_lighting_processing(
        pbr_input,
        pbr_input.material.base_color,
    );
}
    return out;
}