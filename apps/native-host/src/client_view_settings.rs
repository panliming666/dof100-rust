//! The actual client-view document controls C1438, not a request-supplied flag.
use crate::store::StoreError;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(default)]
struct ClientViewSettings {
    #[serde(rename = "Revision")]
    _revision: i64,
    #[serde(rename = "HideStory")]
    hide_story: bool,
}

impl Default for ClientViewSettings {
    fn default() -> Self {
        Self {
            _revision: 0,
            hide_story: true,
        }
    }
}

/// Source ClientViews uses a default record only when the document is absent.
/// Present null, invalid field types and out-of-range revision are failures;
/// unknown fields and case-sensitive property matching follow System.Text.Json.
pub(crate) fn hide_story(document: Option<&Value>) -> Result<bool, StoreError> {
    match document {
        None => Ok(true),
        Some(document) if document.is_object() => {
            serde_json::from_value::<ClientViewSettings>(document.clone())
                .map(|settings| settings.hide_story)
                .map_err(|_| StoreError::InvalidRecord)
        }
        Some(_) => Err(StoreError::InvalidRecord),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn absent_document_and_missing_field_keep_the_source_default() {
        assert_eq!(hide_story(None), Ok(true));
        assert_eq!(hide_story(Some(&json!({}))), Ok(true));
        assert_eq!(hide_story(Some(&json!({"Revision": 9}))), Ok(true));
    }

    #[test]
    fn explicit_setting_and_unknown_fields_are_preserved_by_the_reader() {
        let document = json!({"Revision": 4, "HideStory": false, "Future": [1, 2]});
        let before = document.clone();
        assert_eq!(hide_story(Some(&document)), Ok(false));
        assert_eq!(document, before);
        assert_eq!(hide_story(Some(&json!({"HideStory": true}))), Ok(true));
        assert_eq!(hide_story(Some(&json!({"hideStory": false}))), Ok(true));
    }

    #[test]
    fn malformed_document_does_not_become_a_default_configuration() {
        for document in [
            Value::Null,
            json!([]),
            json!(false),
            json!({"HideStory": null}),
            json!({"HideStory": 0}),
            json!({"HideStory": "false"}),
            json!({"Revision": null}),
            json!({"Revision": "0"}),
            json!({"Revision": 9_223_372_036_854_775_808u64}),
        ] {
            assert_eq!(hide_story(Some(&document)), Err(StoreError::InvalidRecord));
        }
    }
}
