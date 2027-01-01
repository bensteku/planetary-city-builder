use crate::universe::model::BodyKind;
use crate::universe::naming::{NameListCatalog, NameTarget};

#[test]
fn roman_mythology_asset_loads_and_matches_its_target_kinds() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("namelists");
    let catalog = NameListCatalog::load_from_dir(directory).expect("load Roman name list");
    let list = catalog
        .list("roman-mythology")
        .expect("Roman mythology list is present");
    assert_eq!(list.sections().len(), 9);

    let cases = [
        (NameTarget::system(), "latium"),
        (NameTarget::body_kind(BodyKind::GasGiant), "ianus"),
        (NameTarget::body_kind(BodyKind::RockyMoon), "egeria"),
        (NameTarget::body_kind(BodyKind::IcyMoon), "juturna"),
        (NameTarget::body_kind(BodyKind::MinorMoon), "lares"),
        (NameTarget::body_kind(BodyKind::Star), "sol-indiges"),
        (NameTarget::body_kind(BodyKind::BrownDwarf), "faunus"),
        (NameTarget::body_kind(BodyKind::WhiteDwarf), "vesta"),
        (NameTarget::body_kind(BodyKind::NeutronStar), "summanus"),
        (NameTarget::body_kind(BodyKind::BlackHole), "orcus"),
    ];

    for (target, expected_entry_id) in cases {
        let eligible = catalog
            .eligible_lists(&target)
            .expect("target conditions evaluate");
        assert_eq!(eligible.len(), 1, "target should match one list");
        assert!(
            eligible[0]
                .entries
                .iter()
                .any(|entry| entry.id == expected_entry_id),
            "target should include entry `{expected_entry_id}`"
        );
    }
}
