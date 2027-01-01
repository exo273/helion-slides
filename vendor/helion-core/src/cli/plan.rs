// Shared, headless JSON authoring for Docs and Slides.
use super::*;
use serde_json::{Value, json};
use std::io::Read;

pub type Build = Result<(Vec<u8>, Value), String>;

pub fn color(s: &str) -> Result<u32, String> {
    if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Expected #RRGGBB, got {s}"));
    }
    u32::from_str_radix(&s[1..], 16).map_err(|e| e.to_string())
}

pub fn matrix(rows: Vec<Vec<Value>>, max_rows: usize) -> Result<Vec<String>, String> {
    let width = rows.first().map_or(0, Vec::len);
    if rows.len() > max_rows || !(1..=32).contains(&width) || rows.iter().any(|r| r.len() != width)
    {
        return Err(format!(
            "Expected rectangular rows, maximum {max_rows} x 32"
        ));
    }
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|v| match v {
                    Value::String(s) if !s.contains(['\n', '\t', '\r', '\u{2029}', '\u{fffc}']) => {
                        Ok(s)
                    }
                    Value::Null => Ok(String::new()),
                    Value::Bool(_) | Value::Number(_) => Ok(v.to_string()),
                    _ => Err("Expected single-line scalar cells".to_string()),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|v| v.join("\t"))
        })
        .collect()
}

pub fn dispatch(app: &str, build: impl FnOnce(Option<&Path>, &str, &[u8]) -> Build) {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_none_or(|v| v != "--headless") {
        return;
    }
    let help = format!(
        "helion {app} create OUTPUT PLAN.json|- [--json] [--dry-run]\nhelion {app} batch INPUT PLAN.json|- [-o COPY] [--json] [--dry-run]"
    );
    let action = args.get(1).and_then(|x| x.to_str());
    if !matches!(action, Some("batch" | "create")) {
        if args.len() == 1 || args[1] == "--help" {
            println!("{help}")
        }
        return;
    }
    if args.len() == 3 && args[2] == "--help" {
        println!("{help}");
        std::process::exit(0)
    }
    let mut paths = vec![];
    let (mut json, mut dry, mut out) = (false, false, None);
    let mut iter = args[2..].iter();
    let fail = || -> ! {
        eprintln!("{help}");
        std::process::exit(2)
    };
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--dry-run") if !dry => dry = true,
            Some("--json") if !json => json = true,
            Some("-o" | "--output") if out.is_none() => {
                out = Some(PathBuf::from(
                    iter.next()
                        .filter(|v| !v.as_encoded_bytes().starts_with(b"-"))
                        .unwrap_or_else(|| fail()),
                ))
            }
            Some("--") => {
                paths.extend(iter.map(PathBuf::from));
                break;
            }
            Some(v) if v.starts_with('-') && v != "-" => fail(),
            _ => paths.push(PathBuf::from(arg)),
        }
    }
    let [file, source] = paths.as_slice() else {
        fail()
    };
    let create = action == Some("create");
    if (create || dry) && out.is_some() {
        fail()
    }
    let dest = if create {
        file.clone()
    } else {
        out.unwrap_or_else(|| {
            file.with_extension(format!(
                "edited.{}",
                file.extension().unwrap_or_default().to_string_lossy()
            ))
        })
    };
    let run = || -> Result<Value, String> {
        let reader: Box<dyn Read> = if source == Path::new("-") {
            Box::new(std::io::stdin())
        } else {
            Box::new(fs::File::open(source).map_err(|e| e.to_string())?)
        };
        let mut buf = vec![];
        const MAX: u64 = 32 * 1024 * 1024;
        reader
            .take(MAX + 1)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if buf.len() as u64 > MAX {
            return Err("Plan exceeds 32 MiB".into());
        }
        let ext = dest
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let (bytes, summary) = build((!create).then_some(file.as_path()), &ext, &buf)?;
        if !dry {
            publish(&dest, &bytes)?
        }
        Ok(
            json!({"ok":true,"dry_run":dry,"output":(!dry).then(||dest.to_string_lossy()),"bytes":bytes.len(),"summary":summary}),
        )
    };
    match run() {
        Ok(report) => {
            if json || dry {
                println!("{report}")
            } else {
                println!("{}", dest.display())
            }
        }
        Err(e) => {
            if json {
                println!("{}", json!({"ok":false,"error":e,"output":null}))
            }
            eprintln!("helion {app}: {e}");
            std::process::exit(1)
        }
    }
    std::process::exit(0)
}
