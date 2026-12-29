pub fn source() -> serde_json::Value {
    let bytes = std::fs::read(std::env::var("CSHARP_SORT_ENCODING_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        value["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(value["Cases"].as_array().unwrap().len(), 1);
    value
}
