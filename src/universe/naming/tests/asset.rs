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
    assert_eq!(
        list.tags().iter().map(String::as_str).collect::<Vec<_>>(),
        ["mythological", "roman", "western", "ancient"]
    );
    let anglo_list = catalog
        .list("anglo-western-frontier")
        .expect("Anglo-American sample list is present");
    assert_eq!(
        anglo_list
            .tags()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "modern",
            "realistic",
            "sci-fi",
            "western",
            "english",
            "scottish",
            "american",
            "canadian",
            "australian",
            "newzealand"
        ]
    );
    assert!(
        list.sections()
            .iter()
            .flat_map(|section| section.entries())
            .all(|entry| entry.id().is_none())
    );

    let cases = [
        (NameTarget::system(), "Latium"),
        (NameTarget::body_kind(BodyKind::GasGiant), "Ianus"),
        (NameTarget::body_kind(BodyKind::RockyMoon), "Egeria"),
        (NameTarget::body_kind(BodyKind::IcyMoon), "Juturna"),
        (NameTarget::body_kind(BodyKind::MinorMoon), "Lares"),
        (NameTarget::body_kind(BodyKind::Star), "Sol Indiges"),
        (NameTarget::body_kind(BodyKind::BrownDwarf), "Faunus"),
        (NameTarget::body_kind(BodyKind::WhiteDwarf), "Vesta"),
        (NameTarget::body_kind(BodyKind::NeutronStar), "Summanus"),
        (NameTarget::body_kind(BodyKind::BlackHole), "Orcus"),
    ];

    for (target, expected_name) in cases {
        let eligible = catalog
            .eligible_lists(&target)
            .expect("target conditions evaluate");
        assert_eq!(eligible.len(), 1, "target should match one list");
        assert!(
            eligible[0]
                .entries
                .iter()
                .any(|entry| entry.name == expected_name),
            "target should include name `{expected_name}`"
        );
    }
}
