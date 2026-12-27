use serde_json::Value;

// These two native columns contain serialized documents. C# Dictionary and
// Rust map insertion order are not part of their persisted JSON meaning.
// Every key/value remains compared; network frames are compared separately.
pub fn normalized(mut world: Value) -> Value {
    if let Some(accounts) = world
        .get_mut("AdventureAccounts")
        .and_then(Value::as_object_mut)
    {
        for account in accounts.values_mut() {
            for key in ["ChallengeState", "AradState"] {
                if let Some(raw) = account
                    .get(key)
                    .and_then(Value::as_str)
                    .filter(|raw| !raw.is_empty())
                {
                    let document =
                        serde_json::from_str(raw).expect("valid original native account document");
                    account[key] = document;
                }
            }
        }
    }
    world
}
