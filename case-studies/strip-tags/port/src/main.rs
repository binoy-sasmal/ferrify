#![forbid(unsafe_code)]

// Native adaptation of Simon Willison's strip-tags 0.6, Apache-2.0.
// Source: https://github.com/simonw/strip-tags/tree/868072957a9502a741b1ca947a992a988f58dc2e
// The upstream license is preserved in ../licenses/strip-tags-0.6.txt.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::rc::Rc;

use html5ever::tendril::TendrilSink;
use html5ever::{Attribute, ParseOpts, parse_document};
use markup5ever_rcdom::{NodeData, RcDom};

const USAGE: &str = "Usage: strip-tags [OPTIONS] [SELECTORS]...";
const HELP: &str = "Usage: strip-tags [OPTIONS] [SELECTORS]...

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
  --help                Show this message and exit.";

enum Action {
    Extract {
        input: Option<OsString>,
        minify: bool,
    },
    Print(&'static str),
}

fn main() -> ExitCode {
    match run() {
        Ok(output) => match writeln!(io::stdout().lock(), "{output}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Err(message) => {
            let _ = writeln!(io::stderr().lock(), "{message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<String, String> {
    match parse_args(env::args_os().skip(1))? {
        Action::Print(message) => Ok(message.to_owned()),
        Action::Extract { input, minify } => {
            let input = match input {
                Some(path) if path != "-" => fs::read(&path).map_err(|error| {
                    let error = error.to_string();
                    let reason = error
                        .split_once(" (os error ")
                        .map_or(error.as_str(), |(text, _)| text);
                    usage_error(&format!(
                        "Invalid value for '-i' / '--input': '{}': {reason}",
                        path.to_string_lossy()
                    ))
                })?,
                _ => {
                    let mut contents = Vec::new();
                    io::stdin()
                        .lock()
                        .read_to_end(&mut contents)
                        .map_err(|error| format!("Error: {error}"))?;
                    contents
                }
            };
            Ok(strip_html(&input, minify))
        }
    }
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Action, String> {
    let mut input = None;
    let mut minify = false;
    let mut print = None;
    let mut deferred = false;

    while let Some(arg) = args.next() {
        let arg = arg.to_string_lossy();
        if arg == "--" {
            deferred |= args.next().is_some();
            break;
        }
        if arg.starts_with("--") {
            let (option, value) = arg
                .split_once('=')
                .map_or((arg.as_ref(), None), |(option, value)| {
                    (option, Some(value))
                });
            match option {
                "--input" => input = Some(option_value(option, value, &mut args)?),
                "--remove" | "--keep-tag" => {
                    option_value(option, value, &mut args)?;
                    deferred = true;
                }
                "--minify" | "--help" | "--version" | "--all-attrs" | "--first" => {
                    if value.is_some() {
                        return Err(format!("Error: Option '{option}' does not take a value."));
                    }
                    match option {
                        "--minify" => minify = true,
                        "--help" => {
                            print.get_or_insert(HELP);
                        }
                        "--version" => {
                            print.get_or_insert("strip-tags, version 0.6");
                        }
                        _ => deferred = true,
                    }
                }
                _ => return Err(unknown_long_option(option)),
            }
        } else if let Some(short_options) = arg.strip_prefix('-').filter(|text| !text.is_empty()) {
            let mut short_options = short_options.chars();
            while let Some(option) = short_options.next() {
                match option {
                    'm' => minify = true,
                    'i' | 'r' | 't' => {
                        let rest = short_options.as_str();
                        let value = (!rest.is_empty()).then_some(rest);
                        let value = option_value(&format!("-{option}"), value, &mut args)?;
                        if option == 'i' {
                            input = Some(value);
                        } else {
                            deferred = true;
                        }
                        break;
                    }
                    _ => return Err(usage_error(&format!("No such option: -{option}"))),
                }
            }
        } else {
            deferred = true;
        }
    }

    if let Some(message) = print {
        return Ok(Action::Print(message));
    }
    if deferred {
        return Err(usage_error(
            "CSS selectors and related options are unsupported.",
        ));
    }
    Ok(Action::Extract { input, minify })
}

fn option_value(
    option: &str,
    attached: Option<&str>,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<OsString, String> {
    attached
        .map(OsString::from)
        .or_else(|| args.next())
        .ok_or_else(|| format!("Error: Option '{option}' requires an argument."))
}

fn usage_error(message: &str) -> String {
    format!("{USAGE}\nTry 'strip-tags --help' for help.\n\nError: {message}")
}

fn unknown_long_option(option: &str) -> String {
    let options = [
        "--all-attrs",
        "--first",
        "--help",
        "--input",
        "--keep-tag",
        "--minify",
        "--remove",
        "--version",
    ];
    let mut matches = Vec::new();
    let unknown = option.chars().collect::<Vec<_>>();
    for known in options {
        let combined_len = unknown.len() + known.len();
        if 10 * known.len().min(unknown.len()) < 3 * combined_len {
            continue;
        }
        let chars = known.chars().collect::<Vec<_>>();
        let matching = matching_characters(&chars, &unknown);
        if 10 * matching >= 3 * combined_len {
            matches.push((2.0 * matching as f64 / combined_len as f64, known));
        }
    }
    matches.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(a.1)));
    let mut suggestions = matches
        .into_iter()
        .take(3)
        .map(|(_, known)| known)
        .collect::<Vec<_>>();
    suggestions.sort_unstable();

    let mut message = format!("No such option: {option}");
    match suggestions.as_slice() {
        [] => {}
        [suggestion] => message.push_str(&format!(" Did you mean {suggestion}?")),
        _ => message.push_str(&format!(" (Possible options: {})", suggestions.join(", "))),
    }
    usage_error(&message)
}

// Click ranks candidates using Python's longest matching block similarity.
fn matching_characters(a: &[char], b: &[char]) -> usize {
    let (mut a_start, mut b_start, mut longest) = (0, 0, 0);
    for i in 0..a.len() {
        for j in 0..b.len() {
            let len = a[i..]
                .iter()
                .zip(&b[j..])
                .take_while(|(left, right)| left == right)
                .count();
            if len > longest {
                (a_start, b_start, longest) = (i, j, len);
            }
        }
    }
    if longest == 0 {
        return 0;
    }
    longest
        + matching_characters(&a[..a_start], &b[..b_start])
        + matching_characters(&a[a_start + longest..], &b[b_start + longest..])
}

fn strip_html(input: &[u8], minify: bool) -> String {
    let mut options = ParseOpts::default();
    options.tree_builder.scripting_enabled = false;
    let input = String::from_utf8_lossy(input);
    let dom = parse_document(RcDom::default(), options).one(input.as_ref());
    let mut output = String::new();
    let mut nodes = vec![(Rc::clone(&dom.document), minify)];

    while let Some((node, mut minify_node)) = nodes.pop() {
        match &node.data {
            NodeData::Text { contents } => {
                append_text(&mut output, &contents.borrow(), minify_node);
                continue;
            }
            NodeData::Element {
                name,
                attrs,
                template_contents,
                ..
            } => {
                let tag = &*name.local;
                let attrs = attrs.borrow();
                if is_hidden(tag, &attrs) {
                    continue;
                }
                if tag == "img" {
                    if let Some(alt) = attr(&attrs, "alt") {
                        append_text(&mut output, alt, minify_node);
                    }
                    continue;
                }
                if tag == "pre" {
                    minify_node = false;
                }
                if let Some(contents) = template_contents.borrow().as_ref() {
                    nodes.push((Rc::clone(contents), minify_node));
                }
            }
            _ => {}
        }
        nodes.extend(
            node.children
                .borrow()
                .iter()
                .rev()
                .map(|child| (Rc::clone(child), minify_node)),
        );
    }

    let trimmed = output.trim_matches(python_whitespace);
    if minify {
        trimmed
            .split(|c| {
                matches!(
                    c,
                    '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'
                        ..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}'
                )
            })
            .filter(|line| !line.trim_matches(python_whitespace).is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        trimmed.to_owned()
    }
}

fn attr<'a>(attrs: &'a [Attribute], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|attribute| &*attribute.name.local == name)
        .map(|attribute| &*attribute.value)
}

fn is_hidden(tag: &str, attrs: &[Attribute]) -> bool {
    if attr(attrs, "hidden").is_some() {
        return true;
    }
    match tag {
        "area" | "base" | "basefont" | "command" | "datalist" | "head" | "link" | "meta"
        | "noembed" | "noframes" | "param" | "rp" | "script" | "source" | "style" | "track"
        | "title" => true,
        "input" => attr(attrs, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("hidden")),
        "menu" => attr(attrs, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("context")),
        _ => false,
    }
}

fn python_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\x1c'..='\x1f')
}

// The oracle collapses whitespace separately for each text node (including alt text).
fn append_text(output: &mut String, text: &str, minify: bool) {
    if !minify || !text.chars().any(python_whitespace) {
        output.push_str(text);
        return;
    }

    let start = output.len();
    let mut whitespace = false;
    let mut newlines = 0;
    for c in text.chars() {
        if python_whitespace(c) {
            whitespace = true;
            newlines += usize::from(c == '\n');
        } else {
            if whitespace {
                output.push_str([" ", "\n", "\n\n"][newlines.min(2)]);
                whitespace = false;
                newlines = 0;
            }
            output.push(c);
        }
    }
    if whitespace {
        output.push_str([" ", "\n", "\n\n"][newlines.min(2)]);
    }
    if &output[start..] == "\n" {
        output.replace_range(start.., " ");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_in_document_order_without_block_separators() {
        let html = b"<!doctype html><title>ignored</title><p>A<br>B</p><p>C</p>\r\n<div>D</div>";
        assert_eq!(strip_html(html, false), "ABC\nD");
    }

    #[test]
    fn removes_hidden_subtrees_and_expands_alt_text() {
        let html = b"<p>A<!--comment--><span hidden><img alt=ignored></span><menu type=CONTEXT>hidden</menu><img alt=' &lt;B&gt; &amp; '><datalist><option>ignored</option></datalist>C</p>";
        assert_eq!(strip_html(html, false), "A <B> & C");
    }

    #[test]
    fn handles_utf8_and_html_character_references() {
        let html = "\u{feff}<p>café &#x1F680; &NotEqualTilde; &nbsp;</p>";
        assert_eq!(strip_html(html.as_bytes(), false), "café 🚀 ≂̸");
    }

    #[test]
    fn minifies_each_text_node_independently() {
        let html = b"<div>A  <!--x-->   B <i> I</i>\n<span>J</span> &nbsp;K</div>";
        assert_eq!(strip_html(html, true), "A  B  I J K");
    }

    #[test]
    fn preserves_pre_spacing_but_removes_blank_lines_in_minify_mode() {
        let html = b"<div>A<pre>\r\n  b<span>   c</span>\r\n\r\n  d  </pre>E</div>";
        assert_eq!(strip_html(html, false), "A  b   c\n\n  d  E");
        assert_eq!(strip_html(html, true), "A  b   c\n  d  E");
    }

    #[test]
    fn parses_textarea_and_noscript_with_scripting_disabled() {
        let html = b"<body><textarea>\nA &amp; <em></textarea><noscript><b>B</b></noscript></body>";
        assert_eq!(strip_html(html, false), "A & <em>B");
    }

    #[test]
    fn parses_the_scoped_input_and_minify_flags() {
        let args = ["--input=first.html", "-mi", "second.html"].map(OsString::from);
        let action = parse_args(args.into_iter()).ok();
        assert!(
            matches!(action, Some(Action::Extract { input: Some(path), minify: true }) if path == "second.html")
        );
    }

    #[test]
    fn prints_the_scoped_option_diagnostics() {
        assert_eq!(
            parse_args([OsString::from("-i")].into_iter())
                .err()
                .as_deref(),
            Some("Error: Option '-i' requires an argument.")
        );
        assert_eq!(
            unknown_long_option("--minfy"),
            usage_error("No such option: --minfy Did you mean --minify?")
        );
    }
}
