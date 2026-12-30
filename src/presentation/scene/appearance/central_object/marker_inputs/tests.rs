use super::*;
use crate::universe::{
    BodyKind, GenerationConfig, GlobalSystemRecord, SystemId, SystemLocalization, generate_system,
};
use crate::{starfield::StarfieldPositionM, starfield::StarfieldRotation};

fn generated_record(system_id: SystemId, seed: u64) -> GlobalSystemRecord {
    let system = generate_system(system_id, seed, &GenerationConfig::default())
        .expect("seeded test system generates");
    let localization = SystemLocalization::new(
        StarfieldPositionM::new(1.0e16, -2.0e16, 3.0e16),
        StarfieldRotation::IDENTITY,
    )
    .expect("test localization is valid");
    GlobalSystemRecord::new(system, localization).expect("test record is valid")
}

fn center_appearance(physical_radius_m: f64, profile_seed: u64) -> CentralObjectPresentationInput {
    CentralObjectPresentationInput {
        kind: BodyKind::Star,
        profile_version: 1,
        profile_seed,
        mass_kg: 1.0,
        physical_radius_m,
        intrinsic_luminosity_w: Some(1.0),
        effective_temperature_k: Some(5_700.0),
        emitted_luminosity_w: Some(1.0),
        presentation_illumination_luminosity_w: Some(1.0),
        accretion_disk: None,
    }
}

#[test]
fn center_appearance_inputs_reproduce_from_the_same_generated_seed() {
    let system_id = SystemId(12);
    let first = generated_record(system_id, 8_381);
    let second = generated_record(system_id, 8_381);
    let first_inputs = central_object_marker_inputs(&first).collect::<Vec<_>>();
    let second_inputs = central_object_marker_inputs(&second).collect::<Vec<_>>();

    assert!(!first_inputs.is_empty());
    assert_eq!(first_inputs, second_inputs);
    assert!(
        first_inputs
            .iter()
            .all(|(body_id, input)| { body_id.system == system_id && input.profile_version > 0 })
    );
}

#[test]
fn binary_marker_composition_has_stable_sorted_offsets_and_envelope_radii() {
    let system_id = SystemId(3);
    let star = BodyId::star(system_id);
    let companion = BodyId::star_companion(system_id, 0);
    let composition = compose_system_center_marker(
        [
            (companion, center_appearance(2.0, 11)),
            (star, center_appearance(1.0, 10)),
        ],
        3,
    )
    .expect("binary composition has two centers");

    let SystemCenterMarkerComposition::Compressed(centers) = composition else {
        panic!("two centers use compressed composition");
    };
    assert_eq!(
        centers
            .iter()
            .map(|center| center.body_id)
            .collect::<Vec<_>>(),
        [star, companion]
    );
    assert_eq!(centers[0].offset_in_envelope_radii, [-0.46, 0.0]);
    assert_eq!(centers[1].offset_in_envelope_radii, [0.46, 0.0]);
    assert_eq!(centers[0].radius_fraction_of_envelope, 0.40);
    assert_eq!(centers[1].radius_fraction_of_envelope, 0.40);
}

#[test]
fn dominant_marker_uses_largest_radius_then_lowest_body_id() {
    let system_id = SystemId(3);
    let star = BodyId::star(system_id);
    let first_companion = BodyId::star_companion(system_id, 0);
    let second_companion = BodyId::star_companion(system_id, 1);
    let centers = [
        (second_companion, center_appearance(5.0, 12)),
        (first_companion, center_appearance(9.0, 11)),
        (star, center_appearance(9.0, 10)),
    ];
    let composition = compose_system_center_marker(centers, 2)
        .expect("three centers produce a representative at this budget");
    let repeated = compose_system_center_marker(
        [
            (star, center_appearance(9.0, 10)),
            (first_companion, center_appearance(9.0, 11)),
            (second_companion, center_appearance(5.0, 12)),
        ],
        2,
    )
    .expect("reordered centers produce the same representative");

    let SystemCenterMarkerComposition::DominantRepresentative(representative) = composition else {
        panic!("over-budget composition uses a dominant representative");
    };
    assert_eq!(representative.body_id, star);
    assert_eq!(
        representative,
        match repeated {
            SystemCenterMarkerComposition::DominantRepresentative(component) => component,
            _ => panic!("over-budget composition remains a representative"),
        }
    );
}

#[test]
fn empty_center_input_does_not_create_a_marker() {
    assert!(compose_system_center_marker([], 3).is_none());
}
