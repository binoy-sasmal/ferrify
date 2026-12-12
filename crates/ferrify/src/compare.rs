use std::collections::BTreeMap;
use std::fmt;

use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

use crate::config::Mode;
use crate::evidence::Observation;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difference {
    pub field: String,
    pub detail: String,
}

pub fn compare(expected: &Observation, actual: &Observation, mode: Mode) -> Vec<Difference> {
    let mut differences = Vec::new();
    if expected.termination != actual.termination {
        differences.push(Difference {
            field: "termination".into(),
            detail: format!(
                "expected {:?}, got {:?}",
                expected.termination, actual.termination
            ),
        });
    }
    let stdout_difference = match mode {
        Mode::Exact => bytes_difference(&expected.stdout, &actual.stdout),
        Mode::Json => json_difference(&expected.stdout, &actual.stdout),
    };
    for (field, detail) in [
        ("stdout", stdout_difference),
        ("stderr", bytes_difference(&expected.stderr, &actual.stderr)),
    ] {
        if let Some(detail) = detail {
            differences.push(Difference {
                field: field.into(),
                detail,
            });
        }
    }
    differences
}

fn bytes_difference(expected: &[u8], actual: &[u8]) -> Option<String> {
    if expected == actual {
        return None;
    }
    let offset = expected
        .iter()
        .zip(actual)
        .position(|(left, right)| left != right)
        .unwrap_or(expected.len().min(actual.len()));
    let context = |bytes: &[u8]| {
        bytes[offset..bytes.len().min(offset + 12)]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    Some(format!(
        "byte {offset}: expected [{}] ({} bytes), got [{}] ({} bytes)",
        context(expected),
        expected.len(),
        context(actual),
        actual.len()
    ))
}

// Borrow raw number tokens so large or precise values never round to equality.
#[derive(Debug, PartialEq, Eq)]
enum Json<'a> {
    Null,
    Bool(bool),
    Number(&'a str),
    String(String),
    Array(Vec<Json<'a>>),
    Object(BTreeMap<String, Json<'a>>),
}

struct Members<'a>(BTreeMap<String, &'a RawValue>);

impl<'de> Deserialize<'de> for Members<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;
        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = Members<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object with unique keys")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut access: M) -> Result<Self::Value, M::Error> {
                let mut members = BTreeMap::new();
                while let Some((key, value)) = access.next_entry::<String, &RawValue>()? {
                    if members.insert(key, value).is_some() {
                        return Err(M::Error::custom("duplicate JSON object key"));
                    }
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(ObjectVisitor)
    }
}

fn parse_json(bytes: &[u8]) -> anyhow::Result<Json<'_>> {
    let raw: &RawValue = serde_json::from_slice(bytes)?;
    parse_token(raw, 0)
}

fn parse_token(value: &RawValue, depth: usize) -> anyhow::Result<Json<'_>> {
    anyhow::ensure!(depth < 128, "JSON nesting limit exceeded");
    let token = value.get();
    Ok(match token.as_bytes()[0] {
        b'n' => Json::Null,
        b't' => Json::Bool(true),
        b'f' => Json::Bool(false),
        b'"' => Json::String(serde_json::from_str(token)?),
        b'[' => Json::Array(
            serde_json::from_str::<Vec<&RawValue>>(token)?
                .into_iter()
                .map(|item| parse_token(item, depth + 1))
                .collect::<anyhow::Result<_>>()?,
        ),
        b'{' => Json::Object(
            serde_json::from_str::<Members<'_>>(token)?
                .0
                .into_iter()
                .map(|(key, item)| Ok((key, parse_token(item, depth + 1)?)))
                .collect::<anyhow::Result<_>>()?,
        ),
        _ => Json::Number(token),
    })
}

fn json_difference(expected: &[u8], actual: &[u8]) -> Option<String> {
    match (parse_json(expected), parse_json(actual)) {
        (Err(error), _) => Some(format!("invalid reference JSON: {error}")),
        (_, Err(error)) => Some(format!("invalid candidate JSON: {error}")),
        (Ok(expected), Ok(actual)) => first_json_difference(&expected, &actual, ""),
    }
}

fn first_json_difference(expected: &Json<'_>, actual: &Json<'_>, path: &str) -> Option<String> {
    let location = if path.is_empty() { "/" } else { path };
    match (expected, actual) {
        (Json::Array(left), Json::Array(right)) => {
            if left.len() != right.len() {
                return Some(format!(
                    "JSON array length at {location}: expected {}, got {}",
                    left.len(),
                    right.len()
                ));
            }
            left.iter()
                .zip(right)
                .enumerate()
                .find_map(|(index, (left, right))| {
                    first_json_difference(left, right, &format!("{path}/{index}"))
                })
        }
        (Json::Object(left), Json::Object(right)) => {
            for (key, left) in left {
                let key_path = member_path(key, path);
                let Some(right) = right.get(key) else {
                    return Some(format!("missing JSON member at {key_path}"));
                };
                if let Some(difference) = first_json_difference(left, right, &key_path) {
                    return Some(difference);
                }
            }
            right
                .keys()
                .find(|key| !left.contains_key(*key))
                .map(|key| format!("unexpected JSON member at {}", member_path(key, path)))
        }
        _ if expected == actual => None,
        _ => Some(format!(
            "JSON value or type differs at {location}: expected {}, got {}",
            json_preview(expected),
            json_preview(actual)
        )),
    }
}

fn member_path(key: &str, path: &str) -> String {
    let key = preview_text(key).replace('~', "~0").replace('/', "~1");
    format!("{path}/{key}")
}

fn preview_text(text: &str) -> String {
    let mut chars = text.chars();
    let mut preview: String = chars.by_ref().take(80).collect();
    if chars.next().is_some() {
        preview.push('…');
    }
    preview
}

fn json_preview(value: &Json<'_>) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => preview_text(value),
        Json::String(value) => format!("{:?}", preview_text(value)),
        Json::Array(values) => format!("array ({} items)", values.len()),
        Json::Object(members) => format!("object ({} members)", members.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_comparison_reports_whitespace_and_invalid_utf8() {
        assert!(
            bytes_difference(b"a \n", b"a\n")
                .unwrap()
                .contains("byte 1")
        );
        assert!(bytes_difference(&[0xff], &[0xfe]).unwrap().contains("ff"));
        assert_eq!(bytes_difference(&[0xff, 0x00], &[0xff, 0x00]), None);
        assert!(bytes_difference(b"a", b"ab").unwrap().contains("byte 1"));
    }

    #[test]
    fn json_accepts_object_reordering_and_equivalent_escapes() {
        assert_eq!(
            json_difference(
                br#"{"z":"a","x":{"k":1,"j":true}}"#,
                br#"{ "x":{"j": true,"k":1}, "z":"\u0061" }"#
            ),
            None
        );
    }

    #[test]
    fn json_rejects_reordered_arrays_changed_types_and_rounded_numbers() {
        for (expected, actual) in [
            ("[2,1]", "[1,2]"),
            ("[2]", "[2,2]"),
            (r#"{"x":2}"#, r#"{"x":"2"}"#),
            ("9007199254740992.0", "9007199254740993.0"),
            ("1", "1.0"),
        ] {
            assert!(json_difference(expected.as_bytes(), actual.as_bytes()).is_some());
        }
    }

    #[test]
    fn json_rejects_invalid_input_even_when_identical() {
        for invalid in ["x", "1e", "true false", r#"{"a":1,"\u0061":2}"#] {
            assert!(json_difference(invalid.as_bytes(), invalid.as_bytes()).is_some());
        }
    }
}
