use std::collections::HashSet;
use std::error::Error;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

use csv::{ByteRecord, ReaderBuilder, StringRecord};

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
        let mut file = File::open(path)?;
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
        let mut reader = ReaderBuilder::new()
            .flexible(true)
            .delimiter(dialect.delimiter)
            .from_reader(InitialSpace::new(file, dialect));
        let headers = reader.headers()?.clone();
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

fn detect_dialect(sample: &[u8]) -> Dialect {
    let first_line = sample
        .split(|byte| matches!(byte, b'\r' | b'\n'))
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let mut best = None;
    for delimiter in [b',', b'\t', b';'] {
        let occurrences = first_line.iter().filter(|&&byte| byte == delimiter).count();
        let followed_by_space = first_line
            .windows(2)
            .filter(|pair| *pair == [delimiter, b' '])
            .count();
        let dialect = Dialect {
            delimiter,
            skip_initial_space: occurrences > 0 && occurrences == followed_by_space,
        };
        let mut reader = ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(delimiter)
            .from_reader(InitialSpace::new(sample, dialect));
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

#[derive(Clone, Copy)]
enum Field {
    Start,
    Bare,
    Quoted,
    QuoteEnd,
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
                let boundary = byte == self.dialect.delimiter || matches!(byte, b'\r' | b'\n');
                self.field = match self.field {
                    Field::Start | Field::QuoteEnd if byte == b'"' => Field::Quoted,
                    Field::Quoted if byte == b'"' => Field::QuoteEnd,
                    Field::Quoted => Field::Quoted,
                    _ if boundary => Field::Start,
                    _ => Field::Bare,
                };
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
}
