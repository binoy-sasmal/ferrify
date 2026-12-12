// Rust implementation of diff results and text rendering for csv-diff 1.2.
use std::collections::{HashMap, hash_map::Entry};
use std::fmt::Write as _;

use csv::StringRecord;
use serde::{Serialize, Serializer, ser::SerializeMap};

use crate::table::Table;

#[derive(PartialEq, Eq, Hash)]
enum Identity<'a> {
    Key(&'a str),
    WholeRow(Box<[(&'a str, &'a str)]>),
}

enum KeyColumns {
    Key(usize),
    WholeRow(Vec<usize>),
}

impl KeyColumns {
    fn new(headers: &StringRecord, key: Option<&str>) -> Result<Self, String> {
        if let Some(key) = key {
            let position = headers
                .iter()
                .position(|name| name == key)
                .ok_or_else(|| format!("key column {key:?} is absent"))?;
            return Ok(Self::Key(position));
        }
        let mut order: Vec<_> = (0..headers.len()).collect();
        order.sort_unstable_by(|&left, &right| headers[left].cmp(&headers[right]));
        Ok(Self::WholeRow(order))
    }

    fn identity<'a>(&self, row: Row<'a>) -> Identity<'a> {
        match self {
            Self::Key(index) => Identity::Key(&row.values[*index]),
            Self::WholeRow(indices) => Identity::WholeRow(
                indices
                    .iter()
                    .map(|&index| (&row.headers[index], &row.values[index]))
                    .collect(),
            ),
        }
    }
}

struct IndexedRows<'a> {
    columns: KeyColumns,
    positions: HashMap<Identity<'a>, usize>,
    headers: &'a StringRecord,
    rows: Vec<&'a StringRecord>,
}

impl<'a> IndexedRows<'a> {
    fn new(table: &'a Table, key: Option<&str>) -> Result<Self, String> {
        let columns = KeyColumns::new(&table.headers, key)?;
        let mut positions = HashMap::with_capacity(table.rows.len());
        let mut rows = Vec::with_capacity(table.rows.len());
        for values in &table.rows {
            let row = Row {
                headers: &table.headers,
                values,
            };
            match positions.entry(columns.identity(row)) {
                Entry::Occupied(entry) => rows[*entry.get()] = values,
                Entry::Vacant(entry) => {
                    entry.insert(rows.len());
                    rows.push(values);
                }
            }
        }
        Ok(Self {
            columns,
            positions,
            headers: &table.headers,
            rows,
        })
    }

    fn get(&self, identity: &Identity<'_>) -> Option<Row<'a>> {
        self.positions.get(identity).map(|&index| Row {
            headers: self.headers,
            values: self.rows[index],
        })
    }

    fn ordered(&self) -> impl Iterator<Item = Row<'a>> {
        self.rows.iter().map(|&values| Row {
            headers: self.headers,
            values,
        })
    }
}

#[derive(Clone, Copy)]
struct Row<'a> {
    headers: &'a StringRecord,
    values: &'a StringRecord,
}

impl Row<'_> {
    fn fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers.iter().zip(self.values.iter())
    }
}

impl Serialize for Row<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.fields())
    }
}

struct Fields<'a>(Vec<(&'a str, [&'a str; 2])>);

impl Serialize for Fields<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (field, values) in &self.0 {
            map.serialize_entry(field, values)?;
        }
        map.end()
    }
}

#[derive(Serialize)]
struct Changed<'a> {
    key: &'a str,
    changes: Fields<'a>,
}

#[derive(Default, Serialize)]
pub struct Difference<'a> {
    added: Vec<Row<'a>>,
    removed: Vec<Row<'a>>,
    changed: Vec<Changed<'a>>,
    columns_added: Vec<&'a str>,
    columns_removed: Vec<&'a str>,
}

pub fn compare<'a>(
    previous: &'a Table,
    current: &'a Table,
    key: Option<&str>,
) -> Result<Difference<'a>, String> {
    let previous_columns: HashMap<_, _> = previous
        .headers
        .iter()
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect();
    let current_columns: HashMap<_, _> = current
        .headers
        .iter()
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect();
    let shared_columns: Vec<_> = previous
        .headers
        .iter()
        .enumerate()
        .filter_map(|(index, name)| current_columns.get(name).map(|&other| (name, index, other)))
        .collect();
    let mut result = Difference {
        columns_added: current
            .headers
            .iter()
            .filter(|name| !previous_columns.contains_key(name))
            .collect(),
        columns_removed: previous
            .headers
            .iter()
            .filter(|name| !current_columns.contains_key(name))
            .collect(),
        ..Difference::default()
    };

    let previous = IndexedRows::new(previous, key)?;
    let current = IndexedRows::new(current, key)?;
    for row in current.ordered() {
        let identity = current.columns.identity(row);
        let Some(old) = previous.get(&identity) else {
            result.added.push(row);
            continue;
        };
        if let Identity::Key(id) = identity {
            let changes: Vec<_> = shared_columns
                .iter()
                .filter_map(|&(name, previous, current)| {
                    let values = [&old.values[previous], &row.values[current]];
                    (values[0] != values[1]).then_some((name, values))
                })
                .collect();
            if !changes.is_empty() {
                result.changed.push(Changed {
                    key: id,
                    changes: Fields(changes),
                });
            }
        }
    }
    for row in previous.ordered() {
        if !current
            .positions
            .contains_key(&previous.columns.identity(row))
        {
            result.removed.push(row);
        }
    }
    Ok(result)
}

impl Difference<'_> {
    pub fn text(&self, key: Option<&str>, singular: &str, plural: &str) -> String {
        let count = |len, singular, plural, action| {
            let noun = if len == 1 { singular } else { plural };
            format!("{len} {noun} {action}")
        };
        let mut sections = Vec::new();
        for (names, label) in [
            (&self.columns_added, "added"),
            (&self.columns_removed, "removed"),
        ] {
            if !names.is_empty() {
                let mut names = names.clone();
                names.sort_unstable();
                let heading = count(names.len(), "column", "columns", label);
                let body = names
                    .iter()
                    .map(|name| format!("  {name}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                sections.push((heading, body, true));
            }
        }
        if !self.changed.is_empty() {
            let heading = count(self.changed.len(), singular, plural, "changed");
            let mut rows = Vec::new();
            for entry in &self.changed {
                let label = key.expect("changed rows require a key column");
                let mut body = format!("  {label}: {}", entry.key);
                for (field, [before, after]) in &entry.changes.0 {
                    write!(body, "\n    {field}: \"{before}\" => \"{after}\"")
                        .expect("writing to a String is infallible");
                }
                rows.push(body);
            }
            sections.push((heading, rows.join("\n\n"), false));
        }
        for (rows, label) in [(&self.added, "added"), (&self.removed, "removed")] {
            if !rows.is_empty() {
                let heading = count(rows.len(), singular, plural, label);
                let body = rows
                    .iter()
                    .map(|row| {
                        row.fields()
                            .map(|(name, value)| format!("  {name}: {value}"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n");
                sections.push((heading, body, false));
            }
        }

        let headings = sections
            .iter()
            .map(|(heading, _, _)| heading.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let multiple = sections.len() > 1;
        let mut text = headings;
        for (heading, body, column) in sections {
            if multiple || column {
                write!(text, "\n\n{heading}").expect("writing to a String is infallible");
            }
            write!(text, "\n\n{body}").expect("writing to a String is infallible");
        }
        // The reference applies Python str.strip to the complete text before printing it.
        text.trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, '\u{001c}'..='\u{001f}'))
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(headers: &[&str], rows: &[&[&str]]) -> Table {
        Table {
            headers: headers.iter().collect(),
            rows: rows.iter().map(|row| row.iter().collect()).collect(),
        }
    }

    #[test]
    fn duplicate_key_uses_last_value_in_first_position() {
        let previous = table(&["id", "value"], &[&["one", "old"], &["two", "old"]]);
        let current = table(
            &["id", "value"],
            &[&["one", "lost"], &["two", "new"], &["one", "kept"]],
        );
        let diff = compare(&previous, &current, Some("id")).unwrap();
        assert_eq!(
            diff.changed.iter().map(|row| row.key).collect::<Vec<_>>(),
            ["one", "two"]
        );
        assert_eq!(diff.changed[0].changes.0, [("value", ["old", "kept"])]);
    }

    #[test]
    fn whole_row_identity_collapses_duplicates_across_header_order() {
        let previous = table(&["id", "value"], &[&["one", "old"], &["two", "same"]]);
        let current = table(
            &["value", "id"],
            &[&["same", "two"], &["new", "one"], &["same", "two"]],
        );
        let diff = compare(&previous, &current, None).unwrap();
        assert!(diff.changed.is_empty());
        assert_eq!(diff.added.len(), 1);
        assert_eq!(diff.removed.len(), 1);
        assert_eq!(
            diff.removed[0].fields().collect::<Vec<_>>(),
            [("id", "one"), ("value", "old")]
        );
    }

    #[test]
    fn single_column_section_keeps_the_repeated_heading() {
        let previous = table(&["id"], &[&["one"]]);
        let current = table(&["id", "extra"], &[&["one", "new"]]);
        let diff = compare(&previous, &current, Some("id")).unwrap();
        assert_eq!(
            diff.text(Some("id"), "row", "rows"),
            "1 column added\n\n1 column added\n\n  extra"
        );
    }
}
