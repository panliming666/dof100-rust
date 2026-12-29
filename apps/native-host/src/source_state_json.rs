//! JsonNode.ToJsonString uses the framework's default JavaScript string
//! encoder, including escaped '+' in old protection dictionary keys. Keep
//! generated role strings compatible without normalizing CAS inputs.
use crate::store::StoreError;
use serde::Serialize;
use serde_json::{
    Value,
    ser::{CharEscape, CompactFormatter, Formatter},
};
use std::io::{self, Write};

struct SourceStrings;
impl Formatter for SourceStrings {
    fn write_string_fragment<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        value: &str,
    ) -> io::Result<()> {
        for character in value.chars() {
            if (' '..='~').contains(&character)
                && !matches!(character, '\'' | '&' | '+' | '<' | '>' | '`')
            {
                writer.write_all(&[character as u8])?;
            } else {
                let mut pair = [0; 2];
                for unit in character.encode_utf16(&mut pair) {
                    write!(writer, "\\u{unit:04X}")?;
                }
            }
        }
        Ok(())
    }
    fn write_char_escape<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        value: CharEscape,
    ) -> io::Result<()> {
        match value {
            CharEscape::Quote => writer.write_all(b"\\u0022"),
            CharEscape::AsciiControl(value) => write!(writer, "\\u{value:04X}"),
            other => CompactFormatter.write_char_escape(writer, other),
        }
    }
}
pub(crate) fn state(value: &Value) -> Result<String, StoreError> {
    let mut bytes = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, SourceStrings);
    value
        .serialize(&mut serializer)
        .map_err(|_| StoreError::InvalidRecord)?;
    String::from_utf8(bytes).map_err(|_| StoreError::InvalidRecord)
}
