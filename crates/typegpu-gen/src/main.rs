//! The command-line driver of the TypeGPU generator.
//!
//! `gen <program.ts> --lib <dir> -o <dir> [--modules <dir>]` writes the support module and one `.wgsl` file per
//! pipeline declaration. The harness calls the library in process.

use std::path::PathBuf;
use std::process::ExitCode;

/// Writes the support module and one WGSL file per pipeline declaration (SC13, K16).
///
/// # Errors
///
/// If an argument is absent or unexpected, returns the usage line. If a read, a check, or a write
/// fails, returns the rendered diagnostics or the failure message.
fn run() -> Result<(), String> {
    const USAGE: &str =
        "usage: subscript-typegpu-gen gen <program.ts> --lib <dir> -o <dir> [--modules <dir>]";
    let mut arguments = std::env::args_os().skip(1);
    let command = arguments.next();
    if command.as_deref() != Some(std::ffi::OsStr::new("gen")) {
        return Err(USAGE.to_owned());
    }
    let program = arguments
        .next()
        .map(PathBuf::from)
        .ok_or_else(|| USAGE.to_owned())?;
    let mut library = None;
    let mut output = None;
    let mut modules = None;
    while let Some(option) = arguments.next() {
        let destination = match option.to_str() {
            Some("--lib") if library.is_none() => &mut library,
            Some("-o") if output.is_none() => &mut output,
            Some("--modules") if modules.is_none() => &mut modules,
            _ => return Err(USAGE.to_owned()),
        };
        *destination = Some(PathBuf::from(arguments.next().ok_or(USAGE)?));
    }
    let library = library.ok_or(USAGE)?;
    let output = output.ok_or(USAGE)?;
    let modules = modules
        .as_deref()
        .unwrap_or_else(|| subscript_typegpu_gen::entry_directory(&program));
    if program.extension() != Some(std::ffi::OsStr::new("ts")) {
        return Err(USAGE.to_owned());
    }
    let files = subscript_typegpu_gen::generate_files_in(&library, &program, modules)?;
    for (path, text) in files.support.into_iter().chain(files.wgsl) {
        let destination = output.join(path);
        let directory = destination.parent().ok_or("missing output directory")?;
        std::fs::create_dir_all(directory)
            .map_err(|error| format!("create {}: {error}", directory.display()))?;
        std::fs::write(&destination, text)
            .map_err(|error| format!("write {}: {error}", destination.display()))?;
    }
    Ok(())
}

/// Runs the command on a thread with an 8 MiB stack for the subscript compiler.
/// The Windows main thread has 1 MB, which is too small for some programs.
///
/// # Errors
///
/// Returns an error if thread spawn, thread join, or the command fails.
fn run_on_compiler_stack() -> Result<(), String> {
    let thread = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(run)
        .map_err(|error| format!("spawn compiler thread: {error}"))?;
    thread
        .join()
        .map_err(|_| "join compiler thread: compiler thread panicked".to_owned())?
}

fn main() -> ExitCode {
    match run_on_compiler_stack() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
