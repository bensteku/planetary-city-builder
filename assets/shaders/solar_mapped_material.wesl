import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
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
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};
struct SolarMappedLighting {
    position_transform: vec4<f32>,
    local_from_world: vec4<f32>,
    surface: vec4<f32>,
    noise_offset: vec4<f32>,
    illumination: vec4<f32>,
    accent_color: vec4<f32>,
    storm_colors: array<vec4<f32>, 8>,
    relief: vec4<f32>,
    gas: vec4<f32>,
    features: array<vec4<f32>, 32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> solar_mapped_lighting: SolarMappedLighting;

fn rotate_by_quaternion(vector: vec3<f32>, quaternion: vec4<f32>) -> vec3<f32> {
    let axis = quaternion.xyz;
    return vector + 2.0 * cross(axis, cross(axis, vector) + quaternion.w * vector);
}

fn hash_lattice(point: vec3<i32>) -> f32 {
    var value = bitcast<u32>(point.x) * 374761393u
        + bitcast<u32>(point.y) * 668265263u
        + bitcast<u32>(point.z) * 2246822519u;
    value = (value ^ (value >> 13u)) * 1274126177u;
    value = value ^ (value >> 16u);
    return f32(value & 16777215u) / 16777215.0;
}

fn value_noise(point: vec3<f32>) -> f32 {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * (vec3<f32>(3.0) - 2.0 * fraction);
    let one = vec3<i32>(1, 0, 0);
    let x00 = mix(hash_lattice(lattice), hash_lattice(lattice + one), fade.x);
    let x10 = mix(
        hash_lattice(lattice + vec3<i32>(0, 1, 0)),
        hash_lattice(lattice + vec3<i32>(1, 1, 0)),
        fade.x
    );
    let x01 = mix(
        hash_lattice(lattice + vec3<i32>(0, 0, 1)),
        hash_lattice(lattice + vec3<i32>(1, 0, 1)),
        fade.x
    );
    let x11 = mix(
        hash_lattice(lattice + vec3<i32>(0, 1, 1)),
        hash_lattice(lattice + vec3<i32>(1, 1, 1)),
        fade.x
    );
    return mix(mix(x00, x10, fade.y), mix(x01, x11, fade.y), fade.z);
}

fn value_noise_with_gradient(point: vec3<f32>) -> vec4<f32> {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * (vec3<f32>(3.0) - 2.0 * fraction);
    let fade_derivative = 6.0 * fraction * (vec3<f32>(1.0) - fraction);
    let x_step = vec3<i32>(1, 0, 0);
    let y_step = vec3<i32>(0, 1, 0);
    let z_step = vec3<i32>(0, 0, 1);

    let c000 = hash_lattice(lattice);
    let c100 = hash_lattice(lattice + x_step);
    let c010 = hash_lattice(lattice + y_step);
    let c110 = hash_lattice(lattice + x_step + y_step);
    let c001 = hash_lattice(lattice + z_step);
    let c101 = hash_lattice(lattice + x_step + z_step);
    let c011 = hash_lattice(lattice + y_step + z_step);
    let c111 = hash_lattice(lattice + x_step + y_step + z_step);

    let x00 = mix(c000, c100, fade.x);
    let x10 = mix(c010, c110, fade.x);
    let x01 = mix(c001, c101, fade.x);
    let x11 = mix(c011, c111, fade.x);
    let dx00 = (c100 - c000) * fade_derivative.x;
    let dx10 = (c110 - c010) * fade_derivative.x;
    let dx01 = (c101 - c001) * fade_derivative.x;
    let dx11 = (c111 - c011) * fade_derivative.x;
    let value0 = mix(x00, x10, fade.y);
    let value1 = mix(x01, x11, fade.y);
    let dx0 = mix(dx00, dx10, fade.y);
    let dx1 = mix(dx01, dx11, fade.y);
    let dy0 = (x10 - x00) * fade_derivative.y;
    let dy1 = (x11 - x01) * fade_derivative.y;

    return vec4<f32>(
        mix(value0, value1, fade.z),
        mix(dx0, dx1, fade.z),
        mix(dy0, dy1, fade.z),
        (value1 - value0) * fade_derivative.z
    );
}

fn smoothstep_derivative(edge0: f32, edge1: f32, value: f32) -> f32 {
    if value <= edge0 || value >= edge1 {
        return 0.0;
    }
    let t = clamp((value - edge0) / (edge1 - edge0), 0.0, 1.0);
    return 6.0 * t * (1.0 - t) / (edge1 - edge0);
}

fn crater_height_and_radial_derivative(distance: f32, radius: f32, depth: f32) -> vec2<f32> {
    let basin_edge = radius * 0.78;
    let basin = 1.0 - smoothstep(radius * 0.18, basin_edge, distance);
    let basin_derivative = smoothstep_derivative(radius * 0.18, basin_edge, distance);

    let rim_in = smoothstep(radius * 0.76, radius * 0.91, distance);
    let rim_out = 1.0 - smoothstep(radius * 0.91, radius * 1.13, distance);
    let rim_in_derivative = smoothstep_derivative(radius * 0.76, radius * 0.91, distance);
    let rim_out_derivative = -smoothstep_derivative(radius * 0.91, radius * 1.13, distance);
    let rim = rim_in * rim_out;
    let rim_derivative = rim_in_derivative * rim_out + rim_in * rim_out_derivative;
    let rim_height = depth * 0.38;

    return vec2<f32>(
        -depth * basin + rim_height * rim,
        depth * basin_derivative + rim_height * rim_derivative
    );
}

// TEMPORARY M1 PROTOTYPE: this displaces only the render proxy. It is not authoritative
// geography or collision data; M3 terrain is expected to replace this visual relief.
fn rocky_surface_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let terrain = solar_mapped_lighting.relief;
    let broad_noise = value_noise_with_gradient(direction * 5.0 + offset);
    let detail_noise = value_noise_with_gradient(direction * 13.0 + offset * 1.73);
    var height = (broad_noise.x - 0.5) * terrain.y * terrain.x
        + (detail_noise.x - 0.5) * terrain.z * terrain.x;
    var gradient = broad_noise.yzw * (5.0 * terrain.y * terrain.x)
        + detail_noise.yzw * (13.0 * terrain.z * terrain.x);

    let crater_strength = solar_mapped_lighting.surface.z;
    for (var crater_index = 0u; crater_index < 32u; crater_index = crater_index + 1u) {
        let crater = solar_mapped_lighting.features[crater_index];
        if crater.w > 0.0 {
            let difference = direction - crater.xyz;
            let distance = sqrt(max(dot(difference, difference), 0.000001));
            if distance < crater.w * 1.13 {
                let depth = crater.w * terrain.w * crater_strength * terrain.x;
                let profile = crater_height_and_radial_derivative(distance, crater.w, depth);
                height = height + profile.x;
                gradient = gradient + difference / distance * profile.y;
            }
        }
    }

    return vec4<f32>(height, gradient);
}

// Gas-giant relief is a render-only cloud-top envelope for close-up shading. It does
// not represent a solid surface, collision boundary, or simulated atmospheric volume.
fn gas_cloud_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let gas = solar_mapped_lighting.gas;
    let relief = gas.z;
    let broad_noise = value_noise_with_gradient(direction * 5.0 + offset);
    let detail_noise = value_noise_with_gradient(direction * 13.0 + offset * 1.73);
    let turbulence = gas.y;
    let phase = direction.z * gas.x + (broad_noise.x - 0.5) * turbulence * 8.0;
    let phase_gradient = vec3<f32>(0.0, 0.0, gas.x)
        + broad_noise.yzw * (5.0 * turbulence * 8.0);
    let height = (sin(phase) * 0.28
        + (broad_noise.x - 0.5) * 0.38
        + (detail_noise.x - 0.5) * 0.34) * relief;
    let gradient = (cos(phase) * phase_gradient * 0.28
        + broad_noise.yzw * (5.0 * 0.38)
        + detail_noise.yzw * (13.0 * 0.34)) * relief;
    return vec4<f32>(height, gradient);
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);

    let surface_kind = solar_mapped_lighting.surface.x;
    if surface_kind > 1.5 && surface_kind < 2.5 {
        let direction = normalize(vertex.position);
        let height_gradient = gas_cloud_height_and_gradient(direction);
        let tangent_gradient = height_gradient.yzw - direction * dot(direction, height_gradient.yzw);
        vertex.position = direction * (length(vertex.position) + height_gradient.x);
        vertex.normal = normalize(direction - tangent_gradient);
    } else if (surface_kind > 0.5 && surface_kind < 1.5) || surface_kind > 2.5 {
        let direction = normalize(vertex.position);
        let height_gradient = rocky_surface_height_and_gradient(direction);
        let tangent_gradient = height_gradient.yzw - direction * dot(direction, height_gradient.yzw);
        vertex.position = direction * (length(vertex.position) + height_gradient.x);
        vertex.normal = normalize(direction - tangent_gradient);
    }

    let world_from_local = mesh_functions::get_world_from_local(vertex_index);
    var out: VertexOutput;
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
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
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
    return out;
}

fn procedural_surface_color(base_color: vec4<f32>, world_normal: vec3<f32>) -> vec4<f32> {
    let surface_kind = solar_mapped_lighting.surface.x;
    if surface_kind < 0.5 {
        return base_color;
    }

    let local_direction = normalize(rotate_by_quaternion(
        normalize(world_normal),
        solar_mapped_lighting.local_from_world
    ));
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let noise_strength = solar_mapped_lighting.surface.w;
    let crater_strength = solar_mapped_lighting.surface.z;
    let accent = solar_mapped_lighting.accent_color.rgb;
    var color = base_color.rgb;

    if surface_kind > 1.5 && surface_kind < 2.5 {
        // Spin is local +Z. Longitude/latitude noise has low frequency along the
        // east-west flow and high frequency across it, so cloud filaments follow rotation.
        let turbulence = solar_mapped_lighting.gas.y;
        let band_contrast = solar_mapped_lighting.surface.y;
        let band_activity = 1.0 - smoothstep(0.82, 0.985, abs(local_direction.z));
        let latitude = asin(clamp(local_direction.z, -1.0, 1.0));
        let horizontal_length = max(length(local_direction.xy), 0.001);
        let longitude_direction = local_direction.xy / horizontal_length;
        let cloud_noise = value_noise(vec3<f32>(
            longitude_direction.x * 1.5,
            longitude_direction.y * 1.5,
            latitude * 11.0
        ) + offset);
        let detail_noise = value_noise(vec3<f32>(
            longitude_direction.x * 5.0,
            longitude_direction.y * 5.0,
            latitude * 42.0
        ) + offset * 1.73);
        let filament_noise = value_noise(vec3<f32>(
            longitude_direction.x * 14.0,
            longitude_direction.y * 14.0,
            latitude * 108.0
        ) + offset * 2.31);
        let micro_noise = value_noise(vec3<f32>(
            longitude_direction.x * 32.0,
            longitude_direction.y * 32.0,
            latitude * 245.0
        ) + offset * 2.79);

        // Vortices perturb band phase and cloud detail before coloring. They are
        // embedded in the zonal flow rather than painted as separate oval decals.
        var storm_phase_warp = 0.0;
        var storm_activity = 0.0;
        var storm_flow = 0.0;
        var storm_color_sum = vec3<f32>(0.0);
        var storm_color_weight = 0.0;
        for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
            if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
                let storm = solar_mapped_lighting.features[storm_index];
                var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
                if abs(storm.z) > 0.90 {
                    reference_axis = vec3<f32>(1.0, 0.0, 0.0);
                }
                let east = normalize(cross(reference_axis, storm.xyz));
                let north = normalize(cross(storm.xyz, east));
                let difference = local_direction - storm.xyz;
                let tangent_x = dot(difference, east);
                let tangent_y = dot(difference, north);
                let vortex_radius = length(vec2<f32>(
                    tangent_x / (storm.w * 1.45),
                    tangent_y / (storm.w * 0.72)
                ));
                if vortex_radius < 1.8 {
                    let influence = 1.0 - smoothstep(0.30, 1.8, vortex_radius);
                    let vortex_angle = atan2(tangent_y, tangent_x);
                    let dominant_storm = select(0.48, 1.0, storm_index == 0u);
                    let flow_phase = vortex_angle * 2.0 - vortex_radius * 5.0
                        + (cloud_noise - 0.5) * 1.6
                        + (filament_noise - 0.5) * 0.8
                        + (micro_noise - 0.5) * 0.24;
                    let flow_wave = sin(flow_phase);
                    storm_phase_warp = storm_phase_warp
                        + influence * dominant_storm * flow_wave * 0.78;
                    storm_activity = max(storm_activity, influence * dominant_storm);
                    storm_flow = max(
                        storm_flow,
                        influence * dominant_storm * (0.5 + 0.5 * sin(flow_phase * 1.7 + detail_noise))
                    );
                    let color_flow = 0.40 + 0.60 * smoothstep(-0.45, 0.85, flow_wave);
                    let color_weight = influence * dominant_storm * color_flow;
                    storm_color_sum = storm_color_sum
                        + solar_mapped_lighting.storm_colors[storm_index].rgb * color_weight;
                    storm_color_weight = storm_color_weight + color_weight;
                }
            }
        }

        let band_phase = latitude * solar_mapped_lighting.gas.x + 1.5707963
            + (cloud_noise - 0.5) * turbulence * 0.42
            + (detail_noise - 0.5) * turbulence * 0.20
            + (filament_noise - 0.5) * turbulence * 0.10
            + (micro_noise - 0.5) * turbulence * 0.045
            + clamp(storm_phase_warp * solar_mapped_lighting.gas.w, -1.2, 1.2);
        let band_wave = sin(band_phase);
        let band_mask = smoothstep(
            -0.32,
            0.32,
            band_wave
                + (detail_noise - 0.5) * turbulence * 0.30
                + (filament_noise - 0.5) * turbulence * 0.34
                + (micro_noise - 0.5) * turbulence * 0.12
        );
        let belt_color = color * (1.0 - band_contrast * 0.92);
        let cloud_color = mix(
            color,
            accent,
            0.42 + band_contrast * 0.62 + (cloud_noise - 0.5) * 0.10
        );
        let cloud_cells = smoothstep(
            0.50,
            0.78,
            filament_noise + detail_noise * 0.16 + cloud_noise * 0.08
                + micro_noise * 0.06 + storm_flow * 0.12
        );
        let broken_belts = mix(belt_color, cloud_color, band_mask);
        let mottling = 1.0
            + ((cloud_noise - 0.5) * 0.20
                + (detail_noise - 0.5) * 0.32
                + (filament_noise - 0.5) * 0.30
                + (micro_noise - 0.5) * 0.14) * turbulence
            + storm_activity * (storm_flow - 0.5) * turbulence * 0.12;
        let edge_activity = 1.0 - smoothstep(0.10, 0.62, abs(band_wave));
        let eddy_mix = clamp(
            0.5 + (detail_noise - 0.5) * 1.0 + (filament_noise - 0.5) * 0.85
                + (cloud_noise - 0.5) * 0.25,
            0.0,
            1.0
        );
        let turbulent_edges = mix(belt_color, cloud_color, eddy_mix);
        let turbulent_belts = mix(
            broken_belts * mottling,
            mix(turbulent_edges, accent, cloud_cells * 0.24),
            max(edge_activity * turbulence * 0.48, cloud_cells * turbulence * 0.38)
        );
        let polar_clouds = mix(color, accent, 0.16);
        color = mix(polar_clouds, turbulent_belts, band_activity);
        if storm_color_weight > 0.0001 {
            let storm_tint = storm_color_sum / storm_color_weight;
            let storm_tint_amount = min(
                storm_color_weight * (0.60 + 0.40 * storm_flow)
                    * turbulence * 0.52 * band_activity,
                0.40
            );
            color = mix(color, mix(accent, storm_tint, 0.82), storm_tint_amount);
        }
    } else {
        let broad_noise = value_noise(local_direction * 3.2 + offset);
        let breakup_noise = value_noise(local_direction * 8.0 + offset * 1.37);
        let detail_noise = value_noise(local_direction * 23.0 + offset * 1.71);
        let grain_noise = value_noise(local_direction * 80.0 + offset * 2.31);
        let province = clamp(broad_noise + (breakup_noise - 0.5) * 0.52, 0.0, 1.0);
        let highland = smoothstep(0.40, 0.56, province);
        var terrain_color = mix(base_color.rgb * 0.62, accent * 0.92, highland);
        var region_mix = 0.78;
        if surface_kind > 2.5 {
            terrain_color = mix(base_color.rgb * 0.88, accent * 0.96, highland);
            region_mix = 0.42;
        }
        color = mix(color, terrain_color, region_mix);
        let mottling = (detail_noise - 0.5) * 0.34 + (grain_noise - 0.5) * 0.22;
        color = color * (1.0 + mottling * noise_strength);

        if surface_kind > 2.5 {
            // Icy moons get soft, intersecting groove provinces rather than strong rock-like bands.
            let axis_a = normalize(vec3<f32>(offset.y + 1.7, offset.z + 3.1, offset.x - 2.3));
            var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
            if abs(axis_a.z) > 0.85 {
                reference_axis = vec3<f32>(0.0, 1.0, 0.0);
            }
            let axis_b = normalize(cross(axis_a, reference_axis));
            let phase_a = dot(local_direction, axis_a) * 27.0 + (breakup_noise - 0.5) * 5.0;
            let phase_b = dot(local_direction, axis_b) * 19.0 + (detail_noise - 0.5) * 4.0;
            let groove_a = 1.0 - smoothstep(0.025, 0.20, abs(sin(phase_a)));
            let groove_b = 1.0 - smoothstep(0.025, 0.18, abs(sin(phase_b)));
            color = mix(color, color * 0.56, max(groove_a, groove_b) * 0.20);
        }

        for (var crater_index = 0u; crater_index < 32u; crater_index = crater_index + 1u) {
            let crater = solar_mapped_lighting.features[crater_index];
            if crater.w > 0.0 {
                let difference = local_direction - crater.xyz;
                let distance = sqrt(max(dot(difference, difference), 0.000001));
                let radius = crater.w;
                if distance < radius * 1.85 {
                    let pit = 1.0 - smoothstep(radius * 0.18, radius * 0.78, distance);
                    let rim = smoothstep(radius * 0.76, radius * 0.91, distance)
                        * (1.0 - smoothstep(radius * 0.91, radius * 1.13, distance));
                    let ejecta = 1.0 - smoothstep(radius * 1.10, radius * 1.85, distance);
                    color = mix(color, color * 0.48, pit * crater_strength * 0.78);
                    color = mix(color, accent, rim * crater_strength * 0.40);
                    color = mix(color, accent * 0.94, ejecta * crater_strength * 0.075);
                }
            }
        }
    }

    return vec4<f32>(color * solar_mapped_lighting.illumination.x, base_color.a);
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
        pbr_input.material.base_color
    );
    pbr_input.material.base_color = procedural_surface_color(alpha_accepted_color, in.world_normal);

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    let display_world_position = pbr_input.world_position;
    let position_transform = solar_mapped_lighting.position_transform;
    pbr_input.world_position = vec4<f32>(
        display_world_position.xyz * position_transform.x + position_transform.yzw,
        display_world_position.w
    );

    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    // Only direct lighting uses the remapped world position. Restore display coordinates for
    // post-processing such as fog, which is defined in camera/render space.
    pbr_input.world_position = display_world_position;
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}

    return out;
}
