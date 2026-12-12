#![forbid(unsafe_code)]

mod cli;
mod difference;
mod table;

use std::env;
use std::error::Error;
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use serde::Serialize;

use crate::cli::{Command, Options};
use crate::table::Table;

fn run(command: Command) -> Result<(), Box<dyn Error>> {
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    match command {
        Command::Print(text) => out.write_all(text.as_bytes())?,
        Command::Diff(options) => render(options, &mut out)?,
    }
    out.flush()?;
    Ok(())
}

fn render(options: Options, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let load = |path: &str| {
        Table::load(path, options.delimiter).map_err(|error| format!("{path}: {error}"))
    };
    let previous = load(&options.previous)?;
    let current = load(&options.current)?;
    let key = options.key.as_deref();
    let result = difference::compare(&previous, &current, key)?;

    if options.json {
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut serializer = serde_json::Serializer::with_formatter(&mut *out, formatter);
        result.serialize(&mut serializer)?;
        writeln!(out)?;
    } else {
        writeln!(
            out,
            "{}",
            result.text(key, &options.singular, &options.plural)
        )?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Result<Vec<_>, _> = env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect();
    let Ok(args) = args else {
        eprintln!("Error: arguments must be valid UTF-8.");
        return ExitCode::from(2);
    };
    let command = match cli::parse(args) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("{}", error.render());
            return ExitCode::from(2);
        }
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}
