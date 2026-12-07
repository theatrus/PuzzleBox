//! CGI adapter for the same options and generator as the CLI.
use crate::{Options, geometry, mesh::Mesh, step};
use clap::{Arg, ArgAction, CommandFactory, Parser};
use std::error::Error;
use std::io::{self, BufWriter, Write};

fn public(arg: &Arg) -> bool {
    let blocked = [
        "cgi",
        "web-form",
        "mime",
        "stl",
        "out-file",
        "text-font",
        "text-font-end",
        "help",
        "version",
    ];
    arg.get_long().is_some_and(|name| !blocked.contains(&name)) && !arg.is_hide_set()
}

fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn form(mut out: impl Write) -> io::Result<()> {
    write!(out, "Content-Type: text/html; charset=utf-8\r\n\r\n")?;
    writeln!(
        out,
        r#"<!doctype html><html lang="en"><meta charset="utf-8">
<title>PuzzleBox</title><h1>PuzzleBox</h1><form method="get">
<p><label>File format <select name="format"><option value="step">STEP</option>
<option value="stl">STL</option></select></label></p>"#
    )?;
    for arg in Options::command().get_arguments().filter(|arg| public(arg)) {
        let name = arg.get_long().unwrap();
        let help = arg
            .get_help()
            .map_or_else(|| name.into(), ToString::to_string);
        if matches!(arg.get_action(), ArgAction::SetTrue) {
            writeln!(
                out,
                r#"<p><label><input type="checkbox" name="{name}" value="1"> {}</label></p>"#,
                html(&help)
            )?;
        } else {
            let value = arg
                .get_default_values()
                .first()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            writeln!(
                out,
                r#"<p><label>{} <input name="{name}" value="{}"></label></p>"#,
                html(&help),
                html(value)
            )?;
        }
    }
    writeln!(
        out,
        "<p><button>Generate puzzle box</button></p></form></html>"
    )
}

pub fn attachment(mut out: impl Write, step: bool) -> io::Result<()> {
    let (mime, ext) = if step {
        ("model/step", "step")
    } else {
        ("model/stl", "stl")
    };
    write!(
        out,
        "Content-Type: {mime}\r\nContent-Disposition: attachment; filename=\"puzzlebox.{ext}\"\r\n\r\n"
    )
}

fn parameters(query: &str) -> Result<(Options, bool), Box<dyn Error>> {
    if query.len() > 8192 {
        return Err("query is too long".into());
    }
    let command = Options::command();
    let mut args = vec!["puzzlebox".to_owned()];
    let mut step = true;
    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        if key == "format" {
            step = match value.as_ref() {
                "step" => true,
                "stl" => false,
                _ => return Err("format must be step or stl".into()),
            };
            continue;
        }
        let arg = command
            .get_arguments()
            .find(|a| public(a) && a.get_long() == Some(&key))
            .ok_or("unknown option in query")?;
        if matches!(arg.get_action(), ArgAction::SetTrue) {
            if value != "1" {
                return Err("invalid checkbox value".into());
            }
            args.push(format!("--{key}"));
        } else if !value.is_empty() {
            args.push(format!("--{key}={value}"));
        }
    }
    Ok((Options::try_parse_from(args)?, step))
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let query = std::env::var("QUERY_STRING").unwrap_or_default();
    let mut out = BufWriter::new(io::stdout().lock());
    if query.is_empty() {
        form(&mut out)?;
        out.flush()?;
        return Ok(());
    }
    let generated = parameters(&query).and_then(|(options, step)| {
        let meshes = geometry::generate(&options, options.seed.unwrap_or_else(rand::random))?;
        Ok((options, step, meshes))
    });
    match generated {
        Ok((options, is_step, meshes)) => {
            attachment(&mut out, is_step)?;
            if is_step {
                step::write(&meshes, out, options.part.max(1))?;
            } else {
                Mesh::write_stl(&meshes, out)?;
            }
        }
        Err(error) => {
            write!(
                out,
                "Status: 400 Bad Request\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{error}\n"
            )?;
            out.flush()?;
        }
    }
    Ok(())
}
