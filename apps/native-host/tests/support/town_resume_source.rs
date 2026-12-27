use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub fn component(name: &str) -> Value {
    let path = std::path::PathBuf::from(
        std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned Source artifact"),
    );
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    if let Some(focused) = value.get("Focused") {
        assert_eq!(focused["Profile"], "resume");
        assert_eq!(focused["Schema"], 1);
        assert_eq!(focused["Complete"], true);
        assert_eq!(focused["SourceCommit"], PIN);
        assert_eq!(
            focused["Components"],
            json!(["TownResume", "TownResumeMovement"])
        );
        let rust = std::env::var("FOCUSED_RUST_COMMIT").expect("actual tested Rust commit");
        assert_eq!(rust.len(), 40);
        assert!(
            rust.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_eq!(focused["RustCommit"], rust);
        let catalog_name = focused["CatalogFile"].as_str().unwrap();
        let relative = std::path::Path::new(catalog_name);
        assert_eq!(relative.components().count(), 1);
        assert_eq!(relative.file_name().unwrap().to_str(), Some(catalog_name));
        let bytes = std::fs::read(path.parent().unwrap().join(relative)).unwrap();
        assert_eq!(
            focused["CatalogSha256"],
            format!("{:x}", Sha256::digest(&bytes))
        );
        let catalog: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(catalog["SourceCommit"], PIN);
        assert_eq!(catalog, value["Game"]["TownResume"]["Metadata"]);
        assert_eq!(catalog, value["Game"]["TownResumeMovement"]["Metadata"]);
    }
    let result = value["Game"][name].clone();
    assert_eq!(result["SourceCommit"], PIN);
    result
}
