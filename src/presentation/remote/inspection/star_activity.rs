use serde_json::{Value, json};

use crate::presentation::scene::{
    STAR_FILAMENT_COUNT, STAR_FILAMENT_SITE_INDICES, STAR_JET_COUNT, STAR_PROMINENCE_LOOP_COUNT,
    STAR_SITE_VISIBLE_STRENGTH_THRESHOLD, STAR_SPOT_GROUP_COUNT, STAR_SPOT_SITE_TIME_MULTIPLIER,
    StarPresentationInput, active_star_site_count, star_jet_states, star_spot_states,
    sunspot_region_weight,
};

pub(super) fn star_activity_inspection_json(
    input: StarPresentationInput,
    elapsed_days: f64,
) -> Value {
    let activity = input.activity;
    let state = activity.state_at_days(elapsed_days);
    let site_states = star_spot_states(input, elapsed_days);
    let active_site_count = active_star_site_count(&site_states);
    let visible_sunspot_site_count = site_states
        .iter()
        .filter(|site| {
            site.activity_strength * sunspot_region_weight(**site)
                >= STAR_SITE_VISIBLE_STRENGTH_THRESHOLD
        })
        .count();
    let surface_spot_groups = site_states
        .into_iter()
        .enumerate()
        .map(|(index, spot)| {
            let sunspot_weight = sunspot_region_weight(spot);
            let sunspot_strength = spot.activity_strength * sunspot_weight;
            let site_time_multiplier = if index == 0 {
                1.0
            } else {
                STAR_SPOT_SITE_TIME_MULTIPLIER
            };
            json!({
                "group_index": index,
                "role": "magnetic_active_region",
                "center_direction_body_local": spot.center_direction.to_array(),
                "region_radius_rad": spot.region_radius_rad,
                "activity_strength": spot.activity_strength,
                "active": spot.activity_strength >= STAR_SITE_VISIBLE_STRENGTH_THRESHOLD,
                "sunspot_weight": sunspot_weight,
                "sunspot_strength": sunspot_strength,
                "visible_sunspot": sunspot_strength >= STAR_SITE_VISIBLE_STRENGTH_THRESHOLD,
                "site_index": spot.site_index,
                "site_progress": spot.site_progress,
                "site_duration_days": spot.site_duration_days,
                "effective_site_duration_sim_days": spot.site_duration_days
                    / site_time_multiplier as f32,
                "site_time_multiplier": site_time_multiplier
            })
        })
        .collect::<Vec<_>>();
    let jets = star_jet_states(input.appearance_seed, elapsed_days * 86_400.0)
        .into_iter()
        .enumerate()
        .map(|(index, jet)| {
            let site_index = index * 3;
            json!({
                "jet_index": index,
                "scheduled": jet.scheduled,
                "event_index": jet.event_index,
                "progress": jet.progress,
                "activity_strength": jet.strength * site_states[site_index].activity_strength,
                "event_duration_seconds": jet.duration_seconds,
                "length_scale": jet.length_scale,
                "orientation_rad": jet.orientation_rad
            })
        })
        .collect::<Vec<_>>();
    let loop_site_indices = (0..STAR_PROMINENCE_LOOP_COUNT)
        .map(|loop_index| loop_index)
        .collect::<Vec<_>>();
    let jet_site_indices = (0..STAR_JET_COUNT)
        .map(|jet_index| jet_index * 3)
        .collect::<Vec<_>>();
    let filaments = STAR_FILAMENT_SITE_INDICES
        .into_iter()
        .enumerate()
        .map(|(filament_index, site_index)| {
            let site = site_states[site_index];
            json!({
                "filament_index": filament_index,
                "site_index": site_index,
                "activity_strength": site.activity_strength,
                "active": site.activity_strength >= STAR_SITE_VISIBLE_STRENGTH_THRESHOLD,
                "site_progress": site.site_progress,
                "site_duration_days": site.site_duration_days
            })
        })
        .collect::<Vec<_>>();
    json!({
        "center_direction_body_local": state.center_direction.to_array(),
        "orientation_rad": state.orientation_rad,
        "footpoint_separation_rad": state.footpoint_separation_rad,
        "region_radius_rad": state.region_radius_rad,
        "activity_strength": state.activity_strength,
        "morphology_seed": state.morphology_seed,
        "site_cycle_mean_days": activity.site_cycle_mean_days,
        "site_phase_days": activity.site_phase_days,
        "site_index": state.site_index,
        "site_progress": state.site_progress,
        "site_duration_days": state.site_duration_days,
        "eruption_scheduled": state.eruption_scheduled,
        "eruption_start_fraction": state.eruption_start_fraction,
        "eruption_duration_fraction": state.eruption_duration_fraction,
        "eruption_amplitude": state.eruption_amplitude,
        "eruption_strength": state.eruption_strength,
        "eruption_progress": state.eruption_progress,
        "site_capacity": STAR_SPOT_GROUP_COUNT,
        "active_site_count": active_site_count,
        "visible_sunspot_site_count": visible_sunspot_site_count,
        "jet_strand_count": STAR_JET_COUNT,
        "filament_strand_count": STAR_FILAMENT_COUNT,
        "jets": jets,
        "filaments": filaments,
        "loop_site_indices": loop_site_indices,
        "jet_site_indices": jet_site_indices,
        "filament_site_indices": STAR_FILAMENT_SITE_INDICES,
        "surface_spot_groups": surface_spot_groups
    })
}
