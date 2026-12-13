// SPDX-License-Identifier: Apache-2.0
//
// Native Rust port of the scoped behaviour of strip-tags 0.6 by Simon Willison
// (Apache-2.0), adapted from strip_tags/cli.py and strip_tags/lib.py at commit
// 868072957a9502a741b1ca947a992a988f58dc2e. Modified: rewritten in Rust as a
// streaming extractor. Element categories and implied end tag rules follow
// html5lib 1.1 (MIT), the parser used by the original.
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::LazyLock;

const USAGE: &str = "Usage: strip-tags [OPTIONS] [SELECTORS]...\n";

const HELP: &str = "
  Strip tags from HTML, optionally from areas identified by CSS selectors

  Example usage:

      cat input.html | strip-tags > output.txt

  To run against just specific areas identified by CSS selectors:

      cat input.html | strip-tags .entry .footer > output.txt

Options:
  --version             Show the version and exit.
  -r, --remove TEXT     Remove content in these selectors
  -i, --input FILENAME  Input file
  -m, --minify          Minify whitespace
  -t, --keep-tag TEXT   Keep these <tags>
  --all-attrs           Include all attributes on kept tags
  --first               First element matching the selectors
  --help                Show this message and exit.
";

const LONG_OPTIONS: [&str; 8] = [
    "--version",
    "--remove",
    "--input",
    "--minify",
    "--keep-tag",
    "--all-attrs",
    "--first",
    "--help",
];

/// windows-1252 0x80..=0x9F, also used for numeric character references.
const CP1252: [char; 32] = [
    '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2C6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}', '\u{17E}', '\u{178}',
];

static ENTITIES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    entities::ENTITIES
        .iter()
        .map(|e| (e.entity.trim_start_matches('&'), e.characters))
        .collect()
});

// ---------------------------------------------------------------- command line

struct Failure {
    code: u8,
    message: String,
}

fn failure(code: u8, message: String) -> Failure {
    Failure { code, message }
}

fn usage_failure(message: String) -> Failure {
    failure(
        2,
        format!("{USAGE}Try 'strip-tags --help' for help.\n\nError: {message}\n"),
    )
}

#[derive(Default)]
struct Options {
    input: Option<String>,
    minify: bool,
    /// Output of the first eager option (`--help` or `--version`).
    eager: Option<String>,
    unsupported: Option<String>,
}

fn main() -> ExitCode {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match run(args) {
        Ok(output) => {
            let mut stdout = std::io::stdout().lock();
            match stdout
                .write_all(output.as_bytes())
                .and_then(|()| stdout.flush())
            {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::from(1),
            }
        }
        Err(error) => {
            // Nothing useful can be done if stderr itself is closed.
            let _ = std::io::stderr().write_all(error.message.as_bytes());
            ExitCode::from(error.code)
        }
    }
}

fn run(args: Vec<String>) -> Result<String, Failure> {
    let options = parse_args(args)?;
    if let Some(text) = options.eager {
        return Ok(text);
    }
    if let Some(what) = options.unsupported {
        return Err(failure(
            2,
            format!("Error: {what} is not supported by strip-tags-rs.\n"),
        ));
    }
    let bytes = match options.input.as_deref() {
        None | Some("-") => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .lock()
                .read_to_end(&mut bytes)
                .map_err(|e| failure(1, format!("Error: {}\n", os_message(&e))))?;
            bytes
        }
        Some(path) => std::fs::read(path).map_err(|e| {
            usage_failure(format!(
                "Invalid value for '-i' / '--input': '{path}': {}",
                os_message(&e)
            ))
        })?,
    };
    let mut output =
        extract(&bytes, options.minify).map_err(|e| failure(1, format!("Error: {e}\n")))?;
    output.push('\n');
    Ok(output)
}

/// The strerror text, without Rust's " (os error N)" suffix.
fn os_message(error: &std::io::Error) -> String {
    let text = error.to_string();
    match text.find(" (os error") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}

/// Follows click 8.1's parser: the whole line is parsed before eager options act.
fn parse_args(args: Vec<String>) -> Result<Options, Failure> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--" {
            if let Some(selector) = args.next() {
                options.unsupported = Some(format!("CSS selector '{selector}'"));
            }
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            options.unsupported = Some(format!("CSS selector '{arg}'"));
            continue;
        }
        let (name, explicit) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (arg.as_str(), None),
        };
        if LONG_OPTIONS.contains(&name) {
            if matches!(name, "--input" | "--remove" | "--keep-tag") {
                let value = explicit
                    .or_else(|| args.next())
                    .ok_or_else(|| needs_value(name))?;
                set_value(&mut options, name, value);
            } else if explicit.is_some() {
                return Err(failure(
                    2,
                    format!("Error: Option '{name}' does not take a value.\n"),
                ));
            } else {
                set_flag(&mut options, name);
            }
        } else if arg.starts_with("--") {
            return Err(no_such_option(name));
        } else {
            for (index, ch) in arg.char_indices().skip(1) {
                let name = format!("-{ch}");
                match ch {
                    'm' => options.minify = true,
                    'i' | 'r' | 't' => {
                        let attached = &arg[index + 1..];
                        let value = if attached.is_empty() {
                            args.next().ok_or_else(|| needs_value(&name))?
                        } else {
                            attached.to_owned()
                        };
                        set_value(&mut options, &name, value);
                        break;
                    }
                    _ => return Err(usage_failure(format!("No such option: {name}"))),
                }
            }
        }
    }
    Ok(options)
}

fn needs_value(name: &str) -> Failure {
    failure(2, format!("Error: Option '{name}' requires an argument.\n"))
}

fn set_value(options: &mut Options, name: &str, value: String) {
    if matches!(name, "--input" | "-i") {
        options.input = Some(value);
    } else {
        options.unsupported = Some(format!("option '{name}'"));
    }
}

fn set_flag(options: &mut Options, name: &str) {
    match name {
        "--minify" => options.minify = true,
        "--help" => {
            options
                .eager
                .get_or_insert_with(|| format!("{USAGE}{HELP}"));
        }
        "--version" => {
            options
                .eager
                .get_or_insert_with(|| "strip-tags, version 0.6\n".to_owned());
        }
        _ => options.unsupported = Some(format!("option '{name}'")),
    }
}

fn no_such_option(name: &str) -> Failure {
    // Python's difflib.get_close_matches(name, options, n=3, cutoff=0.6).
    let word: Vec<char> = name.chars().collect();
    let mut close: Vec<(f64, &str)> = LONG_OPTIONS
        .iter()
        .map(|option| {
            let candidate: Vec<char> = option.chars().collect();
            let matched = matching_chars(&candidate, &word);
            let ratio = 2.0 * matched as f64 / (candidate.len() + word.len()) as f64;
            (ratio, *option)
        })
        .filter(|(ratio, _)| *ratio >= 0.6)
        .collect();
    close.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(a.1)));
    close.truncate(3);
    let mut names: Vec<&str> = close.into_iter().map(|(_, option)| option).collect();
    names.sort_unstable();
    let hint = match names.len() {
        0 => String::new(),
        1 => format!(" Did you mean {}?", names[0]),
        _ => format!(" (Possible options: {})", names.join(", ")),
    };
    usage_failure(format!("No such option: {name}{hint}"))
}

/// Total size of difflib.SequenceMatcher's matching blocks.
fn matching_chars(a: &[char], b: &[char]) -> usize {
    let mut best = (0, 0, 0);
    for i in 0..a.len() {
        for j in 0..b.len() {
            let size = a[i..]
                .iter()
                .zip(&b[j..])
                .take_while(|(x, y)| x == y)
                .count();
            if size > best.0 {
                best = (size, i, j);
            }
        }
    }
    let (size, i, j) = best;
    if size == 0 {
        return 0;
    }
    size + matching_chars(&a[..i], &b[..j]) + matching_chars(&a[i + size..], &b[j + size..])
}

// -------------------------------------------------------------------- decoding

fn extract(bytes: &[u8], minify: bool) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return Ok(extract_text(String::from_utf8_lossy(rest), minify));
    }
    if bytes.starts_with(b"\xFF\xFE") || bytes.starts_with(b"\xFE\xFF") {
        return Err("UTF-16 and UTF-32 input is not supported by strip-tags-rs.".to_owned());
    }
    if bytes.is_ascii() {
        return Ok(extract_text(String::from_utf8_lossy(bytes), minify));
    }
    // Like html5lib, parse as windows-1252 until a meta element declares otherwise.
    let text: String = bytes
        .iter()
        .map(|&byte| match byte {
            0x81 | 0x8D | 0x8F | 0x90 | 0x9D => '\u{FFFD}',
            0x80..=0x9F => CP1252[usize::from(byte - 0x80)],
            _ => char::from(byte),
        })
        .collect();
    let text = normalize_newlines(Cow::Owned(text));
    let mut parser = Parser::new(&text, minify);
    parser.watch_encoding = true;
    parser.parse();
    let Some(label) = parser.declared.take() else {
        return Ok(parser.finish());
    };
    match label.trim().to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" | "unicode-1-1-utf-8" | "utf-16" | "utf-16le" | "utf-16be" => {
            Ok(extract_text(String::from_utf8_lossy(bytes), minify))
        }
        "windows-1252" | "cp1252" | "x-cp1252" | "iso-8859-1" | "iso8859-1" | "iso_8859-1"
        | "latin1" | "l1" | "ascii" | "us-ascii" => {
            let mut parser = Parser::new(&text, minify);
            parser.parse();
            Ok(parser.finish())
        }
        _ => Err(format!(
            "Encoding '{label}' is not supported by strip-tags-rs."
        )),
    }
}

fn extract_text(text: Cow<'_, str>, minify: bool) -> String {
    let text = normalize_newlines(text);
    let mut parser = Parser::new(&text, minify);
    parser.parse();
    parser.finish()
}

fn normalize_newlines(text: Cow<'_, str>) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        text
    }
}

/// Appends `text` to `out`, resolving character references.
fn decode_references(text: &str, in_attribute: bool, out: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match reference(rest, in_attribute, out) {
            0 => out.push('&'),
            used => rest = &rest[used..],
        }
    }
    out.push_str(rest);
}

/// Resolves the reference after an `&`; returns the bytes used, 0 if it is literal.
fn reference(text: &str, in_attribute: bool, out: &mut String) -> usize {
    let bytes = text.as_bytes();
    if bytes.first() == Some(&b'#') {
        let hex = matches!(bytes.get(1), Some(b'x' | b'X'));
        let (start, radix) = if hex { (2, 16) } else { (1, 10) };
        let mut end = start;
        let mut value = 0u32;
        while let Some(digit) = bytes.get(end).and_then(|&b| char::from(b).to_digit(radix)) {
            value = (value * radix + digit).min(0x11_0000);
            end += 1;
        }
        if end == start {
            return 0;
        }
        out.push(match value {
            0 => '\u{FFFD}',
            0x80..=0x9F => CP1252[value as usize - 0x80],
            _ => char::from_u32(value).unwrap_or('\u{FFFD}'),
        });
        return end + usize::from(bytes.get(end) == Some(&b';'));
    }
    // The longest name is 31 characters.
    let length = bytes
        .iter()
        .take(32)
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    if length > 0
        && bytes.get(length) == Some(&b';')
        && let Some(characters) = ENTITIES.get(&text[..=length])
    {
        out.push_str(characters);
        return length + 1;
    }
    // Legacy names may omit the semicolon; the longest match wins.
    for end in (2..=length).rev() {
        if let Some(characters) = ENTITIES.get(&text[..end]) {
            if in_attribute
                && matches!(bytes.get(end), Some(b) if b.is_ascii_alphanumeric() || *b == b'=')
            {
                return 0;
            }
            out.push_str(characters);
            return end;
        }
    }
    0
}

// --------------------------------------------------------------------- parsing

type Attributes<'a> = Vec<(&'a str, &'a str)>;

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0C' | b'\r')
}

/// Parses a tag whose name starts at `at`; `None` if the input ends inside it.
fn parse_tag(src: &str, at: usize) -> Option<(Cow<'_, str>, Attributes<'_>, usize)> {
    let bytes = src.as_bytes();
    let until = |from: usize, stop: &dyn Fn(u8) -> bool| {
        bytes[from..]
            .iter()
            .position(|&b| stop(b))
            .map(|n| from + n)
    };
    let mut pos = until(at, &|b| is_space(b) || matches!(b, b'/' | b'>'))?;
    let name = &src[at..pos];
    let name = if name.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(name.to_ascii_lowercase())
    } else {
        Cow::Borrowed(name)
    };
    let mut attributes = Vec::new();
    loop {
        pos = until(pos, &|b| !is_space(b) && b != b'/')?;
        if bytes[pos] == b'>' {
            return Some((name, attributes, pos + 1));
        }
        let start = pos;
        // The first character belongs to the name even if it is "=".
        pos = until(pos + 1, &|b| is_space(b) || matches!(b, b'/' | b'>' | b'='))?;
        let key = &src[start..pos];
        pos = until(pos, &|b| !is_space(b))?;
        let mut value = "";
        if bytes[pos] == b'=' {
            pos = until(pos + 1, &|b| !is_space(b))?;
            match bytes[pos] {
                b'>' => {}
                quote @ (b'"' | b'\'') => {
                    let end = until(pos + 1, &|b| b == quote)?;
                    value = &src[pos + 1..end];
                    pos = end + 1;
                }
                _ => {
                    let end = until(pos, &|b| is_space(b) || b == b'>')?;
                    value = &src[pos..end];
                    pos = end;
                }
            }
        }
        attributes.push((key, value));
    }
}

fn attribute(attributes: &Attributes, name: &str) -> Option<String> {
    let (_, value) = attributes
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))?;
    let mut decoded = String::with_capacity(value.len());
    decode_references(value, true, &mut decoded);
    Some(decoded)
}

/// Whether `prefix` + `name` + a tag delimiter is at `at`, ignoring case.
fn tag_at(src: &str, at: usize, prefix: &str, name: &str) -> bool {
    let rest = &src.as_bytes()[at..];
    let length = prefix.len() + name.len();
    rest.len() > length
        && rest.starts_with(prefix.as_bytes())
        && rest[prefix.len()..length].eq_ignore_ascii_case(name.as_bytes())
        && (is_space(rest[length]) || matches!(rest[length], b'/' | b'>'))
}

/// Offset of the end tag that terminates raw text starting at `from`.
fn raw_text_end(src: &str, from: usize, name: &str) -> usize {
    src[from..]
        .match_indices("</")
        .map(|(at, _)| from + at)
        .find(|&at| tag_at(src, at, "</", name))
        .unwrap_or(src.len())
}

/// Like `raw_text_end`, honouring the `<!-- <script>` escaped script states.
fn script_end(src: &str, from: usize) -> usize {
    let bytes = src.as_bytes();
    let (mut escaped, mut double) = (false, false);
    let mut at = from;
    while at < bytes.len() {
        let rest = &bytes[at..];
        if escaped && rest.starts_with(b"-->") {
            (escaped, double) = (false, false);
        } else if !escaped && rest.starts_with(b"<!--") {
            escaped = true;
            at += 2; // "<!-->" closes itself, so revisit the dashes.
            continue;
        } else if rest[0] == b'<' && tag_at(src, at, "</", "script") {
            if !double {
                return at;
            }
            double = false;
        } else if escaped && rest[0] == b'<' && tag_at(src, at, "<", "script") {
            double = true;
        }
        at += 1;
    }
    bytes.len()
}

/// Length of a comment body plus its terminator.
fn comment_length(text: &str) -> usize {
    if text.starts_with('>') {
        return 1;
    }
    if text.starts_with("->") {
        return 2;
    }
    let mut at = 0;
    while let Some(found) = text[at..].find("--") {
        let end = at + found + 2;
        if text[end..].starts_with('>') {
            return end + 1;
        }
        if text[end..].starts_with("!>") {
            return end + 2;
        }
        at = end - 1;
    }
    text.len()
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_scoping(name: &str) -> bool {
    matches!(
        name,
        "applet" | "caption" | "marquee" | "object" | "table" | "td" | "th"
    )
}

/// html5lib's "special" elements that can be on the stack of open elements.
fn is_special(name: &str) -> bool {
    is_scoping(name)
        || is_heading(name)
        || matches!(
            name,
            "address"
                | "article"
                | "aside"
                | "blockquote"
                | "button"
                | "center"
                | "colgroup"
                | "dd"
                | "details"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "fieldset"
                | "figure"
                | "footer"
                | "form"
                | "header"
                | "li"
                | "listing"
                | "menu"
                | "nav"
                | "noscript"
                | "ol"
                | "p"
                | "pre"
                | "section"
                | "select"
                | "tbody"
                | "tfoot"
                | "thead"
                | "tr"
                | "ul"
        )
}

fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "basefont"
            | "bgsound"
            | "br"
            | "col"
            | "command"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "keygen"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

/// strip-tags' DISPLAY_NONE_SELECTORS, less `head` and the void elements: these
/// never hold visible text, because visible text closes `head`.
fn is_display_none(name: &str, attributes: &Attributes) -> bool {
    has_hidden(attributes)
        || matches!(
            name,
            "datalist" | "noembed" | "noframes" | "rp" | "script" | "style" | "title"
        )
        || (name == "menu"
            && attribute(attributes, "type").is_some_and(|t| t.eq_ignore_ascii_case("context")))
}

fn has_hidden(attributes: &Attributes) -> bool {
    attributes
        .iter()
        .any(|(key, _)| key.eq_ignore_ascii_case("hidden"))
}

/// The encoding label in a meta element, if it declares one.
fn declared_encoding(attributes: &Attributes) -> Option<String> {
    if let Some(charset) = attribute(attributes, "charset") {
        return Some(charset);
    }
    if !attribute(attributes, "http-equiv")?.eq_ignore_ascii_case("content-type") {
        return None;
    }
    let content = attribute(attributes, "content")?.to_ascii_lowercase();
    let (_, rest) = content.split_once("charset")?;
    let value = rest.trim_start().strip_prefix('=')?.trim_start();
    match value.chars().next()? {
        quote @ ('"' | '\'') => Some(value[1..].split_once(quote)?.0.to_owned()),
        _ => value.split_whitespace().next().map(str::to_owned),
    }
}

struct OpenElement<'a> {
    name: Cow<'a, str>,
    /// This element or an ancestor is removed from the output.
    hidden: bool,
    /// Inside `pre`, where whitespace is never minified.
    pre: bool,
}

/// Emits text in document order while tracking open elements. It keeps no tree.
///
/// shortcut: misnested formatting elements, table repair and foreign content are
/// not rebuilt; replace with a tree builder if those deferred areas enter scope.
struct Parser<'a> {
    src: &'a str,
    pos: usize,
    stack: Vec<OpenElement<'a>>,
    out: String,
    /// Current text node when minifying: whitespace collapses per node.
    node: String,
    minify: bool,
    drop_newline: bool,
    /// `html` or `body` is hidden, so nothing is visible.
    all_hidden: bool,
    watch_encoding: bool,
    declared: Option<String>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, minify: bool) -> Self {
        Parser {
            src,
            pos: 0,
            stack: Vec::new(),
            out: String::new(),
            node: String::new(),
            minify,
            drop_newline: false,
            all_hidden: false,
            watch_encoding: false,
            declared: None,
        }
    }

    fn parse(&mut self) {
        let src = self.src;
        while self.pos < src.len() && self.declared.is_none() {
            let rest = &src[self.pos..];
            let bytes = rest.as_bytes();
            if bytes[0] != b'<' {
                let end = rest.find('<').unwrap_or(rest.len());
                self.pos += end;
                self.text(&rest[..end], true);
                continue;
            }
            match bytes.get(1) {
                Some(b) if b.is_ascii_alphabetic() => match parse_tag(src, self.pos + 1) {
                    Some((name, attributes, end)) => {
                        self.pos = end;
                        self.start_tag(name, &attributes);
                    }
                    None => self.pos = src.len(),
                },
                Some(b'/') => match bytes.get(2) {
                    Some(b) if b.is_ascii_alphabetic() => match parse_tag(src, self.pos + 2) {
                        Some((name, _, end)) => {
                            self.pos = end;
                            self.end_tag(&name);
                        }
                        None => self.pos = src.len(),
                    },
                    Some(b'>') => self.pos += 3,
                    Some(_) => self.bogus_comment(),
                    None => {
                        self.pos += 2;
                        self.text("</", false);
                    }
                },
                Some(b'!') if rest.starts_with("<!--") => {
                    self.pos += 4 + comment_length(&rest[4..]);
                    self.end_node();
                }
                Some(b'!')
                    if bytes
                        .get(2..9)
                        .is_some_and(|b| b.eq_ignore_ascii_case(b"doctype")) =>
                {
                    self.pos += rest.find('>').map_or(rest.len(), |end| end + 1);
                }
                Some(b'!' | b'?') => self.bogus_comment(),
                _ => {
                    self.pos += 1;
                    self.text("<", false);
                }
            }
        }
        self.end_node();
    }

    fn finish(self) -> String {
        if self.all_hidden {
            return String::new();
        }
        let text = self.out.trim_matches(is_python_space);
        if !self.minify {
            return text.to_owned();
        }
        // str.splitlines(), keeping the lines that are not blank.
        let lines: Vec<&str> = text
            .split(|c: char| {
                matches!(
                    c,
                    '\n'..='\r' | '\x1C'..='\x1E' | '\u{85}' | '\u{2028}' | '\u{2029}'
                )
            })
            .filter(|line| !line.chars().all(is_python_space))
            .collect();
        lines.join("\n")
    }

    fn bogus_comment(&mut self) {
        let rest = &self.src[self.pos..];
        self.pos += rest.find('>').map_or(rest.len(), |end| end + 1);
        self.end_node();
    }

    fn text(&mut self, text: &str, references: bool) {
        let drop_newline = std::mem::take(&mut self.drop_newline);
        let (hidden, pre) = self
            .stack
            .last()
            .map_or((false, false), |e| (e.hidden, e.pre));
        if hidden {
            return;
        }
        let target = if self.minify && !pre {
            &mut self.node
        } else {
            &mut self.out
        };
        let start = target.len();
        if references {
            decode_references(text, false, target);
        } else {
            target.push_str(text);
        }
        if drop_newline && target[start..].starts_with('\n') {
            target.remove(start);
        }
    }

    /// Marks a node boundary in the tree, which ends the current text node.
    fn end_node(&mut self) {
        self.drop_newline = false;
        if !self.node.is_empty() {
            collapse_whitespace(&self.node, &mut self.out);
            self.node.clear();
        }
    }

    fn top_is(&self, name: &str) -> bool {
        self.stack.last().is_some_and(|e| e.name == name)
    }

    fn in_scope(&self, target: &str, extra_scoping: &[&str]) -> bool {
        self.stack
            .iter()
            .rev()
            .take_while(|e| {
                e.name == target || !(is_scoping(&e.name) || extra_scoping.contains(&&*e.name))
            })
            .any(|e| e.name == target)
    }

    fn truncate(&mut self, length: usize) {
        self.end_node();
        self.stack.truncate(length);
    }

    /// Closes elements up to and including the innermost match.
    fn close(&mut self, matches: impl Fn(&str) -> bool) {
        if let Some(at) = self.stack.iter().rposition(|e| matches(&e.name)) {
            self.truncate(at);
        }
    }

    fn close_p(&mut self) {
        if self.in_scope("p", &["button"]) {
            self.close(|n| n == "p");
        }
    }

    /// In a select only option and optgroup can be open above it.
    fn in_select(&self) -> bool {
        self.stack.iter().rev().take(3).any(|e| e.name == "select")
    }

    fn start_tag(&mut self, name: Cow<'a, str>, attributes: &Attributes<'a>) {
        let name = if name == "image" {
            Cow::Borrowed("img")
        } else {
            name
        };
        if self.in_select() {
            match &*name {
                "option" | "optgroup" | "script" | "html" => {}
                "input" | "keygen" | "textarea" => self.close(|n| n == "select"),
                "select" => return self.close(|n| n == "select"),
                _ => return,
            }
        }
        match &*name {
            // Both always exist, and only their hidden attribute affects the output.
            "html" | "body" => {
                self.all_hidden |= has_hidden(attributes);
                return;
            }
            "head" | "frame" | "frameset" => return,
            "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
                if !self.stack.iter().any(|e| e.name == "table") =>
            {
                return;
            }
            "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dir"
            | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "form"
            | "header" | "hgroup" | "hr" | "listing" | "main" | "menu" | "nav" | "ol" | "p"
            | "plaintext" | "pre" | "section" | "summary" | "ul" | "xmp" => self.close_p(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.close_p();
                if self.stack.last().is_some_and(|e| is_heading(&e.name)) {
                    self.truncate(self.stack.len() - 1);
                }
            }
            "li" | "dd" | "dt" => {
                let same_kind = |n: &str| match &*name {
                    "li" => n == "li",
                    _ => matches!(n, "dd" | "dt"),
                };
                let found = self.stack.iter().rposition(|e| {
                    same_kind(&e.name)
                        || (is_special(&e.name) && !matches!(&*e.name, "address" | "div" | "p"))
                });
                if let Some(at) = found
                    && same_kind(&self.stack[at].name)
                {
                    self.truncate(at);
                }
                self.close_p();
            }
            "option" | "optgroup" => {
                if self.top_is("option") {
                    self.truncate(self.stack.len() - 1);
                }
                if name == "optgroup" && self.in_select() && self.top_is("optgroup") {
                    self.truncate(self.stack.len() - 1);
                }
            }
            "rp" | "rt" if self.in_scope("ruby", &[]) => {
                while self.stack.last().is_some_and(|e| {
                    matches!(
                        &*e.name,
                        "dd" | "dt" | "li" | "option" | "optgroup" | "p" | "rp" | "rt"
                    )
                }) {
                    self.truncate(self.stack.len() - 1);
                }
            }
            "button" if self.in_scope("button", &[]) => self.close(|n| n == "button"),
            _ => {}
        }

        self.end_node();
        if is_void(&name) {
            if name == "img" && !has_hidden(attributes) {
                if let Some(alt) = attribute(attributes, "alt") {
                    // The original replaces the image with a separate text node.
                    self.text(&alt, false);
                    self.end_node();
                }
            } else if name == "meta" && self.watch_encoding {
                self.declared = declared_encoding(attributes);
            }
            return;
        }

        let (hidden, pre) = self
            .stack
            .last()
            .map_or((false, false), |e| (e.hidden, e.pre));
        self.stack.push(OpenElement {
            hidden: hidden || is_display_none(&name, attributes),
            pre: pre || name == "pre",
            name: name.clone(),
        });
        self.drop_newline = matches!(&*name, "pre" | "listing" | "textarea");
        match &*name {
            "title" | "textarea" => self.raw_text(raw_text_end(self.src, self.pos, &name), true),
            "style" | "xmp" | "iframe" | "noembed" | "noframes" => {
                self.raw_text(raw_text_end(self.src, self.pos, &name), false);
            }
            "script" => self.raw_text(script_end(self.src, self.pos), false),
            "plaintext" => self.raw_text(self.src.len(), false),
            _ => {}
        }
    }

    /// Emits raw text up to `end`, then closes the element and skips its end tag.
    fn raw_text(&mut self, end: usize, references: bool) {
        let src = self.src;
        self.text(&src[self.pos..end], references);
        self.truncate(self.stack.len() - 1);
        self.pos = if end < src.len() {
            parse_tag(src, end + 2).map_or(src.len(), |(_, _, after)| after)
        } else {
            end
        };
    }

    fn end_tag(&mut self, name: &str) {
        self.drop_newline = false;
        if self.in_select() {
            match name {
                "option" if self.top_is("option") => self.truncate(self.stack.len() - 1),
                "optgroup" => {
                    let depth = self.stack.len();
                    if self.top_is("optgroup") {
                        self.truncate(depth - 1);
                    } else if self.top_is("option") && self.stack[depth - 2].name == "optgroup" {
                        self.truncate(depth - 2);
                    }
                }
                "select" => self.close(|n| n == "select"),
                _ => {}
            }
            return;
        }
        match name {
            // Later content still belongs to the body, so these change nothing.
            "html" | "head" | "body" => {}
            "br" => self.end_node(),
            "p" => {
                self.close_p();
                // An unmatched </p> still creates an empty paragraph.
                self.end_node();
            }
            "address" | "article" | "aside" | "blockquote" | "button" | "center" | "details"
            | "dialog" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer"
            | "form" | "header" | "hgroup" | "listing" | "main" | "menu" | "nav" | "ol" | "pre"
            | "section" | "summary" | "ul" | "dd" | "dt" | "applet" | "marquee" | "object" => {
                if self.in_scope(name, &[]) {
                    self.close(|n| n == name);
                }
            }
            "li" => {
                if self.in_scope("li", &["ol", "ul"]) {
                    self.close(|n| n == "li");
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let found = self
                    .stack
                    .iter()
                    .rposition(|e| is_heading(&e.name) || is_scoping(&e.name));
                if let Some(at) = found
                    && is_heading(&self.stack[at].name)
                {
                    self.truncate(at);
                }
            }
            "table" | "caption" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                let found = self
                    .stack
                    .iter()
                    .rposition(|e| e.name == name || e.name == "table");
                if let Some(at) = found
                    && self.stack[at].name == name
                {
                    self.truncate(at);
                }
            }
            _ => {
                let found = self
                    .stack
                    .iter()
                    .rposition(|e| e.name == name || is_special(&e.name));
                if let Some(at) = found
                    && self.stack[at].name == name
                {
                    self.truncate(at);
                }
            }
        }
    }
}

/// Python's `str.isspace`, which also covers the ASCII separator controls.
fn is_python_space(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\x1C'..='\x1F')
}

/// strip-tags' minify step for one text node.
fn collapse_whitespace(node: &str, out: &mut String) {
    let start = out.len();
    let mut chars = node.chars().peekable();
    while let Some(c) = chars.next() {
        if !is_python_space(c) {
            out.push(c);
            continue;
        }
        let mut newlines = usize::from(c == '\n');
        while let Some(c) = chars.next_if(|&c| is_python_space(c)) {
            newlines += usize::from(c == '\n');
        }
        out.push_str(match newlines {
            0 => " ",
            1 => "\n",
            _ => "\n\n",
        });
    }
    if &out[start..] == "\n" {
        out.truncate(start);
        out.push(' ');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(html: &str) -> String {
        extract(html.as_bytes(), false).unwrap()
    }

    fn minified(html: &str) -> String {
        extract(html.as_bytes(), true).unwrap()
    }

    fn error(args: &[&str]) -> (u8, String) {
        let args = args.iter().map(|a| (*a).to_owned()).collect();
        let failure = run(args).expect_err("should fail");
        (failure.code, failure.message)
    }

    #[test]
    fn hides_and_replaces_elements() {
        assert_eq!(
            plain("<p>A<span hidden>x <b>y</b></span>B</p><p HIDDEN=no>z</p>"),
            "AB"
        );
        assert_eq!(plain("<html hidden><p>x</p></html>"), "");
        assert_eq!(
            plain("<p>A &amp; <img alt='B &amp; C'><img src=x>.</p>"),
            "A & B & C."
        );
        assert_eq!(
            plain("<menu type=Context>x</menu><ruby>X<rp>(<rt>ex<rp>)</ruby>Y"),
            "XexY"
        );
        assert_eq!(plain("<ul><li hidden>a<li>b</ul><p hidden>c<p>d"), "bd");
        assert_eq!(plain("A<!-- > --><!DOCTYPE html>B<!-->C"), "ABC");
    }

    #[test]
    fn handles_raw_text() {
        assert_eq!(
            plain("A<script>'<b>'; <!-- <script></script> --></script>B"),
            "AB"
        );
        assert_eq!(plain("A<style>a{b:'</b>'}</style><title>t</title >B"), "AB");
        assert_eq!(
            plain("s<textarea>\n\n&lt;b> <i></textarea>e"),
            "s\n<b> <i>e"
        );
        assert_eq!(plain("<select><option>a<option>b</select>c"), "abc");
        assert_eq!(plain("<noscript><b>x</b></noscript>"), "x");
    }

    #[test]
    fn resolves_references() {
        assert_eq!(
            plain("&copy;&copy &notin;&notit; &#x41;&#66 &#128;&#0; &x; &"),
            "©© ∉¬it; AB €\u{FFFD} &x; &"
        );
        assert_eq!(plain("<img alt='a?b&copy=1&copy;'>"), "a?b&copy=1©");
    }

    #[test]
    fn preserves_or_minifies_whitespace() {
        let pre = "<p>Start</p><pre>\r\n  a <b>b</b>\r\n  c  \n</pre><p>End</p>";
        assert_eq!(plain(pre), "Start  a b\n  c  \nEnd");
        assert_eq!(minified(pre), "Start  a b\n  c  \nEnd");
        assert_eq!(
            minified("<div>A <b>X</b>\n<span>Y</span> Z</div>"),
            "A X Y Z"
        );
        assert_eq!(
            minified("<p>Alpha \n \n\n Beta \t g</p>\n\n<p> D </p>"),
            "Alpha\nBeta g\n D"
        );
        assert_eq!(minified("<p>A&nbsp;&nbsp;B&#8195;C</p>"), "A B C");
        assert_eq!(plain("<p>&nbsp;&#x2003;</p>"), "");
    }

    #[test]
    fn detects_encoding() {
        assert_eq!(plain("\u{FEFF}<p>café</p>"), "café");
        assert_eq!(plain("<meta charset=utf-8><p>café 🦀</p>"), "café 🦀");
        assert_eq!(
            plain("<meta http-equiv=Content-Type content='text/html; charset=UTF-8'>東京"),
            "東京"
        );
        assert_eq!(extract(b"caf\xE9 \x80", false).unwrap(), "café €");
    }

    #[test]
    fn reports_click_errors() {
        assert_eq!(
            error(&["-i"]),
            (2, "Error: Option '-i' requires an argument.\n".to_owned())
        );
        let (code, message) = error(&["--minfy"]);
        assert_eq!(code, 2);
        assert!(message.ends_with("\n\nError: No such option: --minfy Did you mean --minify?\n"));
        let (_, message) = error(&["--definitely-unknown"]);
        assert!(message.ends_with("\nError: No such option: --definitely-unknown\n"));
        assert_eq!(error(&["p"]).0, 2);
    }
}
