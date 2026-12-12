// Help text and diagnostics adapted from Simon Willison's Apache-2.0 csv-diff 1.2.
use std::fs;
use std::io;
use std::path::Path;

const USAGE: &str = "Usage: csv-diff [OPTIONS] PREVIOUS CURRENT";
const HELP: &str = concat!(
    "Usage: csv-diff [OPTIONS] PREVIOUS CURRENT\n\n",
    "  Diff two CSV or JSON files\n\n",
    "Options:\n",
    "  --version                Show the version and exit.\n",
    "  --key TEXT               Column to use as a unique ID for each row\n",
    "  --format [csv|tsv|json]  Explicitly specify input format (csv, tsv, json)\n",
    "                           instead of auto-detecting\n",
    "  --json                   Output changes as JSON\n",
    "  --singular TEXT          Singular word to use, e.g. 'tree' for '1 tree'\n",
    "  --plural TEXT            Plural word to use, e.g. 'trees' for '2 trees'\n",
    "  --show-unchanged         Show unchanged fields for rows with at least one\n",
    "                           change\n",
    "  --extra <TEXT TEXT>...   key: format string - define extra fields to display\n",
    "  --help                   Show this message and exit.\n",
);

pub enum Command {
    Print(&'static str),
    Diff(Options),
}

pub struct Options {
    pub previous: String,
    pub current: String,
    pub key: Option<String>,
    pub delimiter: Option<u8>,
    pub json: bool,
    pub singular: String,
    pub plural: String,
}

pub struct UsageError {
    message: String,
    banner: bool,
}

impl UsageError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            banner: true,
        }
    }

    fn syntax(message: String) -> Self {
        Self {
            message,
            banner: false,
        }
    }

    pub fn render(&self) -> String {
        let banner = if self.banner {
            format!("{USAGE}\nTry 'csv-diff --help' for help.\n\n")
        } else {
            String::new()
        };
        format!("{banner}Error: {}", self.message)
    }
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, UsageError> {
    let mut args = args.into_iter();
    let mut files = Vec::new();
    let mut key = None;
    let mut format = None;
    let mut json = false;
    let mut singular = None;
    let mut plural = None;
    let mut unsupported = None;
    let mut print = None;
    while let Some(arg) = args.next() {
        if arg == "--" {
            files.extend(args);
            break;
        }
        if arg == "-" || !arg.starts_with('-') {
            files.push(arg);
            continue;
        }
        let (option, attached) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(option, value)| {
                (option, Some(value.to_owned()))
            });
        match option {
            "--key" | "--format" | "--singular" | "--plural" => {
                let value = attached.or_else(|| args.next()).ok_or_else(|| {
                    UsageError::syntax(format!("Option '{option}' requires an argument."))
                })?;
                match option {
                    "--key" => key = Some(value),
                    "--format" => format = Some(value),
                    "--singular" => singular = Some(value),
                    _ => plural = Some(value),
                }
            }
            "--help" | "--version" | "--json" | "--show-unchanged" => {
                if attached.is_some() {
                    return Err(UsageError::syntax(format!(
                        "Option '{option}' does not take a value."
                    )));
                }
                match option {
                    "--help" => {
                        print.get_or_insert(HELP);
                    }
                    "--version" => {
                        print.get_or_insert("csv-diff, version 1.2\n");
                    }
                    "--json" => json = true,
                    _ => {
                        unsupported.get_or_insert(option.to_owned());
                    }
                }
            }
            "--extra" => {
                let first = attached.or_else(|| args.next());
                if first.is_none() || args.next().is_none() {
                    return Err(UsageError::syntax(
                        "Option '--extra' requires 2 arguments.".into(),
                    ));
                }
                unsupported.get_or_insert(option.to_owned());
            }
            _ => return Err(unknown_option(option)),
        }
    }
    if let Some(output) = print {
        return Ok(Command::Print(output));
    }

    let delimiter = match format.as_deref() {
        None => None,
        Some("csv") => Some(b','),
        Some("tsv") => Some(b'\t'),
        Some("json") => return Err(unsupported_option("--format=json")),
        Some(value) => {
            return Err(UsageError::new(format!(
                "Invalid value for '--format': {repr} is not one of 'csv', 'tsv', 'json'.",
                repr = quoted_repr(value),
            )));
        }
    };

    let mut files = files.into_iter();
    let previous = validate_path(files.next(), "PREVIOUS")?;
    let current = validate_path(files.next(), "CURRENT")?;
    let extra: Vec<_> = files.collect();
    if !extra.is_empty() {
        let noun = if extra.len() == 1 {
            "argument"
        } else {
            "arguments"
        };
        return Err(UsageError::new(format!(
            "Got unexpected extra {noun} ({})",
            extra.join(" ")
        )));
    }
    if let Some(option) = unsupported {
        return Err(unsupported_option(&option));
    }

    Ok(Command::Diff(Options {
        previous,
        current,
        key: key.filter(|value| !value.is_empty()),
        delimiter,
        json,
        singular: singular
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "row".into()),
        plural: plural
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "rows".into()),
    }))
}

fn unknown_option(option: &str) -> UsageError {
    const OPTIONS: [&str; 9] = [
        "--version",
        "--key",
        "--format",
        "--json",
        "--singular",
        "--plural",
        "--show-unchanged",
        "--extra",
        "--help",
    ];
    if !option.starts_with("--") {
        let short = option.chars().take(2).collect::<String>();
        return UsageError::new(format!("No such option: {short}"));
    }
    let mut message = format!("No such option: {option}");
    let input: Vec<_> = option.chars().collect();
    let mut scores: Vec<_> = OPTIONS
        .into_iter()
        .filter_map(|known| {
            let known_chars: Vec<_> = known.chars().collect();
            let length = known_chars.len() + input.len();
            if known_chars.len().min(input.len()) * 10 < 3 * length {
                return None;
            }
            let matches = matching_chars(&known_chars, &input);
            (matches * 10 >= 3 * length).then_some((2.0 * matches as f64 / length as f64, known))
        })
        .collect();
    scores.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(a.1)));
    let mut suggestions: Vec<_> = scores.into_iter().take(3).map(|(_, known)| known).collect();
    suggestions.sort_unstable();
    match suggestions.as_slice() {
        [] => (),
        [known] => message.push_str(&format!(" Did you mean {known}?")),
        _ => message.push_str(&format!(" (Possible options: {})", suggestions.join(", "))),
    }
    UsageError::new(message)
}

// Click ranks suggestions by recursively matching the longest contiguous blocks.
fn matching_chars(known: &[char], input: &[char]) -> usize {
    let mut best = (0, 0, 0);
    for (a, &character) in known.iter().enumerate() {
        for (b, _) in input
            .iter()
            .enumerate()
            .filter(|&(_, &candidate)| candidate == character)
        {
            let count = known[a..]
                .iter()
                .zip(&input[b..])
                .take_while(|(x, y)| x == y)
                .count();
            if count > best.2 {
                best = (a, b, count);
            }
        }
    }
    let (a, b, count) = best;
    if count == 0 {
        return 0;
    }
    count
        + matching_chars(&known[..a], &input[..b])
        + matching_chars(&known[a + count..], &input[b + count..])
}

fn unsupported_option(option: &str) -> UsageError {
    UsageError::new(format!(
        "{option} is outside the supported CSV and TSV interface."
    ))
}

fn validate_path(path: Option<String>, argument: &str) -> Result<String, UsageError> {
    let path = path.ok_or_else(|| UsageError::new(format!("Missing argument '{argument}'.")))?;
    let invalid = |reason: &str| {
        UsageError::new(format!(
            "Invalid value for '{argument}': File '{}' {reason}.",
            Path::new(&path).display()
        ))
    };
    match fs::metadata(&path) {
        Ok(stat) if stat.is_file() => Ok(path),
        Ok(stat) if stat.is_dir() => Err(invalid("is a directory")),
        Ok(_) => Err(invalid("is not a regular file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(invalid("does not exist")),
        Err(_) => Err(invalid("could not be accessed")),
    }
}

fn quoted_repr(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut result = String::new();
    result.push(quote);
    for ch in value.chars() {
        match ch {
            '\\' => result.push_str("\\\\"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            ch if ch == quote => {
                result.push('\\');
                result.push(ch);
            }
            ch if ch.is_ascii_control() => result.push_str(&format!("\\x{:02x}", u32::from(ch))),
            ch => result.push(ch),
        }
    }
    result.push(quote);
    result
}
