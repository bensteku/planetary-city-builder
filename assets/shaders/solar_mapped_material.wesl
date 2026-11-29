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
    surface: vec4<f32>,
    noise_offset: vec4<f32>,
    illumination: vec4<f32>,
    accent_color: vec4<f32>,
    storm_colors: array<vec4<f32>, 8>,
    storm_profiles: array<vec4<f32>, 8>,
    storm_flow_profiles: array<vec4<f32>, 8>,
    band_palette: array<vec4<f32>, 10>,
    band_traits: array<vec4<f32>, 10>,
    jet_speed_profiles: array<vec4<f32>, 10>,
    relief: vec4<f32>,
    gas: vec4<f32>,
    gas_style: vec4<f32>,
    gas_flow: vec4<f32>,
    gas_motion: vec4<f32>,
    lod: vec4<f32>,
    features: array<vec4<f32>, 32>,
}

struct DisplacedSurfacePoint {
    position: vec3<f32>,
    normal: vec3<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> solar_mapped_lighting: SolarMappedLighting;

fn rotate_by_quaternion(vector: vec3<f32>, quaternion: vec4<f32>) -> vec3<f32> {
    let axis = quaternion.xyz;
    return vector + 2.0 * cross(axis, cross(axis, vector) + quaternion.w * vector);
}

fn hash_lattice_bits(point: vec3<i32>) -> u32 {
    var value = bitcast<u32>(point.x) * 374761393u
        + bitcast<u32>(point.y) * 668265263u
        + bitcast<u32>(point.z) * 2246822519u;
    value = (value ^ (value >> 13u)) * 1274126177u;
    value = value ^ (value >> 16u);
    return value;
}

fn hash_lattice(point: vec3<i32>) -> f32 {
    let value = hash_lattice_bits(point);
    return f32(value & 16777215u) / 16777215.0;
}

fn gradient_dot(hash: u32, offset: vec3<f32>) -> f32 {
    // Twelve edge-aligned gradients, with four duplicated orientations, avoid
    // the axis-aligned value-noise cells that read as blocky at probe distance.
    let choice = hash & 15u;
    let u = select(offset.y, offset.x, choice < 8u);
    let v = select(
        offset.z,
        select(offset.x, offset.y, choice < 4u),
        choice == 12u || choice == 14u || choice < 4u
    );
    let u_sign = select(1.0, -1.0, (choice & 1u) != 0u);
    let v_sign = select(1.0, -1.0, (choice & 2u) != 0u);
    return u * u_sign + v * v_sign;
}

fn gradient_noise(point: vec3<f32>) -> f32 {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let c100 = vec3<i32>(1, 0, 0);
    let c010 = vec3<i32>(0, 1, 0);
    let c001 = vec3<i32>(0, 0, 1);
    let n000 = gradient_dot(hash_lattice_bits(lattice), fraction);
    let n100 = gradient_dot(hash_lattice_bits(lattice + c100), fraction - vec3<f32>(1.0, 0.0, 0.0));
    let n010 = gradient_dot(hash_lattice_bits(lattice + c010), fraction - vec3<f32>(0.0, 1.0, 0.0));
    let n110 = gradient_dot(hash_lattice_bits(lattice + c100 + c010), fraction - vec3<f32>(1.0, 1.0, 0.0));
    let n001 = gradient_dot(hash_lattice_bits(lattice + c001), fraction - vec3<f32>(0.0, 0.0, 1.0));
    let n101 = gradient_dot(hash_lattice_bits(lattice + c100 + c001), fraction - vec3<f32>(1.0, 0.0, 1.0));
    let n011 = gradient_dot(hash_lattice_bits(lattice + c010 + c001), fraction - vec3<f32>(0.0, 1.0, 1.0));
    let n111 = gradient_dot(hash_lattice_bits(lattice + c100 + c010 + c001), fraction - vec3<f32>(1.0));
    let x00 = mix(n000, n100, fade.x);
    let x10 = mix(n010, n110, fade.x);
    let x01 = mix(n001, n101, fade.x);
    let x11 = mix(n011, n111, fade.x);
    let noise = mix(mix(x00, x10, fade.y), mix(x01, x11, fade.y), fade.z);
    // Preserve the noise's smooth gradient. Clamping its extrema made broad flat
    // regions with outlined edges, which looked like contour maps at close range.
    return 0.5 + noise * 0.65;
}

fn value_noise(point: vec3<f32>) -> f32 {
    let lattice = vec3<i32>(floor(point));
    let fraction = fract(point);
    // Quintic interpolation removes the visible derivative changes at lattice
    // cell boundaries that made the old close-up detail look blocky.
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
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
    let fade = fraction * fraction * fraction
        * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let fade_derivative = 30.0 * fraction * fraction
        * (fraction - vec3<f32>(1.0)) * (fraction - vec3<f32>(1.0));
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

fn advect_gas_direction(direction: vec3<f32>) -> vec4<f32> {
    let gas = solar_mapped_lighting.gas;
    let flow = solar_mapped_lighting.gas_flow;
    let body_direction = normalize(direction);
    let latitude = asin(clamp(body_direction.z, -1.0, 1.0));
    let longitude = atan2(body_direction.y, body_direction.x);
    // Jet values are generated per color lane. Interpolate across the lane
    // boundaries so adjacent prograde/retrograde winds remain a continuous field.
    // Each planet's stable surface seed gently offsets jet boundaries by
    // longitude, so neighboring flow zones interleave instead of forming
    // perfect, sharply separated latitude stripes.
    let jet_boundary_noise = value_noise(
        body_direction * 4.2 + solar_mapped_lighting.noise_offset.xyz * 0.29
    );
    let jet_coordinate = clamp(
        latitude * gas.x / 3.1415926 + 4.0 + (jet_boundary_noise - 0.5) * 0.12,
        0.0,
        9.0
    );
    let lower_jet_index = u32(floor(jet_coordinate));
    let upper_jet_index = min(lower_jet_index + 1u, 9u);
    let jet_transition = smoothstep(0.30, 0.70, fract(jet_coordinate));
    let generated_jet_rate = mix(
        solar_mapped_lighting.jet_speed_profiles[lower_jet_index].x,
        solar_mapped_lighting.jet_speed_profiles[upper_jet_index].x,
        jet_transition
    );
    let polar_jet_activity = 1.0 - smoothstep(0.82, 0.985, abs(body_direction.z));
    let jet_rate = mix(
        1.0,
        generated_jet_rate + flow.y * sin(latitude * gas.x + 1.5707963),
        polar_jet_activity
    );
    // Positive rates move with the body-relative eastward direction; negative
    // generated rates give a jet retrograde motion without reversing planet spin.
    let advected_longitude = longitude - flow.x * jet_rate;
    let latitude_cosine = cos(latitude);
    let advected_direction = vec3<f32>(
        latitude_cosine * cos(advected_longitude),
        latitude_cosine * sin(advected_longitude),
        sin(latitude)
    );

    // A low-frequency spherical stream function creates a smooth, tangent curl
    // warp shared by the bands, storms, detail layers and cloud-top relief.
    // This is a coordinate deformation only; it does not simulate fluid dynamics.
    let flow_potential = value_noise_with_gradient(
        advected_direction * 2.6 + solar_mapped_lighting.noise_offset.xyz * 0.37
    );
    let flow_gradient = flow_potential.yzw * 2.6;
    let tangent_gradient = flow_gradient
        - advected_direction * dot(advected_direction, flow_gradient);
    let tangent_flow = cross(advected_direction, tangent_gradient);
    let bounded_tangent_flow = tangent_flow / max(length(tangent_flow), 1.0);
    let warp_strength = mix(0.014, 0.030, clamp(gas.y, 0.0, 1.0));
    return vec4<f32>(
        normalize(advected_direction + bounded_tangent_flow * warp_strength),
        jet_rate
    );
}

// Marble-style cloud relief has no latitudinal belt ridges. It keeps only a
// shallow, broad cloud envelope and localized storm uplift on the render proxy.
fn marbled_gas_cloud_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let gas = solar_mapped_lighting.gas;
    let relief_detail = solar_mapped_lighting.lod.z;
    let broad_noise = value_noise_with_gradient(direction * 3.2 + offset * 0.71);
    let warped_direction = normalize(direction + broad_noise.yzw * 0.12);
    let detail_noise = value_noise_with_gradient(warped_direction * 7.4 + offset * 1.63);
    let relief = gas.z * mix(0.08, 0.24, relief_detail);
    var height = ((broad_noise.x - 0.5) * 0.12 + (detail_noise.x - 0.5) * 0.055)
        * relief;
    var gradient = (broad_noise.yzw * (3.2 * 0.12)
        + detail_noise.yzw * (7.4 * 0.055)) * relief;

    if relief_detail > 0.001 {
        for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
            if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
                let storm = solar_mapped_lighting.features[storm_index];
                let difference = direction - storm.xyz;
                let distance = sqrt(max(dot(difference, difference), 0.000001));
                let radius = storm.w * 1.55;
                if distance < radius {
                    let uplift = 1.0 - smoothstep(radius * 0.12, radius, distance);
                    let uplift_scale = gas.z * relief_detail * (0.32 + gas.y * 0.14);
                    height = height + uplift * uplift_scale;
                    gradient = gradient - difference / distance
                        * smoothstep_derivative(radius * 0.12, radius, distance) * uplift_scale;
                }
            }
        }
    }
    return vec4<f32>(height, gradient);
}

// Gas-giant relief is a render-only, opaque cloud-top envelope. Close-up layers
// add modest relief and storm uplift; this is not a volume, collision surface,
// atmospheric simulation, or landing surface.
fn gas_cloud_height_and_gradient(direction: vec3<f32>) -> vec4<f32> {
    if solar_mapped_lighting.gas_style.x > 0.5 {
        return marbled_gas_cloud_height_and_gradient(direction);
    }

    let offset = solar_mapped_lighting.noise_offset.xyz;
    let gas = solar_mapped_lighting.gas;
    let relief = gas.z;
    let relief_detail = solar_mapped_lighting.lod.z;
    // Keep the globe close to a smooth sphere while it is fully framed. The
    // increasingly visible cloud-top relief is reserved for close inspection.
    let broad_relief = relief * mix(0.12, 0.62, relief_detail);
    let broad_noise = value_noise_with_gradient(direction * 5.0 + offset);
    let detail_noise = value_noise_with_gradient(direction * 13.0 + offset * 1.73);
    let turbulence = gas.y;
    let phase = direction.z * gas.x + (broad_noise.x - 0.5) * turbulence * 8.0;
    let phase_gradient = vec3<f32>(0.0, 0.0, gas.x)
        + broad_noise.yzw * (5.0 * turbulence * 8.0);
    // The broad rendered belt colors should not become giant topographic ridges
    // at close zoom. Keep their displacement subordinate to cloud decks/storms.
    var height = (sin(phase) * 0.055
        + (broad_noise.x - 0.5) * 0.12
        + (detail_noise.x - 0.5) * 0.08) * broad_relief;
    var gradient = (cos(phase) * phase_gradient * 0.055
        + broad_noise.yzw * (5.0 * 0.12)
        + detail_noise.yzw * (13.0 * 0.08)) * broad_relief;

    if relief_detail > 0.001 {
        // A broad, warped upper deck adds coherent cloud masses. Fine texture
        // stays in the fragment shader so close-up normals do not turn into
        // noisy contour lines at the mesh's vertex spacing.
        let cloud_warp = value_noise_with_gradient(direction * 4.0 + offset * 2.17);
        let warped_direction = normalize(direction + cloud_warp.yzw * 0.10);
        let upper_deck = value_noise_with_gradient(warped_direction * 15.0 + offset * 2.93);
        let deck_strength = relief * relief_detail * (0.34 + turbulence * 0.18);
        height = height + (upper_deck.x - 0.5) * deck_strength;
        gradient = gradient + upper_deck.yzw * (15.0 * deck_strength);

        // Storms rise slightly above the average cloud deck, rather than reading
        // as painted-on discs when the camera reaches the close-up tier.
        for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
            if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
                let storm = solar_mapped_lighting.features[storm_index];
                let difference = direction - storm.xyz;
                let distance = sqrt(max(dot(difference, difference), 0.000001));
                let radius = storm.w * 1.55;
                if distance < radius {
                    let uplift = 1.0 - smoothstep(radius * 0.12, radius, distance);
                    let uplift_scale = relief * relief_detail * (0.68 + turbulence * 0.24);
                    height = height + uplift * uplift_scale;
                    gradient = gradient - difference / distance
                        * smoothstep_derivative(radius * 0.12, radius, distance) * uplift_scale;
                }
            }
        }
    }
    return vec4<f32>(height, gradient);
}

fn surface_height_and_gradient(direction: vec3<f32>, surface_kind: f32) -> vec4<f32> {
    if surface_kind > 1.5 && surface_kind < 2.5 {
        let gas_advection = advect_gas_direction(direction);
        return gas_cloud_height_and_gradient(gas_advection.xyz);
    }
    if (surface_kind > 0.5 && surface_kind < 1.5) || surface_kind > 2.5 {
        return rocky_surface_height_and_gradient(direction);
    }
    return vec4<f32>(0.0);
}

fn displaced_surface_point(direction: vec3<f32>, surface_kind: f32) -> DisplacedSurfacePoint {
    let height_gradient = surface_height_and_gradient(direction, surface_kind);
    let tangent_gradient = height_gradient.yzw - direction * dot(direction, height_gradient.yzw);
    let normal_strength = select(1.0, 0.72, surface_kind > 1.5 && surface_kind < 2.5);
    var point: DisplacedSurfacePoint;
    point.position = direction * (1.0 + height_gradient.x);
    point.normal = normalize(direction - tangent_gradient * normal_strength);
    return point;
}

@vertex
fn vertex(vertex_input: Vertex) -> VertexOutput {
    let vertex_index = vertex_input.instance_index;
    var vertex = decompress_vertex(vertex_input, vertex_index);
    // Keep material coordinates tied to the undeformed body-local sphere.
    // Relief and mesh LOD morphing may move the render proxy, but must not rotate,
    // stretch, or reflect a generated storm field as those positions change.
    let body_local_direction = normalize(vertex.position);
    // Color stores parent endpoint A; UV0 and UV1 store endpoint B. These
    // procedural spheres do not use texture coordinates, so emit zero UVs.
    let parent_a = normalize(vertex.color.xyz * 2.0 - vec3<f32>(1.0));
    let parent_b = normalize(vec3<f32>(
        vertex.uv * 2.0 - vec2<f32>(1.0),
        vertex.uv_b.x * 2.0 - 1.0
    ));
    let morph = solar_mapped_lighting.lod.x;
    let surface_kind = solar_mapped_lighting.surface.x;
    if dot(parent_a - parent_b, parent_a - parent_b) < 0.00000001 {
        // Reused parent vertices already lie on the fine mesh; evaluate the
        // displaced point once instead of doing redundant edge and fine work.
        let point = displaced_surface_point(parent_a, surface_kind);
        vertex.position = point.position;
        vertex.normal = point.normal;
    } else if morph < 0.9999 {
        // Morph against the already displaced parent edge. This makes each
        // finer icosphere exactly coincide with its parent mesh at morph=0,
        // including shader relief, removing the visible one-step LOD pop.
        let parent_a_surface = displaced_surface_point(parent_a, surface_kind);
        var parent_b_surface = parent_a_surface;
        if distance(parent_a, parent_b) > 0.000001 {
            parent_b_surface = displaced_surface_point(parent_b, surface_kind);
        }
        let parent_position = (parent_a_surface.position + parent_b_surface.position) * 0.5;
        let parent_normal = normalize(parent_a_surface.normal + parent_b_surface.normal);

        if morph <= 0.0001 {
            vertex.position = parent_position;
            vertex.normal = parent_normal;
        } else {
            let fine_point = displaced_surface_point(normalize(vertex.position), surface_kind);
            vertex.position = mix(parent_position, fine_point.position, morph);
            vertex.normal = normalize(mix(parent_normal, fine_point.normal, morph));
        }
    } else {
        let point = displaced_surface_point(normalize(vertex.position), surface_kind);
        vertex.position = point.position;
        vertex.normal = point.normal;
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
    // These mesh UV channels are otherwise unused by the procedural material.
    // Carry the stable body-local direction so fragment shading never derives
    // coordinates from a world normal or a deformed surface position.
    out.uv = body_local_direction.xy;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(body_local_direction.z, 0.0);
@if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0);
    return out;
}

fn gas_temporal_detail_visibility(coordinate_step_per_frame: f32) -> f32 {
    // Scale only the temporal contribution. Screen-space filtering remains
    // independent so genuinely subpixel detail is still removed at every setting.
    let filtered_visibility = max(
        0.65,
        1.0 - smoothstep(0.22, 0.90, abs(coordinate_step_per_frame))
    );
    let strength = clamp(solar_mapped_lighting.gas_motion.z, 0.0, 3.0);
    return clamp(1.0 - (1.0 - filtered_visibility) * strength, 0.0, 1.0);
}

// Apply each generated storm's local circulation to the same body-local cloud
// coordinates used by the surrounding bands or marble field. Storm centers
// therefore travel with the global zonal advection; this bounded tangent-plane
// warp supplies the independent vortex motion without a fluid simulation.
fn apply_gas_storm_flow(direction: vec3<f32>) -> vec3<f32> {
    var flowed_direction = normalize(direction);
    let bulk_flow_phase = solar_mapped_lighting.gas_flow.x;

    for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
        if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
            let storm = solar_mapped_lighting.features[storm_index];
            let shape = solar_mapped_lighting.storm_profiles[storm_index];
            let dynamics = solar_mapped_lighting.storm_flow_profiles[storm_index];
            if dot(flowed_direction, storm.xyz) > 0.0 {
                var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
                if abs(storm.z) > 0.90 {
                    reference_axis = vec3<f32>(1.0, 0.0, 0.0);
                }
                let east = normalize(cross(reference_axis, storm.xyz));
                let north = normalize(cross(storm.xyz, east));
                let difference = flowed_direction - storm.xyz;
                let aspect_scale = max(shape.x, 0.5);
                let radius = max(storm.w, 0.001);
                let tangent_x = dot(difference, east);
                let tangent_y = dot(difference, north);
                let storm_radius = length(vec2<f32>(
                    tangent_x / (radius * aspect_scale),
                    tangent_y / (radius / aspect_scale)
                ));
                let flow_edge = 3.45 + shape.y * 0.55;
                if storm_radius < flow_edge {
                    let edge_weight = 1.0 - smoothstep(1.05, flow_edge, storm_radius);
                    let core_weight = 1.0 - smoothstep(0.0, 1.85, storm_radius);
                    let circulation_sign = select(-1.0, 1.0, dynamics.x >= 0.0);
                    let storm_phase_seed = dot(storm.xyz, vec3<f32>(7.13, 3.71, 5.29));
                    let circulation_phase = dynamics.x * bulk_flow_phase + storm_phase_seed;
                    let angle = circulation_phase * (0.28 + 0.72 * core_weight)
                        + circulation_sign * dynamics.y * (0.20 + shape.z * 0.16) * core_weight;
                    let angle_sin = sin(angle);
                    let angle_cos = cos(angle);
                    let rotated_x = tangent_x * angle_cos - tangent_y * angle_sin;
                    let rotated_y = tangent_x * angle_sin + tangent_y * angle_cos;
                    let rotated_direction = normalize(
                        storm.xyz + east * rotated_x + north * rotated_y
                    );
                    let flow_mix = edge_weight * dynamics.y;
                    flowed_direction = normalize(mix(
                        flowed_direction,
                        rotated_direction,
                        flow_mix
                    ));
                }
            }
        }
    }

    return flowed_direction;
}

fn marbled_fbm(point: vec3<f32>) -> f32 {
    var coordinate = point;
    var amplitude = 0.5;
    var total = 0.0;
    var amplitude_sum = 0.0;
    for (var octave = 0u; octave < 4u; octave = octave + 1u) {
        total = total + value_noise(coordinate) * amplitude;
        amplitude_sum = amplitude_sum + amplitude;
        coordinate = coordinate * 2.03 + vec3<f32>(17.0, 31.0, 47.0);
        amplitude = amplitude * 0.5;
    }
    return total / amplitude_sum;
}

fn independent_value_noise_vector(point: vec3<f32>) -> vec3<f32> {
    // Independent scalar fields keep the warp from collapsing into the
    // directional gradient of a single noise sample (which made the marble
    // pattern read as broad latitude-like stripes on a sphere).
    return vec3<f32>(
        value_noise(point),
        value_noise(point + vec3<f32>(11.7, 2.3, 7.1)),
        value_noise(point + vec3<f32>(5.3, 17.1, 3.8))
    ) * 2.0 - vec3<f32>(1.0);
}

// Marble-like cloud fields use a small, nested domain warp rather than the
// broad latitudinal palette bands below. This stays on the sphere's body-local
// coordinates and reuses generated wind, palette, storm and screen-space LOD data.
fn marbled_gas_surface_color(
    base_color: vec3<f32>,
    body_direction: vec3<f32>,
    local_jet_rate: f32
) -> vec3<f32> {
    let direction = apply_gas_storm_flow(body_direction);
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let accent = solar_mapped_lighting.accent_color.rgb;
    let turbulence = solar_mapped_lighting.gas.y;
    let close_detail = solar_mapped_lighting.lod.y;
    let ultra_close_detail = solar_mapped_lighting.lod.w;

    // Nested independent fields bend the next scale in all three axes. This
    // produces irregular, folded cloud masses instead of latitude-like streaks,
    // without the ten-octave stack in the reference shader.
    let broad_coordinates = direction * 2.4 + offset * 0.41;
    let broad_warp = independent_value_noise_vector(broad_coordinates);
    let broad_value = broad_warp.x * 0.5 + 0.5;
    let medium_coordinates = direction * 3.2 + broad_warp * 1.4 + offset * 1.37;
    let medium_warp = independent_value_noise_vector(medium_coordinates);
    let medium_value = medium_warp.x * 0.5 + 0.5;
    let color_coordinates = direction * 3.4
        + broad_warp * 2.0
        + medium_warp * 3.1
        + offset * 2.11;
    let color_field = marbled_fbm(color_coordinates);
    let marble_tone = clamp(
        color_field * 0.76 + medium_value * 0.16 + broad_value * 0.08,
        0.0,
        1.0
    );
    let mid_mix = clamp(
        broad_value * 0.28 + medium_value * 0.42 + color_field * 0.30,
        0.0,
        1.0
    );
    let middle_cloud = mix(base_color, accent, 0.18 + mid_mix * 0.64);
    let dark_cloud = base_color * 0.44;
    let pale_vein = mix(accent, vec3<f32>(1.0), 0.14);
    let signed_tone = clamp(
        (marble_tone - 0.5) * 2.4
            + (medium_value - 0.5) * 0.9
            + (broad_value - 0.5) * 0.5,
        -1.0,
        1.0
    );
    var color = mix(middle_cloud, pale_vein, max(signed_tone, 0.0) * 0.68);
    color = mix(color, dark_cloud, max(-signed_tone, 0.0) * 0.76);

    var close_noise = 0.5;
    var ultra_noise = 0.5;
    if close_detail > 0.001 {
        // Fine texture follows the same signed local jet used by broad advection.
        let fine_angle = -solar_mapped_lighting.gas_flow.w * local_jet_rate;
        let fine_sin = sin(fine_angle);
        let fine_cos = cos(fine_angle);
        let fine_direction = normalize(vec3<f32>(
            direction.x * fine_cos - direction.y * fine_sin,
            direction.x * fine_sin + direction.y * fine_cos,
            direction.z
        ));
        let close_coordinates = fine_direction * 31.0 + offset * 3.23;
        let close_footprint = max(length(dpdx(close_coordinates)), length(dpdy(close_coordinates)));
        let close_filter = (1.0 - smoothstep(0.8, 1.8, close_footprint))
            * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 31.0);
        if close_filter > 0.001 {
            close_noise = mix(0.5, gradient_noise(close_coordinates), close_filter);
        }
        let close_tone = (close_noise - 0.5) * close_detail * turbulence * 0.34;
        color = color * (1.0 + close_tone);
        color = mix(color, accent, abs(close_tone) * 0.14);

        if ultra_close_detail > 0.001 {
            let ultra_coordinates = fine_direction * 118.0 + offset * 4.61;
            let ultra_footprint = max(
                length(dpdx(ultra_coordinates)),
                length(dpdy(ultra_coordinates))
            );
            let ultra_filter = (1.0 - smoothstep(0.8, 1.8, ultra_footprint))
                * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 118.0);
            if ultra_filter > 0.001 {
                ultra_noise = mix(0.5, gradient_noise(ultra_coordinates), ultra_filter);
            }
            color = color * (1.0 + (ultra_noise - 0.5) * turbulence
                * ultra_close_detail * 0.24);
        }
    }

    // Generated vortices tint and deform the same marbled cloud field. The
    // positive-hemisphere check prevents the antipodal duplicate seen in old storms.
    for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
        if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
            let storm = solar_mapped_lighting.features[storm_index];
            let storm_profile = solar_mapped_lighting.storm_profiles[storm_index];
            let dynamics = solar_mapped_lighting.storm_flow_profiles[storm_index];
            if dot(direction, storm.xyz) > 0.0 {
                var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
                if abs(storm.z) > 0.90 {
                    reference_axis = vec3<f32>(1.0, 0.0, 0.0);
                }
                let east = normalize(cross(reference_axis, storm.xyz));
                let north = normalize(cross(storm.xyz, east));
                let difference = direction - storm.xyz;
                let tangent_x = dot(difference, east);
                let tangent_y = dot(difference, north);
                let aspect_scale = max(storm_profile.x, 0.5);
                let storm_radius = length(vec2<f32>(
                    tangent_x / (storm.w * aspect_scale),
                    tangent_y / (storm.w / aspect_scale)
                ));
                if storm_radius < 3.8 {
                    let edge_noise = ((color_field - 0.5) * 0.22
                        + (close_noise - 0.5) * 0.12) * storm_profile.z;
                    let coverage = 1.0 - smoothstep(
                        0.60 - storm_profile.y * 0.18,
                        1.12 + storm_profile.y * 0.20,
                        storm_radius + edge_noise
                    );
                    let storm_color = solar_mapped_lighting.storm_colors[storm_index].rgb
                        * (0.94 + (medium_value - 0.5) * 0.12
                            + (ultra_noise - 0.5) * ultra_close_detail * 0.12);
                    color = mix(
                        color,
                        storm_color,
                        coverage * storm_profile.w * (0.58 + turbulence * 0.18)
                    );

                    // White cloud material is entrained around the generated
                    // vortex. Its irregular wake is sampled from the same
                    // advected field, so it travels with the storm rather than
                    // reading as a separate painted ring.
                    let wake_direction = select(-1.0, 1.0, local_jet_rate >= 0.0);
                    let wake_along = tangent_x * wake_direction
                        / (storm.w * aspect_scale);
                    let wake_across = tangent_y * aspect_scale / storm.w;
                    let wake_envelope = smoothstep(0.28, 0.76, wake_along)
                        * (1.0 - smoothstep(2.3, 3.8, wake_along))
                        * (1.0 - smoothstep(0.24, 0.90, abs(wake_across)));
                    let white_cloud_field = clamp(
                        color_field * 0.48 + medium_value * 0.24
                            + close_noise * 0.16 + ultra_noise * 0.12,
                        0.0,
                        1.0
                    );
                    let white_wake_texture = smoothstep(0.26, 0.74, white_cloud_field)
                        * (0.55 + 0.45 * smoothstep(-0.35, 0.48, color_field - 0.5));
                    let white_trail = dynamics.z * wake_envelope * white_wake_texture;
                    color = mix(
                        color,
                        vec3<f32>(0.92, 0.93, 0.95),
                        min(white_trail * (0.28 + turbulence * 0.20), 0.46)
                    );
                    let white_core = dynamics.w
                        * (1.0 - smoothstep(0.04, 0.48, storm_radius))
                        * smoothstep(0.22, 0.78, white_cloud_field);
                    color = mix(color, vec3<f32>(0.91, 0.93, 0.95), min(white_core * 0.62, 0.42));
                }
            }
        }
    }

    return color;
}

fn procedural_surface_color(base_color: vec4<f32>, body_local_direction: vec3<f32>) -> vec4<f32> {
    let surface_kind = solar_mapped_lighting.surface.x;
    if surface_kind < 0.5 {
        return base_color;
    }

    // The varying is body-local by construction, independent of world spin.
    var local_direction = normalize(body_local_direction);
    let offset = solar_mapped_lighting.noise_offset.xyz;
    let noise_strength = solar_mapped_lighting.surface.w;
    let crater_strength = solar_mapped_lighting.surface.z;
    let accent = solar_mapped_lighting.accent_color.rgb;
    var color = base_color.rgb;

    if surface_kind > 1.5 && surface_kind < 2.5
        && solar_mapped_lighting.gas_style.x > 0.5 {
        let gas_advection = advect_gas_direction(local_direction);
        color = marbled_gas_surface_color(
            color,
            gas_advection.xyz,
            gas_advection.w
        );
        return vec4<f32>(
            color * solar_mapped_lighting.illumination.x,
            base_color.a
        );
    }

    if surface_kind > 1.5 && surface_kind < 2.5 {
        let gas_advection = advect_gas_direction(local_direction);
        local_direction = apply_gas_storm_flow(gas_advection.xyz);
        let local_jet_rate = gas_advection.w;
        // Spin is local +Z. Longitude/latitude noise has low frequency along the
        // east-west flow and high frequency across it, so cloud filaments follow rotation.
        let turbulence = solar_mapped_lighting.gas.y;
        let band_contrast = solar_mapped_lighting.surface.y;
        let close_detail = solar_mapped_lighting.lod.y;
        let ultra_close_detail = solar_mapped_lighting.lod.w;
        var ultra_cloud_noise = 0.5;
        // Cold, weakly irradiated giants should read as one broad cloud mass.
        // Increase lane contrast continuously with the generated band strength;
        // the cold end keeps only softly smeared zonal variation.
        let band_visibility = smoothstep(0.12, 0.50, band_contrast);
        let band_activity = 1.0 - smoothstep(0.82, 0.985, abs(local_direction.z));
        let latitude = asin(clamp(local_direction.z, -1.0, 1.0));
        let horizontal_length = max(length(local_direction.xy), 0.001);
        let longitude_direction = local_direction.xy / horizontal_length;
        let cloud_flow_coordinates = vec3<f32>(
            longitude_direction.x * 1.5,
            longitude_direction.y * 1.5,
            latitude * 11.0
        ) + offset;
        let cloud_flow_footprint = max(
            length(dpdx(cloud_flow_coordinates)),
            length(dpdy(cloud_flow_coordinates))
        );
        let cloud_flow_filter = (1.0 - smoothstep(0.8, 1.8, cloud_flow_footprint))
            * gas_temporal_detail_visibility(
                solar_mapped_lighting.gas_motion.x * 1.5 * 1.5
            );
        var cloud_flow = vec4<f32>(0.5, 0.0, 0.0, 0.0);
        if cloud_flow_filter > 0.001 {
            let sampled_cloud_flow = value_noise_with_gradient(cloud_flow_coordinates);
            cloud_flow = vec4<f32>(
                mix(0.5, sampled_cloud_flow.x, cloud_flow_filter),
                sampled_cloud_flow.yzw * cloud_flow_filter
            );
        }
        let cloud_noise = cloud_flow.x;
        let longitude_tangent = vec2<f32>(-longitude_direction.y, longitude_direction.x);
        let cloud_longitude_gradient = dot(cloud_flow.yz, longitude_tangent) * 1.5;
        let cloud_latitude_gradient = cloud_flow.w * 11.0;
        let detail_coordinates = vec3<f32>(
            longitude_direction.x * 5.0,
            longitude_direction.y * 5.0,
            latitude * 42.0
        ) + offset * 1.73;
        let detail_footprint = max(
            length(dpdx(detail_coordinates)),
            length(dpdy(detail_coordinates))
        );
        let detail_spatial_filter = 1.0 - smoothstep(0.8, 1.8, detail_footprint);
        let detail_temporal_filter = gas_temporal_detail_visibility(
            solar_mapped_lighting.gas_motion.x * 5.0 * 1.5
        );
        let detail_filter = detail_spatial_filter * detail_temporal_filter;
        var detail_noise = 0.5;
        if detail_filter > 0.001 {
            detail_noise = mix(0.5, gradient_noise(detail_coordinates), detail_filter);
        }
        let filament_coordinates = vec3<f32>(
            longitude_direction.x * 14.0,
            longitude_direction.y * 14.0,
            latitude * 108.0
        ) + offset * 2.31;
        let filament_footprint = max(
            length(dpdx(filament_coordinates)),
            length(dpdy(filament_coordinates))
        );
        let filament_spatial_filter = 1.0 - smoothstep(0.8, 1.8, filament_footprint);
        let filament_temporal_filter = gas_temporal_detail_visibility(
            solar_mapped_lighting.gas_motion.x * 14.0 * 1.5
        );
        let filament_filter = filament_spatial_filter * filament_temporal_filter;
        var filament_noise = 0.5;
        if filament_filter > 0.001 {
            filament_noise = mix(0.5, gradient_noise(filament_coordinates), filament_filter);
        }
        let micro_coordinates = vec3<f32>(
            longitude_direction.x * 32.0,
            longitude_direction.y * 32.0,
            latitude * 245.0
        ) + offset * 2.79;
        let micro_footprint = max(
            length(dpdx(micro_coordinates)),
            length(dpdy(micro_coordinates))
        );
        let micro_spatial_filter = 1.0 - smoothstep(0.8, 1.8, micro_footprint);
        let micro_temporal_filter = gas_temporal_detail_visibility(
            solar_mapped_lighting.gas_motion.x * 32.0 * 1.5
        );
        let micro_filter = micro_spatial_filter * micro_temporal_filter;
        var micro_noise = 0.5;
        if micro_filter > 0.001 {
            micro_noise = mix(0.5, gradient_noise(micro_coordinates), micro_filter);
        }
        var close_cloud_noise = 0.5;
        var close_filament_noise = 0.5;
        if close_detail > 0.001 {
            // The extra octaves are skipped at overview scale and fade in with
            // projected size, while following the same generated zonal flow.
            // Keep the large-scale band boundary untouched. Close texture layers
            // follow a smooth, differential zonal drift; they add detail without
            // warping the coherent streams into spikes.
            let close_warp_strength = close_detail * (0.008 + turbulence * 0.010);
            let fine_phase = solar_mapped_lighting.gas_flow.w;
            // gas_flow.w is the continuous, wrapped relative fine-flow phase;
            // unlike subtracting two independently wrapped phases, it cannot snap.
            // Fine clouds move relative to their local zonal jet. Multiplying
            // by the signed rate preserves retrograde motion at close zoom.
            let fine_detail_angle = -fine_phase * local_jet_rate;
            let fine_detail_sin = sin(fine_detail_angle);
            let fine_detail_cos = cos(fine_detail_angle);
            let warped_longitude = normalize(
                longitude_direction
                    + longitude_tangent * cloud_latitude_gradient * close_warp_strength
            );
            let warped_latitude = latitude
                - cloud_longitude_gradient * close_warp_strength * 0.20;
            let filament_longitude = normalize(
                vec2<f32>(
                    warped_longitude.x * fine_detail_cos - warped_longitude.y * fine_detail_sin,
                    warped_longitude.x * fine_detail_sin + warped_longitude.y * fine_detail_cos
                )
            );
            let filament_latitude = warped_latitude;
            // Give medium-scale cloud texture some independent drift at close
            // zoom. Broad zones stay on the planet's bulk wind; fine filaments
            // move relative to them, as cloud layers should.
            let cloud_detail_longitude = normalize(mix(
                warped_longitude,
                filament_longitude,
                close_detail * 0.62
            ));

            let cloud_coordinates = vec3<f32>(
                cloud_detail_longitude.x * 34.0,
                cloud_detail_longitude.y * 34.0,
                warped_latitude * 240.0
            ) + offset * 3.43;
            let broad_cloud_coordinates = vec3<f32>(
                warped_longitude.x * 17.0,
                warped_longitude.y * 17.0,
                warped_latitude * 118.0
            ) + offset * 3.11;
            let broad_cloud_footprint = max(
                length(dpdx(broad_cloud_coordinates)),
                length(dpdy(broad_cloud_coordinates))
            );
            let cloud_footprint = max(
                length(dpdx(cloud_coordinates)),
                length(dpdy(cloud_coordinates))
            );
            let broad_cloud_filter = 1.0 - smoothstep(0.8, 1.8, broad_cloud_footprint);
            let broad_cloud_temporal_filter = gas_temporal_detail_visibility(
                solar_mapped_lighting.gas_motion.x * 17.0 * 1.5
            );
            let cloud_filter = (1.0 - smoothstep(0.8, 1.8, cloud_footprint))
                * gas_temporal_detail_visibility(
                    solar_mapped_lighting.gas_motion.y * close_detail * 0.62 * 34.0
                );
            var broad_cloud_detail = 0.5;
            if broad_cloud_filter * broad_cloud_temporal_filter > 0.001 {
                broad_cloud_detail = mix(
                    0.5,
                    gradient_noise(broad_cloud_coordinates),
                    broad_cloud_filter * broad_cloud_temporal_filter
                );
            }
            var cloud_detail = 0.5;
            if cloud_filter > 0.001 {
                cloud_detail = mix(
                    0.5,
                    gradient_noise(cloud_coordinates),
                    cloud_filter
                );
            }
            // Filter each octave by its own pixel footprint. Using the finest
            // octave's footprint for both erased useful mid-scale motion as soon
            // as only the micro-filaments became subpixel.
            close_cloud_noise = mix(broad_cloud_detail, cloud_detail, 0.68);

            let filament_coordinates = vec3<f32>(
                filament_longitude.x * 84.0,
                filament_longitude.y * 84.0,
                filament_latitude * 550.0
            ) + offset * 4.11;
            let micro_filament_coordinates = vec3<f32>(
                filament_longitude.x * 128.0,
                filament_longitude.y * 128.0,
                filament_latitude * 820.0
            ) + offset * 4.73;
            let filament_footprint = max(
                length(dpdx(filament_coordinates)),
                length(dpdy(filament_coordinates))
            );
            let micro_filament_footprint = max(
                length(dpdx(micro_filament_coordinates)),
                length(dpdy(micro_filament_coordinates))
            );
            let filament_filter = (1.0 - smoothstep(0.8, 1.8, filament_footprint))
                * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 84.0);
            let micro_filament_filter = (1.0 - smoothstep(0.8, 1.8, micro_filament_footprint))
                * gas_temporal_detail_visibility(solar_mapped_lighting.gas_motion.y * 128.0);
            var filament_detail = 0.5;
            if filament_filter > 0.001 {
                filament_detail = mix(
                    0.5,
                    gradient_noise(filament_coordinates),
                    filament_filter
                );
            }
            var micro_filament_detail = 0.5;
            if micro_filament_filter > 0.001 {
                micro_filament_detail = mix(
                    0.5,
                    gradient_noise(micro_filament_coordinates),
                    micro_filament_filter
                );
            }
            filament_detail = mix(filament_detail, micro_filament_detail, 0.36);
            close_filament_noise = filament_detail;

            if ultra_close_detail > 0.001 {
                // One additional, smoothly filtered octave appears only when the
                // planet is large enough on screen to resolve it. It changes
                // cloud texture, never the bands' silhouette or storm outline.
                let ultra_coordinates = vec3<f32>(
                    filament_longitude.x * 220.0,
                    filament_longitude.y * 220.0,
                    filament_latitude * 1420.0
                ) + offset * 5.29;
                let ultra_footprint = max(
                    length(dpdx(ultra_coordinates)),
                    length(dpdy(ultra_coordinates))
                );
                let ultra_filter = (1.0 - smoothstep(0.8, 1.8, ultra_footprint))
                    * gas_temporal_detail_visibility(
                        solar_mapped_lighting.gas_motion.y * 220.0
                    );
                if ultra_filter > 0.001 {
                    ultra_cloud_noise = mix(
                        0.5,
                        gradient_noise(ultra_coordinates),
                        ultra_filter * ultra_close_detail
                    );
                }
            }
        }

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
        var storm_white_trail_activity = 0.0;
        var storm_white_core_activity = 0.0;
        var major_storm_activity = 0.0;
        var major_storm_color = vec3<f32>(0.0);
        for (var storm_index = 0u; storm_index < 8u; storm_index = storm_index + 1u) {
            if f32(storm_index) < solar_mapped_lighting.noise_offset.w {
                let storm = solar_mapped_lighting.features[storm_index];
                let storm_profile = solar_mapped_lighting.storm_profiles[storm_index];
                let storm_dynamics = solar_mapped_lighting.storm_flow_profiles[storm_index];
                let aspect_scale = max(storm_profile.x, 0.5);
                var reference_axis = vec3<f32>(0.0, 0.0, 1.0);
                if abs(storm.z) > 0.90 {
                    reference_axis = vec3<f32>(1.0, 0.0, 0.0);
                }
                let east = normalize(cross(reference_axis, storm.xyz));
                let north = normalize(cross(storm.xyz, east));
                let difference = local_direction - storm.xyz;
                let tangent_x = dot(difference, east);
                let tangent_y = dot(difference, north);
                // A chord projected into the storm's tangent plane collapses
                // to zero at both the storm center and its antipode. Reject the
                // rear hemisphere so that projection degeneracy cannot create a
                // mirrored copy of the storm on the opposite side of the body.
                let storm_alignment = dot(local_direction, storm.xyz);
                let vortex_radius = select(1.0e6, length(vec2<f32>(
                    tangent_x / (storm.w * aspect_scale),
                    tangent_y / (storm.w / aspect_scale)
                )), storm_alignment > 0.0);
                if vortex_radius < 3.8 {
                    let storm_prominence = storm_profile.w;
                    let dominant_storm = select(0.48, 1.0, storm_index == 0u)
                        * storm_prominence;
                    let major_storm = select(
                        0.0,
                        1.0,
                        solar_mapped_lighting.storm_colors[storm_index].a > 0.5
                    );
                    let edge_half_width = 0.10 + storm_profile.y * 0.34;
                    let edge_noise = ((detail_noise - 0.5) * 0.20
                        + (filament_noise - 0.5) * 0.12) * storm_profile.z;
                    let major_coverage = 1.0 - smoothstep(
                        1.0 - edge_half_width,
                        1.0 + edge_half_width,
                        vortex_radius + edge_noise
                    );
                    major_storm_activity = max(
                        major_storm_activity,
                        major_coverage * major_storm * storm_prominence
                    );
                    major_storm_color = select(
                        major_storm_color,
                        solar_mapped_lighting.storm_colors[storm_index].rgb,
                        major_storm > 0.5
                    );
                    let storm_latitude = asin(clamp(storm.z, -1.0, 1.0));
                    let storm_jet = sin(
                        storm_latitude * solar_mapped_lighting.gas.x + 1.5707963
                    );
                    let wake_direction = select(-1.0, 1.0, storm_jet > 0.0);
                    let wake_along = tangent_x * wake_direction
                        / (storm.w * aspect_scale);
                    let wake_across = tangent_y * aspect_scale / storm.w;
                    let wake_envelope = smoothstep(0.18, 0.52, wake_along)
                        * (1.0 - smoothstep(2.8, 4.0, wake_along))
                        * (1.0 - smoothstep(0.22, 0.82, abs(wake_across)));
                    let wake_wave = sin(
                        wake_along * 3.2 + detail_noise * 2.4 + micro_noise * 1.8
                    );
                    let wake_flow = wake_envelope * (0.55 + 0.45 * (0.5 + 0.5 * wake_wave));
                    let white_cloud_field = clamp(
                        detail_noise * 0.26 + filament_noise * 0.30
                            + micro_noise * 0.20 + cloud_noise * 0.14
                            + close_cloud_noise * 0.10 * close_detail,
                        0.0,
                        1.0
                    );
                    let white_wake_texture = smoothstep(0.24, 0.76, white_cloud_field)
                        * (0.52 + 0.48 * smoothstep(-0.4, 0.55, wake_wave));
                    storm_white_trail_activity = max(
                        storm_white_trail_activity,
                        storm_dynamics.z * wake_flow * white_wake_texture * dominant_storm
                    );
                    let white_core_shape = 1.0 - smoothstep(0.05, 0.52, vortex_radius);
                    storm_white_core_activity = max(
                        storm_white_core_activity,
                        storm_dynamics.w * white_core_shape * white_wake_texture
                    );
                    let broad_storm_body = 1.0 - smoothstep(
                        0.12,
                        1.0 + edge_half_width,
                        vortex_radius + edge_noise
                    );
                    let broad_storm_wave = sin(
                        wake_along * 1.8 + detail_noise * 1.7 + filament_noise * 0.9
                    );
                    let broad_storm_flow = 0.35
                        + 0.65 * smoothstep(-0.75, 0.75, broad_storm_wave);
                    let major_tint_weight = broad_storm_body * broad_storm_flow
                        * major_storm * 0.72;
                    storm_color_sum = storm_color_sum
                        + solar_mapped_lighting.storm_colors[storm_index].rgb
                            * major_tint_weight;
                    storm_color_weight = storm_color_weight + major_tint_weight;
                    storm_phase_warp = storm_phase_warp
                        + wake_envelope * dominant_storm * wake_wave * 0.20;
                    storm_activity = max(storm_activity, wake_flow * dominant_storm * 0.35);
                    storm_flow = max(storm_flow, wake_flow * dominant_storm);
                    storm_wake_activity = max(storm_wake_activity, wake_flow * dominant_storm);
                    let wake_color_weight = wake_flow * dominant_storm * 0.12;
                    storm_color_sum = storm_color_sum
                        + solar_mapped_lighting.storm_colors[storm_index].rgb * wake_color_weight;
                    storm_color_weight = storm_color_weight + wake_color_weight;

                    if vortex_radius < 1.0 + edge_half_width + 0.8 {
                        let influence = 1.0 - smoothstep(
                            0.20,
                            1.0 + edge_half_width + 0.45,
                            vortex_radius + edge_noise * 0.45
                        );
                        // Use the already sampled, smooth cloud field to shape
                        // this vortex. The old angular/radial sine made every
                        // storm a repeated two-arm spiral.
                        let flow_wave = clamp(
                            (cloud_noise - 0.5) * 0.55
                                + (detail_noise - 0.5) * 1.05
                                + (filament_noise - 0.5) * 0.72
                                + (micro_noise - 0.5) * 0.22,
                            -0.65,
                            0.65
                        );
                        // A noisy but continuous phase interface makes zonal
                        // cloud material shear around the vortex perimeter.
                        let phase_interface = 1.0 - smoothstep(
                            edge_half_width * 0.7,
                            edge_half_width + 0.36,
                            abs(vortex_radius - 1.0)
                        );
                        storm_phase_warp = storm_phase_warp
                            + influence * dominant_storm * flow_wave * 0.66
                            + phase_interface * storm_profile.z * flow_wave * 0.34;
                        storm_activity = max(storm_activity, influence * dominant_storm);
                        let local_storm_flow = clamp(0.5 + flow_wave * 0.70, 0.0, 1.0);
                        storm_flow = max(storm_flow, influence * dominant_storm * local_storm_flow);

                        let irregular_rim = 0.62
                            + (detail_noise - 0.5) * 0.12 * storm_profile.z
                            + (filament_noise - 0.5) * 0.08 * storm_profile.z;
                        let rim_shape = 1.0 - smoothstep(
                            0.06,
                            0.24,
                            abs(vortex_radius - irregular_rim)
                        );
                        let rim_breakup = 0.52
                            + 0.48 * smoothstep(-0.40, 0.50, flow_wave + (micro_noise - 0.5) * 0.42);
                        let core_shape = 1.0 - smoothstep(0.08, 0.42, vortex_radius);
                        storm_core_activity = max(storm_core_activity, core_shape * major_storm);
                        storm_rim_activity = max(
                            storm_rim_activity,
                            rim_shape * rim_breakup * major_storm
                        );

                        let color_flow = 0.40 + 0.60 * smoothstep(-0.40, 0.55, flow_wave);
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
        // Keep belt edges broadly zonal. Only rounded, mid-scale flow meanders
        // them; the high-frequency octaves belong in cloud albedo, not in the
        // boundary geometry where they create pinched, spiky silhouettes.
        let interface_noise = (detail_noise - 0.5) * 0.30
            + (filament_noise - 0.5) * 0.18;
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
        let cloud_cells = clamp(
            filament_noise * 0.42 + detail_noise * 0.16 + cloud_noise * 0.08
                + micro_noise * 0.08 + storm_flow * 0.12
                + close_cloud_noise * 0.06 * close_detail,
            0.0,
            1.0
        );
        let broken_belts = mix(belt_color, cloud_color, band_mask);
        let mottling = 1.0
            + ((cloud_noise - 0.5) * 0.20
                + (detail_noise - 0.5) * 0.32
                + (filament_noise - 0.5) * 0.30
                + (micro_noise - 0.5) * 0.14
                + (close_cloud_noise - 0.5) * 0.08 * close_detail) * turbulence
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
            // Keep sparse cold-giant storms legible against a nearly uniform
            // cloud deck, without restoring broad high-contrast banding.
            let storm_visual_strength = mix(0.90, max(turbulence, 0.90), band_visibility);
            let storm_tint_amount = min(
                storm_color_weight * (0.60 + 0.40 * storm_flow)
                    * storm_visual_strength * 0.82 * band_activity,
                0.66
            );
            color = mix(color, mix(accent, storm_tint, 0.82), storm_tint_amount);
            let core_tint = mix(storm_tint, accent, 0.20);
            let core_amount = min(
                storm_core_activity * storm_visual_strength * 0.58 * band_activity,
                0.44
            );
            color = mix(color, core_tint, core_amount);
            let rim_tint = mix(accent, storm_tint, 0.32);
            let rim_amount = min(
                storm_rim_activity * storm_visual_strength * 0.44 * band_activity,
                0.28
            );
            color = mix(color, rim_tint, rim_amount);
            let wake_amount = storm_wake_activity * storm_visual_strength * 0.10 * band_activity;
            color = mix(color, mix(accent, storm_tint, 0.52), wake_amount);
        }
        let white_trail_strength = min(
            storm_white_trail_activity * (0.32 + 0.28 * turbulence) * band_activity,
            0.48
        );
        let white_core_strength = min(
            storm_white_core_activity * (0.48 + 0.20 * turbulence) * band_activity,
            0.46
        );
        color = mix(color, vec3<f32>(0.92, 0.93, 0.95), white_trail_strength);
        color = mix(color, vec3<f32>(0.93, 0.94, 0.96), white_core_strength);
        if close_detail > 0.001 {
            // Let the evolving fine filaments retain enough albedo contrast to
            // read at probe distance, without raising the broad belt contrast.
            let cloud_grain = (close_cloud_noise - 0.5) * 0.46
                + (close_filament_noise - 0.5) * 0.72
                + (ultra_cloud_noise - 0.5) * 0.88 * ultra_close_detail;
            let upper_deck_breakup = clamp(close_cloud_noise * 0.68
                + ultra_cloud_noise * 0.22 * ultra_close_detail
                + storm_flow * 0.10, 0.0, 1.0);
            color = color * (1.0 + cloud_grain * turbulence * close_detail);
            color = mix(color, accent, upper_deck_breakup * close_detail * turbulence * 0.09);
        }
        if major_storm_activity > 0.001 {
            // Rare major vortices keep a clear, generated palette identity while
            // their noisy perimeter and the cloud-detail pass preserve flow.
            let major_color_variation = (detail_noise - 0.5) * 0.12
                + (filament_noise - 0.5) * 0.08;
            let major_tint = major_storm_color * (1.0 + major_color_variation);
            let major_tint_amount = major_storm_activity * 0.68 * band_activity;
            color = mix(color, major_tint, major_tint_amount);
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
    pbr_input.material.base_color = procedural_surface_color(
        alpha_accepted_color,
        normalize(vec3<f32>(in.uv, in.uv_b.x))
    );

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
