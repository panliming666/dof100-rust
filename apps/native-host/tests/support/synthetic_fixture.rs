//! A temporary runner-supplied synthetic login secret. Never use a checked-in
//! fallback, database credential or a value from an uploaded test artifact.
pub fn login_secret() -> String {
    let secret = std::env::var("CN100_SYNTHETIC_LOGIN_SECRET")
        .expect("missing ephemeral synthetic fixture secret");
    assert!(
        secret.len() == 32 && secret.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "invalid ephemeral synthetic fixture secret"
    );
    secret
}
