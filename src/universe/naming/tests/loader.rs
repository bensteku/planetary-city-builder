use super::fixture::VALID_LIST;
use crate::universe::naming::NameListCatalog;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
#[test]
fn loader_discovers_json_files_and_ignores_other_files_and_subdirectories() {
    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!(
        "planetary-city-builder-name-lists-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(directory.join("nested")).expect("create fixture directory");
    fs::write(directory.join("first.JSON"), VALID_LIST).expect("write JSON fixture");
    fs::write(directory.join("ignored.txt"), VALID_LIST).expect("write ignored fixture");
    fs::write(directory.join("nested/ignored.json"), VALID_LIST)
        .expect("write nested ignored fixture");

    let catalog = NameListCatalog::load_from_dir(&directory).expect("load list directory");
    assert_eq!(catalog.lists().len(), 1);
    assert_eq!(catalog.lists()[0].id(), "outer-world-myths");

    fs::write(
        directory.join("oversized.json"),
        " ".repeat(2 * 1024 * 1024 + 1),
    )
    .expect("write oversized fixture");
    let error = NameListCatalog::load_from_dir(&directory).expect_err("oversized file rejected");
    assert!(
        error
            .message
            .contains("file exceeds the 2097152-byte limit")
    );

    fs::remove_dir_all(directory).expect("remove fixture directory");
}

#[test]
fn loader_rejects_catalogs_over_the_total_input_limit() {
    const FILE_BYTES: usize = 2 * 1024 * 1024;
    let padded = format!("{VALID_LIST}{}", " ".repeat(FILE_BYTES - VALID_LIST.len()));
    let documents = std::iter::repeat_with(|| padded.clone())
        .take(17)
        .enumerate()
        .map(|(index, source)| {
            let source = source.replace(
                "\"id\": \"outer-world-myths\"",
                &format!("\"id\": \"list-{index}\""),
            );
            (format!("{index}.json"), source)
        });

    let error = NameListCatalog::from_json_documents(documents)
        .expect_err("catalog input limit is enforced");
    assert!(error.message.contains("total input limit"));
}
