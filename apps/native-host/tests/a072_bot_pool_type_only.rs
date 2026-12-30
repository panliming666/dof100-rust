//! A072 SQL-only classification of the exact source-defined 5000000000
//! JSON numeric literal. No game, owner/role, draw, source receipt, table
//! or persisted value. The previous actual SQL-only probe found only
//! DOCUMENT_SHAPE root clause6 rejected both canonical expression inputs.
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};

fn generated_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[test]
#[ignore = "isolated only fixed scalar SELECT, no game or persistence"]
fn actual_a072_bot_pool_json_type_only() {
    let database = std::env::var("A072_SHAPE_DATABASE").expect("isolated schema");
    let user = std::env::var("RUST_AUTH_TEST_USER").expect("generated SQL user");
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").expect("generated SQL password");
    assert!(
        database
            .strip_prefix("dnf100_a072_shape_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
            && generated_hex(&password, 48)
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap_or_else(|_| panic!("isolated scalar SQL connection"));
    let tables: Vec<String> = sql
        .query("SHOW TABLES")
        .unwrap_or_else(|_| panic!("isolated schema metadata"));
    assert!(tables.is_empty());
    // Same text->JSON_EXTRACT->JSON_TYPE pathway as exact rejected clause6.
    // Only these public enum booleans and exact known scalar equality leave
    // SQL; no returned raw type name or value, and no table is used.
    let query = r#"SELECT
      CASE WHEN JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool'))='INTEGER' THEN 1 ELSE 0 END,
      CASE WHEN JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool'))='UNSIGNED INTEGER' THEN 1 ELSE 0 END,
      CASE WHEN JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool'))='DOUBLE' THEN 1 ELSE 0 END,
      CASE WHEN JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool'))='DECIMAL' THEN 1 ELSE 0 END,
      CASE WHEN JSON_TYPE(JSON_EXTRACT(payload,'$.BotGoldPool')) NOT IN ('INTEGER','UNSIGNED INTEGER','DOUBLE','DECIMAL') THEN 1 ELSE 0 END,
      CASE WHEN JSON_UNQUOTE(JSON_EXTRACT(payload,'$.BotGoldPool'))='5000000000' THEN 1 ELSE 0 END
      FROM (SELECT CAST(:document AS CHAR CHARACTER SET utf8mb4) AS payload) AS a072_scalar_probe"#;
    let flags: (u8, u8, u8, u8, u8, u8) = sql
        .exec_first(query, params! {"document"=>r#"{"BotGoldPool":5000000000}"#})
        .unwrap_or_else(|_| panic!("isolated scalar SQL evaluation"))
        .expect("isolated scalar SQL result");
    let [integer, unsigned, double, decimal, other, exact_value] =
        [flags.0, flags.1, flags.2, flags.3, flags.4, flags.5];
    assert!(
        [integer, unsigned, double, decimal, other, exact_value]
            .iter()
            .all(|v| *v <= 1)
    );
    println!(
        "A072_BOT_POOL_TYPE:integer={} unsigned={} double={} decimal={} other={} exact_value={}",
        integer == 1,
        unsigned == 1,
        double == 1,
        decimal == 1,
        other == 1,
        exact_value == 1
    );
    assert_eq!(integer + unsigned + double + decimal + other, 1);
    assert_eq!(exact_value, 1);
    let tables: Vec<String> = sql
        .query("SHOW TABLES")
        .unwrap_or_else(|_| panic!("isolated schema metadata"));
    assert!(tables.is_empty());
}
