//! Detached preference-document planner for the current role only.
//!
//! Source: C# fd72e699 `GameServer.Shortcuts.cs` ReadGearPreferences and
//! HandleShortcutAsync's **settings/disjointsettings** branch. No shortcut
//! operation, request dispatcher, session authority, file import or SQL write.
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::HashMap, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreferenceKind {
    Sale,
    Disjoint,
}

impl PreferenceKind {
    pub const fn document_key(self) -> &'static str {
        match self {
            Self::Sale => "gear-preferences-shortcut-sale.json",
            Self::Disjoint => "gear-preferences-shortcut-disjoint.json",
        }
    }

    const fn version(self) -> i32 {
        match self {
            Self::Sale => 2,
            Self::Disjoint => 3,
        }
    }

    const fn default_mask(self) -> u8 {
        match self {
            Self::Sale => 3,
            Self::Disjoint => 15,
        }
    }
}

/// Keep the original dictionary's insertion order; alias and repeated integer
/// keys replace the value in place. Validate types on *every* decoded property
/// before the source's final key/value-range validation.
#[derive(Debug, Default)]
struct Document(Vec<(i32, i32)>);

impl Document {
    fn insert(&mut self, role: i32, mask: i32) {
        if let Some((_, value)) = self.0.iter_mut().find(|(key, _)| *key == role) {
            *value = mask;
        } else {
            self.0.push((role, mask));
        }
    }

    fn get(&self, role: i32) -> Option<u8> {
        self.0.iter().find_map(|(key, value)| {
            (*key == role).then(|| u8::try_from(*value).expect("validated quality preference"))
        })
    }
}

impl<'de> Deserialize<'de> for Document {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Dictionary;
        impl<'de> Visitor<'de> for Dictionary {
            type Value = Document;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("integer quality preference dictionary")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Document, M::Error> {
                let mut result = Document::default();
                let mut indices = HashMap::<i32, usize>::new();
                while let Some((key, value)) = map.next_entry::<String, i32>()? {
                    let key = key.parse::<i32>().map_err(M::Error::custom)?;
                    if let Some(index) = indices.get(&key) {
                        result.0[*index].1 = value;
                    } else {
                        indices.insert(key, result.0.len());
                        result.0.push((key, value));
                    }
                }
                if result
                    .0
                    .iter()
                    .any(|(role, mask)| *role <= 0 || !(0..=255).contains(mask))
                {
                    return Err(M::Error::custom("invalid role or mask"));
                }
                Ok(result)
            }
        }
        deserializer.deserialize_map(Dictionary)
    }
}

impl Serialize for Document {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Edit {
    Read,
    Save { mask: i32, previous: Option<i32> },
}

/// A save is only a replacement-document plan, not a successful commit. It is
/// internal storage data: the complete document must not be returned to users.
#[derive(Eq, PartialEq)]
pub enum Plan {
    Character,
    Version,
    Preferences,
    Invalid,
    Stale,
    Settings {
        role: i32,
        mask: u8,
        defaults: bool,
    },
    Write {
        role: i32,
        mask: u8,
        document: Vec<u8>,
    },
}

// A complete native document contains sibling roles. Diagnostics must never
// print that content, even if this internal plan is formatted by a caller.
impl fmt::Debug for Plan {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character => formatter.write_str("Character"),
            Self::Version => formatter.write_str("Version"),
            Self::Preferences => formatter.write_str("Preferences"),
            Self::Invalid => formatter.write_str("Invalid"),
            Self::Stale => formatter.write_str("Stale"),
            Self::Settings {
                role,
                mask,
                defaults,
            } => formatter
                .debug_struct("Settings")
                .field("role", role)
                .field("mask", mask)
                .field("defaults", defaults)
                .finish(),
            Self::Write { role, mask, .. } => formatter
                .debug_struct("Write")
                .field("role", role)
                .field("mask", mask)
                .field("document", &"[redacted]")
                .finish(),
        }
    }
}

/// `current_role` must be established by the existing trusted local caller,
/// not derived from a request field. The planner never establishes authority.
/// The caller supplies the exact document for `kind`, and whether the old file
/// exists (only relevant for a missing native document). It must serialize
/// read/plan/save under the existing settings transaction boundary.
pub fn plan(
    kind: PreferenceKind,
    current_role: i32,
    requested_role: i32,
    version: Option<i32>,
    saved: Option<&[u8]>,
    legacy_file_exists: bool,
    edit: Edit,
) -> Plan {
    if current_role <= 0 || current_role != requested_role {
        return Plan::Character;
    }
    if version != Some(kind.version()) {
        return Plan::Version;
    }
    let mut document = match saved {
        Some(bytes) => match serde_json::from_slice::<Document>(bytes) {
            Ok(document) => document,
            Err(_) => return Plan::Preferences,
        },
        None if legacy_file_exists => return Plan::Preferences,
        None => Document::default(),
    };
    let existing = document.get(current_role);
    let defaults = kind == PreferenceKind::Disjoint && existing.is_none();
    let mask = existing.unwrap_or(kind.default_mask());
    match edit {
        Edit::Read => Plan::Settings {
            role: current_role,
            mask,
            defaults,
        },
        Edit::Save {
            mask: requested,
            previous,
        } => {
            let Ok(requested) = u8::try_from(requested) else {
                return Plan::Invalid;
            };
            let Some(previous) = previous else {
                return Plan::Invalid;
            };
            let expected = if defaults { -1 } else { i32::from(mask) };
            if previous != expected {
                return Plan::Stale;
            }
            // The source writes even a same-value explicit save; zero stays zero.
            document.insert(current_role, i32::from(requested));
            match serde_json::to_vec(&document) {
                Ok(document) => Plan::Write {
                    role: current_role,
                    mask: requested,
                    document,
                },
                Err(_) => Plan::Preferences,
            }
        }
    }
}
