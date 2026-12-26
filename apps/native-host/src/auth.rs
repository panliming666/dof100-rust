use crate::store::{AccountRepository, StoreError};
use base64::{Engine, engine::general_purpose::STANDARD};
use pbkdf2::pbkdf2_hmac;
use serde_json::Value;
use sha2::Sha256;
use std::sync::{Arc, Mutex};
use subtle::ConstantTimeEq;

/// Credentials deliberately do not implement Debug or serialization.
pub struct Credentials {
    pub account: String,
    password: String,
    mac: String,
}

pub fn parse_credentials(body: &[u8]) -> Result<Credentials, &'static str> {
    let value: Value = serde_json::from_slice(body).map_err(|_| "bad json")?;
    let object = value.as_object().ok_or("bad json")?;
    let string = |name| object.get(name).and_then(Value::as_str).unwrap_or("");
    let account = string("account").trim();
    if account.is_empty()
        || account.len() > 30
        || !account.bytes().all(|b| (b'!'..=b'~').contains(&b))
    {
        return Err("bad account");
    }
    let password = string("password");
    // C# String.Length counts UTF-16 code units, not Unicode scalars or UTF-8 bytes.
    if password.is_empty() || password.encode_utf16().count() > 64 {
        return Err("password required");
    }
    Ok(Credentials {
        account: account.to_owned(),
        password: password.to_owned(),
        mac: string("mac").to_owned(),
    })
}

pub fn normalize_mac(mac: &str) -> String {
    let key: String = mac
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !matches!(c, ':' | '-' | '.'))
        .collect();
    if key.len() == 12 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
        key
    } else {
        String::new()
    }
}

pub fn hash_csharp_password(password: &str) -> Result<String, StoreError> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|_| StoreError::Unavailable)?;
    let mut derived = [0; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, 100_000, &mut derived);
    Ok(format!(
        "pbkdf2-sha256$100000${}${}",
        STANDARD.encode(salt),
        STANDARD.encode(derived)
    ))
}

pub fn check_csharp_password(password: &str, stored: Option<&str>) -> Result<bool, StoreError> {
    let Some(stored) = stored.filter(|s| !s.is_empty()) else {
        return Ok(false);
    };
    let parts: Vec<_> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2-sha256" {
        return Ok(false);
    }
    // C# dev always uses 100000 iterations; the stored textual count is not consulted.
    let decode = |s: &str| {
        STANDARD
            .decode(
                s.bytes()
                    .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                    .collect::<Vec<_>>(),
            )
            .map_err(|_| StoreError::InvalidRecord)
    };
    let salt = decode(parts[2])?;
    let expected = decode(parts[3])?;
    let mut actual = [0; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, 100_000, &mut actual);
    Ok(bool::from(actual.as_slice().ct_eq(&expected)))
}

struct PendingLogin {
    account: String,
    mac: String,
    expires_ms: u64,
}

/// One shared registry for HTTP and game connections. Only verified login creates entries.
/// This is the C# legacy device-report path; process/bridge ownership is a separate path.
#[derive(Default)]
pub struct PendingLogins {
    entries: Mutex<Vec<PendingLogin>>,
}
impl PendingLogins {
    fn grant_verified(&self, account: &str, mac: String, now_ms: u64) -> Result<(), StoreError> {
        let mut entries = self.entries.lock().map_err(|_| StoreError::Unavailable)?;
        entries.retain(|e| e.expires_ms > now_ms && !(e.account == account && e.mac == mac));
        let expires_ms = now_ms
            .checked_add(300_000)
            .ok_or(StoreError::InvalidRecord)?;
        entries.push(PendingLogin {
            account: account.to_owned(),
            mac,
            expires_ms,
        });
        Ok(())
    }
    pub fn take(
        &self,
        report: &str,
        requested_account: Option<&str>,
        now_ms: u64,
    ) -> Result<Option<String>, StoreError> {
        let key = normalize_mac(report);
        if key.is_empty() {
            return Ok(None);
        }
        let mut entries = self.entries.lock().map_err(|_| StoreError::Unavailable)?;
        entries.retain(|e| e.expires_ms > now_ms);
        let matches: Vec<_> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.mac == key)
            .map(|(i, _)| i)
            .collect();
        if matches.len() != 1 {
            return Ok(None);
        }
        let index = matches[0];
        if requested_account.is_some_and(|account| account != entries[index].account) {
            return Ok(None);
        }
        Ok(Some(entries.remove(index).account))
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AuthReply {
    pub status: u16,
    pub body: Vec<u8>,
}

// Match System.Text.Json's default BasicLatin/HTML-sensitive string encoding
// for these fixed authentication response objects, retaining source key order.
fn quoted(value: &str) -> String {
    let mut text = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            '\u{8}' => text.push_str("\\b"),
            '\u{c}' => text.push_str("\\f"),
            c if (' '..='~').contains(&c)
                && !matches!(c, '"' | '\'' | '<' | '>' | '&' | '+' | '`') =>
            {
                text.push(c)
            }
            c => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    text.push_str(&format!("\\u{unit:04X}"));
                }
            }
        }
    }
    text.push('"');
    text
}
impl AuthReply {
    pub fn error(status: u16, message: &str) -> Self {
        Self {
            status,
            body: format!("{{\"ok\":false,\"error\":{}}}", quoted(message)).into_bytes(),
        }
    }
    fn success(account: &str) -> Self {
        Self {
            status: 200,
            body: format!("{{\"ok\":true,\"account\":{}}}", quoted(account)).into_bytes(),
        }
    }
}

pub struct AuthService<R> {
    repository: Arc<R>,
    pending: Arc<PendingLogins>,
}
impl<R: AccountRepository> AuthService<R> {
    pub fn new(repository: Arc<R>, pending: Arc<PendingLogins>) -> Self {
        Self {
            repository,
            pending,
        }
    }
    pub fn register(&self, body: &[u8], now_seconds: i64) -> Result<AuthReply, StoreError> {
        let credentials = match parse_credentials(body) {
            Ok(c) => c,
            Err(e) => return Ok(AuthReply::error(400, e)),
        };
        if self.repository.account(&credentials.account)?.is_some() {
            return Ok(AuthReply::error(409, "账号已存在，请直接登录"));
        }
        let hash = hash_csharp_password(&credentials.password)?;
        if !self
            .repository
            .create_account(&credentials.account, &hash, now_seconds)?
        {
            return Ok(AuthReply::error(409, "账号已存在，请直接登录"));
        }
        Ok(AuthReply::success(&credentials.account))
    }
    pub fn login(&self, body: &[u8], now_ms: u64) -> Result<AuthReply, StoreError> {
        let credentials = match parse_credentials(body) {
            Ok(c) => c,
            Err(e) => return Ok(AuthReply::error(400, e)),
        };
        let mac = normalize_mac(&credentials.mac);
        if mac.is_empty() {
            return Ok(AuthReply::error(400, "需要本机 MAC，请更新登录器"));
        }
        let Some(account) = self.repository.account(&credentials.account)? else {
            return Ok(AuthReply::error(401, "账号不存在，请先注册"));
        };
        if !check_csharp_password(&credentials.password, account.password_hash.as_deref())? {
            return Ok(AuthReply::error(401, "密码不对"));
        }
        self.pending
            .grant_verified(&credentials.account, mac, now_ms)?;
        Ok(AuthReply::success(&credentials.account))
    }
}
