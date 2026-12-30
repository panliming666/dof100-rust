//! A072 SQL-only diagnostic of the exact existing postcommit document
//! admission predicate. No game socket, account/role creation, source-state
//! import, draw, receipt, database row or gameplay write. All JSON values
//! below are disposable expression inputs, not state or authority.
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

const OWNER: &str = "shape_probe_only";
const ROLE_FIELD: u16 = 1;
const STORE_SOURCE: &str = include_str!("../src/store/jar_free_wood.rs");

fn predicate() -> &'static str {
    let (_, tail) = STORE_SOURCE
        .split_once("const DOCUMENT_SHAPE: &str = r#\"")
        .expect("fixed existing exact document predicate");
    let (body, _) = tail
        .split_once("\"#;")
        .expect("fixed existing exact document predicate end");
    body
}

// Split only top-level SQL AND/OR boundaries in the existing static
// expression. Neither input JSON nor owner field can supply SQL.
// All returned clauses are original byte substrings, never rebuilt.
fn split_top_level<'a>(sql: &'a str, word: &str) -> Vec<&'a str> {
    let bytes = sql.as_bytes();
    let keyword = word.as_bytes();
    let mut depth = 0i32;
    let mut quoted = false;
    let mut start = 0;
    let mut i = 0;
    let mut parts = Vec::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => {
                if quoted && bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                quoted = !quoted;
            }
            b'(' if !quoted => depth += 1,
            b')' if !quoted => {
                depth -= 1;
                assert!(depth >= 0);
            }
            _ if !quoted
                && depth == 0
                && bytes[i..].starts_with(keyword)
                && i > 0
                && bytes[i - 1].is_ascii_whitespace()
                && bytes
                    .get(i + keyword.len())
                    .is_some_and(u8::is_ascii_whitespace) =>
            {
                parts.push(sql[start..i].trim());
                i += keyword.len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    assert!(!quoted && depth == 0);
    parts.push(sql[start..].trim());
    assert!(parts.len() <= 64 && parts.iter().all(|p| !p.is_empty()));
    parts
}

fn nonempty_branch(group: &str) -> Vec<&str> {
    let inner = group
        .strip_prefix('(')
        .and_then(|v| v.strip_suffix(')'))
        .expect("source grouped predicate");
    let branches = split_top_level(inner, "OR");
    assert_eq!(branches.len(), 2);
    let second = branches[1]
        .strip_prefix('(')
        .and_then(|v| v.strip_suffix(')'))
        .expect("source nonempty grouped predicate");
    split_top_level(second, "AND")
}

/// Static, nonpersisted source-shaped expression samples. The one legal
/// catalog item is a type representative only, not a draw or historical
/// source result. Time-shaped integers are just SQL JSON values; no clock
/// or game authority is involved. Use exact known source object structure.
fn expression_inputs() -> (Value, Value) {
    let pinned: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .expect("fixed original source shape");
    let empty = pinned["Auction"].clone();
    let mut book = pinned["Festival"].clone();
    assert!(
        empty["NextId"] == 1
            && empty["Mails"] == json!([])
            && empty["Festivals"] == json!({})
            && book["Jars"] == json!({"FreeDay":-1,"Paid":0,"Revision":0,"Drawn":{}})
    );
    let mut used = empty.clone();
    book["Jars"]["FreeDay"] = json!(1);
    book["Jars"]["Revision"] = json!(1);
    used["Festivals"][OWNER] = book;
    used["NextId"] = json!(2);
    used["Mails"] = json!([{
        "Id":1,"ToCharId":ROLE_FIELD,"ToAccount":OWNER,"Sender":"土罐",
        "Title":"土罐的特别袖珍罐商店","Body":"袖珍罐开启奖励已送达！","Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":490026074,"Count":1,"Claimed":false}],
        "CreatedAt":1,"ExpiresAt":2592001,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    }]);
    (empty, used)
}

fn source_ascii(value: &Value) -> String {
    // Source JSON string formatter escapes non-ASCII characters. This is
    // an equivalent pure expression input encoding for the fixed sample.
    let raw = serde_json::to_string(value).expect("fixed source shape");
    let mut ascii = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii() {
            ascii.push(ch);
        } else {
            use std::fmt::Write;
            for unit in ch.encode_utf16(&mut [0; 2]) {
                write!(ascii, "\\u{unit:04X}").expect("fixed source encoding");
            }
        }
    }
    ascii
}

fn evaluate(sql: &mut Conn, document: &str, clause: &str) -> Option<bool> {
    // Keep the exact existing :owner/:id binding semantics and the
    // original text JSON expression. Derived table only: SELECT, no row.
    let query = format!(
        "SELECT CASE WHEN ({clause}) THEN 1 ELSE 0 END FROM (SELECT CAST(:document AS CHAR CHARACTER SET utf8mb4) AS payload, :owner AS probe_owner, :id AS probe_id) AS a072_shape_probe"
    );
    let value: u8 = sql
        .exec_first(
            query,
            params! {"document"=>document,"owner"=>OWNER,"id"=>ROLE_FIELD},
        )
        .ok()
        .flatten()?;
    match value {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn report(case: &str, group: &str, index: usize, value: Option<bool>) {
    let ok = value == Some(true);
    let error = value.is_none();
    println!("A072_SQL_SHAPE:case={case} group={group} index={index} ok={ok} error={error}");
}

fn generated_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[test]
#[ignore = "isolated SQL expression only; no game or database persistence"]
fn actual_a072_source_shape_predicate_only() {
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
    .unwrap_or_else(|_| panic!("isolated local SQL expression"));
    let tables: Vec<String> = sql
        .query("SHOW TABLES")
        .unwrap_or_else(|_| panic!("isolated schema metadata"));
    assert!(tables.is_empty());

    let exact = predicate();
    let root = split_top_level(exact, "AND");
    let festival = root
        .iter()
        .find(|clause| {
            clause.starts_with('(')
                && clause.contains("JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals'))=0")
        })
        .expect("exact source festival group");
    let mail = root
        .iter()
        .find(|clause| {
            clause.starts_with('(')
                && clause.contains("JSON_LENGTH(JSON_EXTRACT(payload,'$.Mails'))=0")
        })
        .expect("exact source mail group");
    let festival_parts = nonempty_branch(festival);
    let mail_parts = nonempty_branch(mail);
    let (empty, used) = expression_inputs();
    let mut verdict = true;
    for (case, doc) in [("empty", empty), ("used", used)] {
        let text = source_ascii(&doc);
        let full = evaluate(&mut sql, &text, exact);
        verdict &= full == Some(true);
        report(case, "full", 0, full);
        for (index, clause) in root.iter().enumerate() {
            let ok = evaluate(&mut sql, &text, clause);
            report(case, "root", index, ok);
        }
        if case == "used" {
            for (group, clauses) in [("festival", &festival_parts), ("mail", &mail_parts)] {
                for (index, clause) in clauses.iter().enumerate() {
                    let ok = evaluate(&mut sql, &text, clause);
                    report(case, group, index, ok);
                }
            }
        }
    }
    // Negative expression inputs only: not persisted or used as gameplay
    // state. The exact source value must not become a numeric string,
    // a different integer, or a fractional number.
    let (_, canonical_used) = expression_inputs();
    for (case, value) in [
        ("string", json!("5000000000")),
        ("other-integer", json!(5000000001i64)),
        ("fraction", json!(5000000000.5f64)),
    ] {
        let mut negative = canonical_used.clone();
        negative["BotGoldPool"] = value;
        let result = evaluate(&mut sql, &source_ascii(&negative), exact);
        let accepted = result == Some(true);
        let error = result.is_none();
        println!("A072_SQL_SHAPE_NEGATIVE:case={case} accepted={accepted} error={error}");
        verdict &= result == Some(false);
    }
    let tables: Vec<String> = sql
        .query("SHOW TABLES")
        .unwrap_or_else(|_| panic!("isolated schema metadata"));
    assert!(tables.is_empty());
    // Do not turn a failed source canonical SQL guard or accepted
    // non-source expression into a pass.
    assert!(
        verdict,
        "exact source canonical SQL predicate validation failed"
    );
}
