use super::{
    MINOR_BODY_SHAPE_GENERATOR_VERSION,
    appearance::{
        SolarMappedMaterial, SolarMappedUniform, body_material_for_kind, surface_appearance,
    },
    geometry::MinorBodyShapeMeshCache,
    state::PresentationState,
};
use crate::presentation::navigation::{NavigationMode, NavigationState};
use crate::universe::{
    BodyId, BodyKind, BodyRecord, GeneratedSystemMetadata, MinorBodyShapeDescriptor,
    SOLAR_LUMINOSITY_W,
};
use bevy::prelude::{Assets, Mesh, Query};

const SHAPE_SEED_INCREMENT: u64 = 0x9e37_79b9_7f4a_7c15;

#[allow(clippy::too_many_arguments)]
pub(super) fn regenerate_focused_minor_body_appearance(
    body_id: BodyId,
    navigation: &NavigationState,
    presentation: &mut PresentationState,
    body_records: &mut Query<&mut BodyRecord>,
    metadata: &GeneratedSystemMetadata,
    shape_cache: &mut MinorBodyShapeMeshCache,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<SolarMappedMaterial>,
) -> Result<(), String> {
    if navigation.mode != NavigationMode::Focused
        || navigation.selected_body != Some(body_id)
        || !presentation
            .minor_body_local_view
            .is_some_and(|view| view.body_id == body_id)
    {
        return Err("a minor body must be fully focused before regenerating its appearance".into());
    }

    let body_index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)
        .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
    let body_link = &presentation.bodies[body_index];
    if body_link.kind != BodyKind::MinorMoon {
        return Err(format!("body {body_id} is not a minor moon"));
    }
    let Some(material_handle) = body_link.material.as_ref() else {
        return Err(format!(
            "body {body_id} has no solar-mapped presentation material"
        ));
    };
    if materials.get(material_handle).is_none() {
        return Err(format!("body {body_id} has no live presentation material"));
    }

    let current_record = body_records
        .iter()
        .find(|record| record.id == body_id)
        .map(|record| (*record).clone())
        .ok_or_else(|| format!("body {body_id} has no authoritative record"))?;
    let previous_shape = current_record
        .minor_body_shape
        .ok_or_else(|| format!("body {body_id} has no minor-body shape descriptor"))?;
    let next_shape = next_unique_descriptor(body_id, previous_shape, body_records)?;
    let previous_is_shared = body_records
        .iter()
        .any(|record| record.id != body_id && record.minor_body_shape == Some(previous_shape));
    if !shape_cache.replace_descriptor(previous_shape, next_shape, previous_is_shared, meshes) {
        return Err("minor-body mesh cache is full; the current appearance was retained".into());
    }
    let next_interaction_envelope = shape_cache
        .interaction_envelope(next_shape)
        .ok_or_else(|| "the regenerated shape has no interaction envelope".to_owned())?;

    let updated_record = {
        let mut record = body_records
            .get_mut(body_link.domain_entity)
            .map_err(|_| format!("body {body_id} has no authoritative record"))?;
        record.minor_body_shape = Some(next_shape);
        (*record).clone()
    };
    let stellar_luminosity_w = presentation
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::Star)
        .filter_map(|body| {
            body_records
                .iter()
                .find(|record| record.id == body.body_id)
                .map(|record| record.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W))
        })
        .sum();
    let appearance = surface_appearance(
        metadata.seed,
        &updated_record,
        stellar_luminosity_w,
        metadata.resolved_config.gas_giant_appearance,
    );
    let mut material = materials
        .get_mut(material_handle)
        .expect("the live material was checked before changing the shape descriptor");
    material.base = body_material_for_kind(BodyKind::MinorMoon, appearance);
    material.extension.params = SolarMappedUniform::from_appearance(appearance);
    presentation.bodies[body_index].appearance = appearance;
    presentation.bodies[body_index].interaction_envelope = Some(next_interaction_envelope);
    Ok(())
}

fn next_unique_descriptor(
    body_id: BodyId,
    previous: MinorBodyShapeDescriptor,
    body_records: &Query<&mut BodyRecord>,
) -> Result<MinorBodyShapeDescriptor, String> {
    let attempts = body_records.iter().count().saturating_add(1);
    let mut seed = previous.seed;
    for _ in 0..attempts {
        seed = seed.wrapping_add(SHAPE_SEED_INCREMENT);
        let candidate = MinorBodyShapeDescriptor {
            generator_version: MINOR_BODY_SHAPE_GENERATOR_VERSION,
            seed,
        };
        if !body_records
            .iter()
            .any(|record| record.id != body_id && record.minor_body_shape == Some(candidate))
        {
            return Ok(candidate);
        }
    }
    Err("could not find an unused minor-body appearance seed".into())
}
