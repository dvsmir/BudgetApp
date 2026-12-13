/// Run `budget openapi > api/openapi.json` when this fails.
#[test]
fn the_committed_description_is_up_to_date() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../api/openapi.json");
    let committed = std::fs::read_to_string(file).unwrap_or_default();
    assert!(
        committed.replace("\r\n", "\n") == budget::api::openapi_file(),
        "api/openapi.json is out of date"
    );
}
