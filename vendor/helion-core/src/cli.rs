// Command parsing happens before GTK or the desktop application's single-instance registration.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
pub type Output = Result<Vec<u8>, String>;
pub struct Job {
    pub action: String,
    pub input: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub index: Option<usize>,
}
impl Job {
    pub fn extension(&self) -> String {
        self.output
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
    }
}
fn parse(args: &[std::ffi::OsString]) -> Result<Job, String> {
    let mut args = args;
    let mut index = None;
    if args.len() >= 2 && args[args.len() - 2] == "--index" {
        index = Some(
            args.last()
                .unwrap()
                .to_str()
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| n.checked_sub(1))
                .ok_or("Expected a positive sheet/page number")?,
        );
        args = &args[..args.len() - 2];
    }
    let action = args.first().and_then(|x| x.to_str()).unwrap_or("");
    let (input, output) = match (action, args) {
        ("new", [_, p]) if index.is_none() => (None, Some(p)),
        ("info", [_, p]) if index.is_none() => (Some(p), None),
        ("text", [_, p]) => (Some(p), None),
        ("convert", [_, p, q]) => (Some(p), Some(q)),
        _ => return Err("Invalid arguments. Try --headless --help".into()),
    };
    Ok(Job {
        action: action.into(),
        input: input.map(PathBuf::from),
        output: output.map(PathBuf::from),
        index,
    })
}
// Publish only complete files. An existing file (including a symlink) is never replaced.
fn publish(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = path.with_file_name(format!(".helion-{}", gtk::glib::uuid_string_random()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = file
        .write_all(data)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::hard_link(&tmp, path));
    let _ = fs::remove_file(tmp);
    result.map_err(|e| format!("{}: {e}", path.display()))
}
pub fn dispatch(app: &str, formats: &str, run: impl FnOnce(Job) -> Output) {
    let argv = std::env::args_os().skip(1).collect::<Vec<_>>();
    if !argv.first().is_some_and(|x| x == "--headless") {
        return;
    }
    if argv.len() == 1 || argv[1] == "--help" {
        println!(
            "helion {app} new OUTPUT | info INPUT | text INPUT | convert INPUT OUTPUT\n{formats}\nOutputs must not exist."
        );
        std::process::exit(0)
    }
    let job = parse(&argv[1..]).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    let dest = job.output.clone();
    let result = run(job).and_then(|b| match dest {
        Some(p) => publish(&p, &b),
        None => std::io::stdout()
            .lock()
            .write_all(&b)
            .map_err(|e| e.to_string()),
    });
    if let Err(e) = result {
        eprintln!("helion {app}: {e}");
        std::process::exit(1)
    }
    std::process::exit(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_clobber() {
        let p = std::env::temp_dir().join(gtk::glib::uuid_string_random().as_str());
        publish(&p, b"first").unwrap();
        assert!(publish(&p, b"second").is_err());
        assert_eq!(fs::read(&p).unwrap(), b"first");
        fs::remove_file(p).unwrap();
    }
}
