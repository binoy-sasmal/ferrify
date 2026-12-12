use std::collections::HashSet;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};

use csv::{ByteRecord, ReaderBuilder, StringRecord};

const BOM: &[u8] = "\u{feff}".as_bytes();

pub struct Table {
    pub headers: StringRecord,
    pub rows: Vec<StringRecord>,
}

#[derive(Clone, Copy)]
struct Dialect {
    delimiter: u8,
    skip_initial_space: bool,
}

impl Table {
    pub fn load(path: &str, delimiter: Option<u8>) -> Result<Self, Box<dyn Error>> {
        let mut file = BufReader::new(File::open(path)?);
        let dialect = match delimiter {
            Some(delimiter) => Dialect {
                delimiter,
                skip_initial_space: false,
            },
            None => {
                let mut sample = Vec::new();
                (&mut file).take(1024 * 1024).read_to_end(&mut sample)?;
                file.seek(SeekFrom::Start(0))?;
                detect_dialect(&sample)
            }
        };
        Self::read(file, dialect)
    }

    fn read(mut file: impl BufRead, dialect: Dialect) -> Result<Self, Box<dyn Error>> {
        let prefix = csv_prefix(file.fill_buf()?);
        let mut reader = ReaderBuilder::new()
            .flexible(true)
            .delimiter(dialect.delimiter)
            .from_reader(prefix.chain(InitialSpace::new(file, dialect)));
        let mut headers = reader.headers()?.clone();
        if !prefix.is_empty() {
            headers = headers
                .iter()
                .enumerate()
                .map(|(index, field)| if index == 0 { &field[1..] } else { field })
                .collect();
        }
        if headers.is_empty() {
            return Err("expected a header row".into());
        }
        let unique: HashSet<_> = headers.iter().collect();
        if unique.len() != headers.len() {
            return Err("duplicate column headings are unsupported".into());
        }

        let mut rows = Vec::new();
        for item in reader.records() {
            let mut row = item?;
            if row.len() < headers.len() {
                return Err("a record has fewer fields than the header".into());
            }
            // Upstream zips the input record with the header, dropping surplus fields.
            row.truncate(headers.len());
            rows.push(row);
        }
        if rows.is_empty() {
            return Err("expected at least one data row".into());
        }
        Ok(Self { headers, rows })
    }
}

fn csv_prefix(bytes: &[u8]) -> &'static [u8] {
    // The pinned CLI opens UTF-8 as-is. Prevent csv from stripping U+FEFF or
    // interpreting a quote after it as the start of a quoted field.
    if bytes.starts_with(BOM) { b"x" } else { b"" }
}

fn detect_dialect(sample: &[u8]) -> Dialect {
    let mut best = None;
    for delimiter in [b',', b'\t', b';'] {
        let dialect = Dialect {
            delimiter,
            skip_initial_space: detect_initial_space(sample, delimiter),
        };
        let mut reader = ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(delimiter)
            .from_reader(csv_prefix(sample).chain(InitialSpace::new(sample, dialect)));
        let mut record = ByteRecord::new();
        if !matches!(reader.read_byte_record(&mut record), Ok(true)) || record.len() < 2 {
            continue;
        }
        let width = record.len();
        let mut checked = 0;
        let mut consistent = 0;
        while checked < 32 && matches!(reader.read_byte_record(&mut record), Ok(true)) {
            checked += 1;
            consistent += usize::from(record.len() == width);
        }
        let score = (consistent * 100 / checked.max(1), consistent);
        if best.is_none_or(|(previous, _)| score > previous) {
            best = Some((score, dialect));
        }
    }
    best.map_or(
        Dialect {
            delimiter: b',',
            skip_initial_space: false,
        },
        |(_, dialect)| dialect,
    )
}

fn detect_initial_space(sample: &[u8], delimiter: u8) -> bool {
    let mut field = Field::Start;
    let mut candidates = sample
        .iter()
        .copied()
        .skip_while(|byte| matches!(byte, b'\r' | b'\n'))
        .peekable();
    let mut saw_delimiter = false;
    while let Some(byte) = candidates.next() {
        if !matches!(field, Field::Quoted) {
            if matches!(byte, b'\r' | b'\n') {
                break;
            }
            if byte == delimiter {
                if candidates.peek() != Some(&b' ') {
                    return false;
                }
                saw_delimiter = true;
            }
        }
        if !matches!(field, Field::Start) || byte != b' ' {
            field.advance(byte, delimiter);
        }
    }
    saw_delimiter
}

#[derive(Clone, Copy)]
enum Field {
    Start,
    Bare,
    Quoted,
    QuoteEnd,
}

impl Field {
    fn advance(&mut self, byte: u8, delimiter: u8) {
        *self = match *self {
            Self::Start | Self::QuoteEnd if byte == b'"' => Self::Quoted,
            Self::Quoted if byte == b'"' => Self::QuoteEnd,
            Self::Quoted => Self::Quoted,
            _ if byte == delimiter || matches!(byte, b'\r' | b'\n') => Self::Start,
            _ => Self::Bare,
        };
    }
}

struct InitialSpace<R> {
    input: R,
    dialect: Dialect,
    field: Field,
}

impl<R> InitialSpace<R> {
    fn new(input: R, dialect: Dialect) -> Self {
        Self {
            input,
            dialect,
            field: Field::Start,
        }
    }
}

impl<R: Read> Read for InitialSpace<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.dialect.skip_initial_space || buffer.is_empty() {
            return self.input.read(buffer);
        }
        loop {
            let count = self.input.read(buffer)?;
            if count == 0 {
                return Ok(0);
            }
            let mut kept = 0;
            for index in 0..count {
                let byte = buffer[index];
                if matches!(self.field, Field::Start) && byte == b' ' {
                    continue;
                }
                self.field.advance(byte, self.dialect.delimiter);
                buffer[kept] = byte;
                kept += 1;
            }
            if kept > 0 {
                return Ok(kept);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_only_initial_space_and_tracks_quotes_across_buffers() {
        let input = b"id, name, note\n1, \"x \"\" y\", \"a\n b\"\n2, z , kept \n";
        let dialect = detect_dialect(input);
        assert_eq!(dialect.delimiter, b',');
        assert!(dialect.skip_initial_space);
        let mut read = InitialSpace::new(input.as_slice(), dialect);
        let mut bytes = Vec::new();
        let mut byte = [0];
        while read.read(&mut byte).unwrap() > 0 {
            bytes.extend_from_slice(&byte);
        }
        assert_eq!(
            bytes,
            b"id,name,note\n1,\"x \"\" y\",\"a\n b\"\n2,z ,kept \n"
        );
    }

    #[test]
    fn identifies_tab_despite_commas_inside_quoted_fields() {
        let input = b"id\tname\n1\t\"left, right\"\n2\t\"two, three\"\n";
        let dialect = detect_dialect(input);
        assert_eq!(dialect.delimiter, b'\t');
        assert!(!dialect.skip_initial_space);
    }

    #[test]
    fn preserves_bom_and_the_literal_quotes_that_follow_it() {
        let dialect = Dialect {
            delimiter: b',',
            skip_initial_space: false,
        };
        for (input, header) in [
            ("\u{feff}id,value\n001,yes\n", "\u{feff}id"),
            ("\u{feff}\"id\",value\n001,yes\n", "\u{feff}\"id\""),
        ] {
            let table = Table::read(input.as_bytes(), dialect).unwrap();
            assert_eq!(table.headers.iter().collect::<Vec<_>>(), [header, "value"]);
        }
    }

    #[test]
    fn detects_leading_space_when_a_header_contains_a_quoted_delimiter() {
        for (input, headers) in [
            (
                b"id, \"last,first\"\n1, \"Alice,A\"\n".as_slice(),
                ["id", "last,first"],
            ),
            (
                b"\"id,num\", value\n\"001,1\", Alice\n".as_slice(),
                ["id,num", "value"],
            ),
        ] {
            let dialect = detect_dialect(input);
            assert!(dialect.skip_initial_space);
            let table = Table::read(input, dialect).unwrap();
            assert_eq!(table.headers.iter().collect::<Vec<_>>(), headers);
        }
    }
}
