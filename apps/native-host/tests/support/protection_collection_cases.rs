pub fn source() -> serde_json::Value {
    let bytes =
        std::fs::read(std::env::var("CSHARP_PROTECTION_COLLECTION_CASES_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(data["Cases"].as_array().unwrap().len(), 17);
    data
}
