use super::CentralObjectPresentationInput;
use crate::universe::{BodyId, GlobalSystemRecord, MAX_STARS};

use super::central_object_presentation_input;

#[cfg(test)]
mod tests;

/// Derive each valid system-center appearance from its owning system's seed and body record.
/// The returned inputs are presentation data; the generated record remains authoritative.
pub(in crate::presentation) fn central_object_marker_inputs(
    record: &GlobalSystemRecord,
) -> impl Iterator<Item = (BodyId, CentralObjectPresentationInput)> + '_ {
    let system = record.system();
    system.bodies.iter().filter_map(move |body| {
        central_object_presentation_input(system.seed, body).map(|input| (body.id, input))
    })
}

/// A central object placed in marker-local coordinates. Offset and radius are dimensionless
/// fractions of the marker-envelope radius; Step 4 maps that envelope into the rendered view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct SystemCenterMarkerComponent {
    pub(in crate::presentation) body_id: BodyId,
    pub(in crate::presentation) appearance: CentralObjectPresentationInput,
    pub(in crate::presentation) offset_in_envelope_radii: [f32; 2],
    pub(in crate::presentation) radius_fraction_of_envelope: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::presentation) enum SystemCenterMarkerComposition {
    Single(SystemCenterMarkerComponent),
    Compressed(Vec<SystemCenterMarkerComponent>),
    DominantRepresentative(SystemCenterMarkerComponent),
}

/// Generator-supported center count; other counts fall back to one representative.
const MAX_COMPRESSED_CENTER_COUNT: usize = MAX_STARS as usize;
/// Dimensionless component radius as a fraction of the full marker-envelope radius.
const COMPRESSED_CENTER_RADIUS_FRACTION: f32 = 0.40;
/// Dimensionless center offsets in marker-envelope radii.
const BINARY_CENTER_OFFSETS: [[f32; 2]; 2] = [[-0.46, 0.0], [0.46, 0.0]];
const TRIPLE_CENTER_OFFSETS: [[f32; 2]; 3] = [[-0.40, -0.22], [0.40, -0.22], [0.0, 0.46]];

/// Compose central-object inputs in stable body-ID order using the caller's available component
/// budget. A budget is a count of components that fit the current marker LOD, not a physical unit.
pub(in crate::presentation) fn compose_system_center_marker(
    inputs: impl IntoIterator<Item = (BodyId, CentralObjectPresentationInput)>,
    maximum_composed_centers: usize,
) -> Option<SystemCenterMarkerComposition> {
    let mut centers = inputs
        .into_iter()
        .map(|(body_id, appearance)| SystemCenterMarkerComponent {
            body_id,
            appearance,
            offset_in_envelope_radii: [0.0; 2],
            radius_fraction_of_envelope: 1.0,
        })
        .collect::<Vec<_>>();
    centers.sort_by_key(|center| center.body_id);

    match centers.len() {
        0 => None,
        1 => Some(SystemCenterMarkerComposition::Single(centers[0])),
        center_count
            if center_count <= maximum_composed_centers
                && center_count <= MAX_COMPRESSED_CENTER_COUNT =>
        {
            let offsets = match center_count {
                2 => &BINARY_CENTER_OFFSETS[..],
                3 => &TRIPLE_CENTER_OFFSETS[..],
                _ => unreachable!("single-center compositions are handled above"),
            };
            for (center, offset) in centers.iter_mut().zip(offsets) {
                center.offset_in_envelope_radii = *offset;
                center.radius_fraction_of_envelope = COMPRESSED_CENTER_RADIUS_FRACTION;
            }
            Some(SystemCenterMarkerComposition::Compressed(centers))
        }
        _ => dominant_representative(centers)
            .map(SystemCenterMarkerComposition::DominantRepresentative),
    }
}

fn dominant_representative(
    centers: Vec<SystemCenterMarkerComponent>,
) -> Option<SystemCenterMarkerComponent> {
    centers.into_iter().min_by(|first, second| {
        second
            .appearance
            .physical_radius_m
            .total_cmp(&first.appearance.physical_radius_m)
            .then_with(|| first.body_id.cmp(&second.body_id))
    })
}
