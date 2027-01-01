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

const MAX: u64 = 32 * 1024 * 1024;
fn read(path: &Path) -> Result<Vec<u8>, String> {
    let reader: Box<dyn Read> = if path == Path::new("-") {
        Box::new(std::io::stdin())
    } else {
        Box::new(fs::File::open(path).map_err(|e| e.to_string())?)
    };
    let mut buf = vec![];
    reader
        .take(MAX + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > MAX {
        return Err("JSON exceeds 32 MiB".into());
    }
    Ok(buf)
}

// Resolve placeholders once, after parsing. Values cannot inject new operations.
fn expand(plan: &[u8], vars: &[u8]) -> Result<Vec<u8>, String> {
    let mut ops: Vec<Value> = serde_json::from_slice(plan).map_err(|e| e.to_string())?;
    let vars: serde_json::Map<String, Value> =
        serde_json::from_slice(vars).map_err(|e| e.to_string())?;
    let mut remaining = MAX as usize;
    fn sub(
        v: &mut Value,
        vars: &serde_json::Map<String, Value>,
        remaining: &mut usize,
    ) -> Result<(), String> {
        match v {
            Value::Array(items) => {
                for item in items {
                    sub(item, vars, remaining)?
                }
            }
            Value::Object(map) => {
                for (key, item) in map {
                    if key != "op" {
                        sub(item, vars, remaining)?
                    }
                }
            }
            Value::String(s) if s.contains("{{") => {
                let mut rest = s.as_str();
                let mut out = String::new();
                while let Some((before, tail)) = rest.split_once("{{") {
                    let (key, after) = tail.split_once("}}").ok_or("Unclosed variable")?;
                    let key = key.trim();
                    let value = vars
                        .get(key)
                        .ok_or_else(|| format!("Missing variable: {key}"))?;
                    let n = value
                        .as_str()
                        .map_or_else(|| value.to_string().len(), str::len);
                    *remaining = remaining
                        .checked_sub(n)
                        .ok_or("Expanded variables exceed 32 MiB")?;
                    if rest.len() == s.len() && before.is_empty() && after.is_empty() {
                        *v = value.clone();
                        return Ok(());
                    }
                    out.push_str(before);
                    match value {
                        Value::String(x) => out.push_str(x),
                        Value::Number(_) | Value::Bool(_) => out.push_str(&value.to_string()),
                        _ => return Err(format!("Expected scalar for {key}")),
                    }
                    rest = after;
                }
                out.push_str(rest);
                *s = out;
            }
            _ => {}
        }
        Ok(())
    }
    for op in &mut ops {
        if !op.is_object() {
            return Err("Expected operation objects".into());
        }
        sub(op, &vars, &mut remaining)?
    }
    let bytes = serde_json::to_vec(&ops).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX {
        return Err("Expanded plan exceeds 32 MiB".into());
    }
    Ok(bytes)
}

// Native document templates resolve all offsets against the original text.
pub fn slots(
    text: &str,
    vars: &serde_json::Map<String, Value>,
    budget: &mut usize,
) -> Result<Vec<(std::ops::Range<usize>, String)>, String> {
    let mut hits = vec![];
    let mut cursor = 0;
    while let Some(open) = text[cursor..].find("{{") {
        let start = cursor + open;
        let rest = &text[start + 2..];
        let (key, _) = rest.split_once("}}").ok_or("Unclosed placeholder")?;
        cursor = start + key.len() + 4;
        if key.contains(['\n', '\t', '\r', '\u{fffc}', '\u{2029}']) {
            return Err("Placeholder crosses a boundary".into());
        }
        let key = key.trim();
        let value = match vars.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(v @ (Value::Bool(_) | Value::Number(_))) => v.to_string(),
            _ => return Err(format!("Expected scalar variable: {key}")),
        };
        if value.chars().any(char::is_control) || value.contains(['\u{fffc}', '\u{2029}']) {
            return Err(format!("Expected single-line text: {key}"));
        }
        *budget = budget
            .checked_sub(value.len())
            .ok_or("Expanded variables exceed 32 MiB")?;
        hits.push((start..cursor, value))
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_variables_are_single_pass() {
        let bytes = expand(
            br#"[{"op":"text","text":"Hello {{name}}","size":"{{n}}","rows":"{{rows}}"}]"#,
            br#"{"name":"a\"{{n}}","n":24,"rows":[[1,2]]}"#,
        )
        .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!([{"op":"text","text":"Hello a\"{{n}}","size":24,"rows":[[1,2]]}])
        );
    }
    #[test]
    fn missing_and_invalid_variables() {
        for s in ["{{missing}}", "{{open", "hello {{rows}}"] {
            assert!(
                expand(
                    json!([{"op":"text","text":s}]).to_string().as_bytes(),
                    br#"{"rows":[]}"#
                )
                .is_err()
            );
        }
    }
}

pub fn dispatch(
    app: &str,
    schema: impl FnOnce() -> Value,
    build: impl FnOnce(Option<&Path>, &str, &[u8]) -> Build,
) {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_none_or(|v| v != "--headless") {
        return;
    }
    let help = format!(
        "helion {app} render TEMPLATE VARS.json|- [-o COPY] [--dry-run] [--json]\nhelion {app} replace FILE QUERY TEXT [-o COPY] [--json] [--dry-run]\nhelion {app} schema | inspect FILE | find FILE QUERY\nhelion {app} create OUTPUT PLAN.json|- [--vars FILE] [--json] [--dry-run]\nhelion {app} batch INPUT PLAN.json|- [-o COPY] [--vars FILE] [--json] [--dry-run]"
    );
    let action = args.get(1).and_then(|x| x.to_str());
    if action == Some("schema") && args.len() == 2 {
        let mut schema = schema();
        schema["minItems"] = json!(1);
        schema["title"] = json!(format!("Helion {app} plan"));
        println!("{}", serde_json::to_string_pretty(&schema).unwrap());
        std::process::exit(0)
    }
    if !matches!(
        action,
        Some("replace" | "render" | "batch" | "create" | "inspect" | "find" | "schema")
    ) {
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
    let mut vars = None;
    let mut iter = args[2..].iter();
    let fail = || -> ! {
        eprintln!("{help}");
        std::process::exit(2)
    };
    while let Some(arg) = iter.next() {
        match arg.to_str() {
            Some("--vars") if vars.is_none() => {
                vars = Some(PathBuf::from(
                    iter.next()
                        .filter(|v| !v.as_encoded_bytes().starts_with(b"--"))
                        .unwrap_or_else(|| fail()),
                ))
            }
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
    let direct = matches!(action, Some("inspect" | "find"));
    if matches!(action, Some("render" | "replace")) && vars.is_some()
        || action == Some("schema")
        || paths.len()
            != match action {
                Some("inspect") => 1,
                Some("replace") => 3,
                _ => 2,
            }
        || direct && (vars.is_some() || out.is_some())
    {
        fail()
    }
    let file = &paths[0];
    if direct {
        dry = true;
        json = true
    }
    if vars.as_deref() == Some(Path::new("-")) && paths[1] == Path::new("-") {
        fail()
    }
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
        let buf = if action == Some("replace") {
            json!([{"op":"replace","query":paths[1].to_str().ok_or("Expected UTF-8 query")?,"with":paths[2].to_str().ok_or("Expected UTF-8 text")?}]).to_string().into_bytes()
        } else if action == Some("render") {
            let variables: serde_json::Map<String, Value> =
                serde_json::from_slice(&read(&paths[1])?).map_err(|e| e.to_string())?;
            json!([{"op":"render","variables":variables}])
                .to_string()
                .into_bytes()
        } else if direct {
            let op = if action == Some("inspect") {
                json!({"op":"inspect"})
            } else {
                json!({"op":"find","query":paths[1].to_str().ok_or("Expected UTF-8 query")?})
            };
            json!([op]).to_string().into_bytes()
        } else {
            let buf = read(&paths[1])?;
            if let Some(vars) = vars {
                expand(&buf, &read(&vars)?)?
            } else {
                buf
            }
        };
        let ext = dest
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let (bytes, summary) = build(
            (!create).then_some(file.as_path()),
            if direct {
                ""
            } else {
                if ext.is_empty() {
                    return Err("Expected output extension".into());
                }
                &ext
            },
            &buf,
        )?;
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
