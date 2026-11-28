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
    band_palette: array<vec4<f32>, 10>,
    band_traits: array<vec4<f32>, 10>,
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
        // Cold, weakly irradiated giants should read as one broad cloud mass.
        // Increase lane contrast continuously with the generated band strength;
        // the cold end keeps only softly smeared zonal variation.
        let band_visibility = smoothstep(0.12, 0.50, band_contrast);
        let band_activity = 1.0 - smoothstep(0.82, 0.985, abs(local_direction.z));
        let latitude = asin(clamp(local_direction.z, -1.0, 1.0));
        let horizontal_length = max(length(local_direction.xy), 0.001);
        let longitude_direction = local_direction.xy / horizontal_length;
        let cloud_flow = value_noise_with_gradient(vec3<f32>(
            longitude_direction.x * 1.5,
            longitude_direction.y * 1.5,
            latitude * 11.0
        ) + offset);
        let cloud_noise = cloud_flow.x;
        let longitude_tangent = vec2<f32>(-longitude_direction.y, longitude_direction.x);
        let cloud_longitude_gradient = dot(cloud_flow.yz, longitude_tangent) * 1.5;
        let cloud_latitude_gradient = cloud_flow.w * 11.0;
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
        var storm_core_activity = 0.0;
        var storm_rim_activity = 0.0;
        var storm_wake_activity = 0.0;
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
                if vortex_radius < 3.8 {
                    let dominant_storm = select(0.48, 1.0, storm_index == 0u);
                    let major_storm = select(0.0, 1.0, storm_index == 0u);
                    let storm_latitude = asin(clamp(storm.z, -1.0, 1.0));
                    let storm_jet = sin(
                        storm_latitude * solar_mapped_lighting.gas.x + 1.5707963
                    );
                    let wake_direction = select(-1.0, 1.0, storm_jet > 0.0);
                    let wake_along = tangent_x * wake_direction / storm.w;
                    let wake_across = tangent_y / storm.w;
                    let wake_envelope = smoothstep(0.18, 0.52, wake_along)
                        * (1.0 - smoothstep(2.8, 4.0, wake_along))
                        * (1.0 - smoothstep(0.22, 0.82, abs(wake_across)));
                    let wake_wave = sin(
                        wake_along * 3.2 + detail_noise * 2.4 + micro_noise * 1.8
                    );
                    let wake_flow = wake_envelope * (0.55 + 0.45 * (0.5 + 0.5 * wake_wave));
                    storm_phase_warp = storm_phase_warp
                        + wake_envelope * dominant_storm * wake_wave * 0.20;
                    storm_activity = max(storm_activity, wake_flow * dominant_storm * 0.35);
                    storm_flow = max(storm_flow, wake_flow * dominant_storm);
                    storm_wake_activity = max(storm_wake_activity, wake_flow * dominant_storm);
                    let wake_color_weight = wake_flow * dominant_storm * 0.12;
                    storm_color_sum = storm_color_sum
                        + solar_mapped_lighting.storm_colors[storm_index].rgb * wake_color_weight;
                    storm_color_weight = storm_color_weight + wake_color_weight;

                    if vortex_radius < 1.8 {
                        let influence = 1.0 - smoothstep(0.30, 1.8, vortex_radius);
                        let vortex_angle = atan2(tangent_y, tangent_x);
                        let flow_phase = vortex_angle * 2.0 - vortex_radius * 5.0
                            + (cloud_noise - 0.5) * 1.6
                            + (filament_noise - 0.5) * 0.8
                            + (micro_noise - 0.5) * 0.24;
                        let flow_wave = sin(flow_phase);
                        storm_phase_warp = storm_phase_warp
                            + influence * dominant_storm * flow_wave * 0.78;
                        storm_activity = max(storm_activity, influence * dominant_storm);
                        let local_storm_flow = 0.5 + 0.5 * sin(flow_phase * 1.7 + detail_noise);
                        storm_flow = max(storm_flow, influence * dominant_storm * local_storm_flow);

                        let irregular_rim = 0.62
                            + (detail_noise - 0.5) * 0.12
                            + (filament_noise - 0.5) * 0.08;
                        let rim_shape = 1.0 - smoothstep(
                            0.06,
                            0.24,
                            abs(vortex_radius - irregular_rim)
                        );
                        let rim_breakup = 0.52
                            + 0.48 * max(sin(flow_phase * 1.3 + micro_noise * 2.0), 0.0);
                        let core_shape = 1.0 - smoothstep(0.08, 0.42, vortex_radius);
                        storm_core_activity = max(storm_core_activity, core_shape * major_storm);
                        storm_rim_activity = max(
                            storm_rim_activity,
                            rim_shape * rim_breakup * major_storm
                        );

                        let color_flow = 0.40 + 0.60 * smoothstep(-0.45, 0.85, flow_wave);
                        let color_weight = influence * dominant_storm * color_flow;
                        storm_color_sum = storm_color_sum
                            + solar_mapped_lighting.storm_colors[storm_index].rgb * color_weight;
                        storm_color_weight = storm_color_weight + color_weight;
                    }
                }
            }
        }

        let base_band_phase = latitude * solar_mapped_lighting.gas.x + 1.5707963;
        // The broad potential and its gradient form a cheap curl-like jet field.
        // It meanders whole belts gently while keeping their average direction zonal.
        let jet_meander = (cloud_noise - 0.5) * 0.30
            + cloud_latitude_gradient * 0.035
            - cloud_longitude_gradient * 0.085;
        let jet_phase = base_band_phase + jet_meander * turbulence;
        let broad_band_wave = sin(jet_phase);
        let boundary_activity = 1.0 - smoothstep(0.08, 0.62, abs(broad_band_wave));
        let band_phase_before_interface = jet_phase
            + clamp(storm_phase_warp * solar_mapped_lighting.gas.w, -1.2, 1.2);
        let lane_position = band_phase_before_interface / 3.1415926;
        let lane_index = clamp(i32(floor(lane_position)) + 4, 0, 9);
        let lane_fraction = fract(lane_position);
        var lane_palette = solar_mapped_lighting.band_palette[u32(lane_index)].rgb;
        var lane_traits = solar_mapped_lighting.band_traits[u32(lane_index)];
        if lane_fraction < 0.12 {
            let previous_index = u32(max(lane_index - 1, 0));
            let boundary_blend = 0.5 + 0.5 * smoothstep(0.0, 0.12, lane_fraction);
            lane_palette = mix(
                solar_mapped_lighting.band_palette[previous_index].rgb,
                lane_palette,
                boundary_blend
            );
            lane_traits = mix(
                solar_mapped_lighting.band_traits[previous_index],
                lane_traits,
                boundary_blend
            );
        } else if lane_fraction > 0.88 {
            let next_index = u32(min(lane_index + 1, 9));
            let boundary_blend = 0.5 * smoothstep(0.88, 1.0, lane_fraction);
            lane_palette = mix(
                lane_palette,
                solar_mapped_lighting.band_palette[next_index].rgb,
                boundary_blend
            );
            lane_traits = mix(
                lane_traits,
                solar_mapped_lighting.band_traits[next_index],
                boundary_blend
            );
        }
        // Mid and fine scales distort only the interfaces, leaving band interiors
        // coherent. Their anisotropic coordinates stretch the turbulence east-west.
        let interface_noise = (detail_noise - 0.5) * 0.30
            + (filament_noise - 0.5) * 0.48
            + (micro_noise - 0.5) * 0.24;
        let interface_warp = interface_noise * boundary_activity * turbulence * lane_traits.y;
        let band_phase = band_phase_before_interface + interface_warp;
        let band_wave = sin(band_phase);
        let boundary_width = mix(1.05, 0.32, band_visibility);
        let band_mask = smoothstep(
            -boundary_width,
            boundary_width,
            band_wave + interface_warp * 0.16 + lane_traits.x
        );
        let lane_palette_influence = mix(0.10, 0.72, band_visibility);
        let lane_base_color = mix(color, lane_palette, lane_palette_influence) * lane_traits.w;
        let belt_color = lane_base_color
            * (1.0 - band_contrast * 0.92 * band_visibility);
        let cloud_accent_influence = mix(0.04, 0.62, band_visibility)
            + (cloud_noise - 0.5) * 0.10 * band_visibility;
        let cloud_color = mix(
            lane_base_color,
            accent,
            cloud_accent_influence
        );
        let cloud_cells = smoothstep(
            0.50,
            0.78,
            filament_noise + detail_noise * 0.16 + cloud_noise * 0.08
                + micro_noise * 0.06 + storm_flow * 0.12
        );
        let filament_ridges = 1.0 - abs(filament_noise * 2.0 - 1.0);
        let micro_ridges = 1.0 - abs(micro_noise * 2.0 - 1.0);
        let streamer_mask = smoothstep(0.64, 0.88, filament_ridges * 0.72 + micro_ridges * 0.28);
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
        let streamer_color = mix(belt_color, cloud_color, 0.62 + (detail_noise - 0.5) * 0.24);
        let streamer_strength = streamer_mask * turbulence * lane_traits.z
            * (0.12 + edge_activity * 0.08);
        let detailed_belts = mix(turbulent_belts, streamer_color, streamer_strength);
        let polar_clouds = mix(color, accent, 0.16);
        color = mix(polar_clouds, detailed_belts, band_activity);
        if storm_color_weight > 0.0001 {
            let storm_tint = storm_color_sum / storm_color_weight;
            // Keep sparse cold-giant storms legible against a nearly uniform
            // cloud deck, without restoring broad high-contrast banding.
            let storm_visual_strength = mix(0.90, max(turbulence, 0.90), band_visibility);
            let storm_tint_amount = min(
                storm_color_weight * (0.60 + 0.40 * storm_flow)
                    * storm_visual_strength * 0.62 * band_activity,
                0.40
            );
            color = mix(color, mix(accent, storm_tint, 0.82), storm_tint_amount);
            let core_tint = mix(storm_tint, accent, 0.20);
            let core_amount = min(
                storm_core_activity * storm_visual_strength * 0.42 * band_activity,
                0.30
            );
            color = mix(color, core_tint, core_amount);
            let rim_tint = mix(accent, storm_tint, 0.32);
            let rim_amount = min(
                storm_rim_activity * storm_visual_strength * 0.38 * band_activity,
                0.24
            );
            color = mix(color, rim_tint, rim_amount);
            let wake_amount = storm_wake_activity * storm_visual_strength * 0.10 * band_activity;
            color = mix(color, mix(accent, storm_tint, 0.52), wake_amount);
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
