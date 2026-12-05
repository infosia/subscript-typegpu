//! The headless development and ship-tier harness.

// T22: library code holds no panic site. An internal failure returns a `ProgramLoadError` or a
// `String` error. A test module allows the lints again.
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented,
    clippy::indexing_slicing
)]

/// The facade export table, plus one wrapper per export that counts its calls (T8).
#[path = "native_symbols.generated.rs"]
#[rustfmt::skip]
pub mod native_symbols_generated;

use std::collections::{BTreeMap, VecDeque};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions, TryLockError};
use std::hash::{Hash, Hasher};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use subscript_codegen::{
    run_c_aot_with_native_libraries, NativeLibrary, RunError, RUNTIME_STATICLIB_ENV,
};
use subscript_compiler::SourceFile;

/// Entry argument accepted by a live development session.
pub use subscript_codegen::EntryArg;
/// In-process development session used by the window host.
pub use subscript_codegen::ReloadSession;
/// Native facade types and functions used by non-script hosts.
pub use subscript_typegpu_facade as native;

fn repository_root() -> PathBuf {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.pop();
    root.pop();
    root
}

const SHIP_BUILD_DIR_ENV: &str = "SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR";
const SHIP_ARCHIVES_MANIFEST: &str = "crates/ship-archives/Cargo.toml";

fn select_ship_build_dir(value: Option<&OsStr>) -> Result<PathBuf, String> {
    match value.filter(|value| !value.is_empty()) {
        Some(path) => {
            std::path::absolute(path).map_err(|error| format!("resolve ship directory: {error}"))
        }
        None => Ok(repository_root().join("target/ship-build")),
    }
}

/// Returns the ship build directory for the current process.
fn ship_build_dir() -> Result<PathBuf, String> {
    select_ship_build_dir(std::env::var_os(SHIP_BUILD_DIR_ENV).as_deref())
}

/// The worker bound of every program loop (T18).
///
/// A ship-tier C compile and a JIT session are memory-bound on the reference machine. The bound
/// matches the build-job count, not the core count.
const PROGRAM_WORKER_COUNT: usize = 4;
/// Holds one program loop at a time, so two test modules never run 8 workers together (T18).
static PROGRAM_POOL_LOCK: Mutex<()> = Mutex::new(());

/// Runs `body` on a thread with the stack that the subscript compiler needs.
/// The dev tier compiles in the calling process on Windows, where the main
/// thread holds 1 MB. This function gives every platform the same stack.
/// Thread spawn and join failures return errors.
pub fn run_on_compiler_stack<T: Send + 'static>(
    body: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let thread = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(body)
        .map_err(|error| format!("spawn compiler thread: {error}"))?;
    thread
        .join()
        .map_err(|payload| format!("join compiler thread: {}", panic_message(payload)))
}

/// Returns the text of a panic payload, or a fixed line when the payload carries no string.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        return (*message).to_owned();
    }
    "program worker panicked without a string message".to_owned()
}

/// Runs per-program work on the shared four-worker pool.
/// Returns results or worker failures in program-path order.
#[doc(hidden)]
pub fn run_program_pool<R, F>(
    mut programs: Vec<PathBuf>,
    task: F,
) -> Result<Vec<(PathBuf, R)>, String>
where
    R: Send,
    F: Fn(&Path) -> R + Sync,
{
    let _pool = PROGRAM_POOL_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    programs.sort();
    let worker_count = PROGRAM_WORKER_COUNT.min(programs.len());
    let queue = Mutex::new(VecDeque::from(programs));
    let outcomes = Mutex::new(Vec::<(PathBuf, Result<R, String>)>::new());
    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| loop {
                let program = queue
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .pop_front();
                let Some(program) = program else { break };
                // A panic in one program becomes that program's failure. The other workers
                // finish their queue and the caller reports every failure at once.
                let outcome =
                    catch_unwind(AssertUnwindSafe(|| task(&program))).map_err(panic_message);
                outcomes
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push((program, outcome));
            });
        }
    });
    let mut outcomes = outcomes
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // T18: the report follows program order, whatever order the workers finished in.
    outcomes.sort_by(|left, right| left.0.cmp(&right.0));
    let failures = outcomes
        .iter()
        .filter_map(|(program, outcome)| {
            outcome.as_ref().err().map(|error| {
                let name = program
                    .file_name()
                    .and_then(OsStr::to_str)
                    .unwrap_or("<program>");
                format!("{name}: {error}")
            })
        })
        .collect::<Vec<_>>();
    if !failures.is_empty() {
        return Err(failures.join("\n"));
    }
    outcomes
        .into_iter()
        .map(|(program, outcome)| {
            let value = outcome
                .map_err(|error| format!("program pool omitted the reported failure: {error}"))?;
            Ok((program, value))
        })
        .collect()
}

/// A failure to prepare or compile a development program.
#[derive(Debug)]
pub struct ProgramLoadError {
    diagnostics: Option<String>,
    summary: String,
}

impl ProgramLoadError {
    /// Builds an error that carries a summary alone.
    fn message(message: impl Into<String>) -> Self {
        Self {
            diagnostics: None,
            summary: message.into(),
        }
    }

    /// Builds an error that carries the rendered compiler diagnostics of a rejected program.
    ///
    /// `files` must hold every file the diagnostics point into, because the renderer resolves a
    /// position through that list.
    fn rejected(files: &[SourceFile], diagnostics: Vec<subscript_compiler::Diagnostic>) -> Self {
        Self {
            summary: format!("compile: rejected with {} diagnostic(s)", diagnostics.len()),
            diagnostics: Some(subscript_compiler::render_diagnostics(files, &diagnostics)),
        }
    }

    /// Returns compiler diagnostics for a rejected program.
    #[must_use]
    pub fn diagnostics(&self) -> Option<&str> {
        self.diagnostics.as_deref()
    }

    /// Returns the one-line failure summary.
    #[must_use]
    pub fn summary(&self) -> &str {
        &self.summary
    }
}

impl std::fmt::Display for ProgramLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(diagnostics) = &self.diagnostics {
            writeln!(formatter, "{diagnostics}")?;
        }
        formatter.write_str(&self.summary)
    }
}

impl std::error::Error for ProgramLoadError {}

/// Builds a cargo command that runs in the repository root with a bounded job count.
///
/// The nested build inherits `CARGO` from the outer run, so it runs the same binary. It also
/// inherits `CARGO_BUILD_JOBS`, so the two builds never oversubscribe the machine.
fn cargo_command() -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(repository_root()).env(
        "CARGO_BUILD_JOBS",
        std::env::var_os("CARGO_BUILD_JOBS").unwrap_or_else(|| "4".into()),
    );
    command
}

/// Runs one nested cargo command and returns its output.
///
/// `action` names the step in both error forms. A non-zero exit returns an error that carries
/// cargo's stderr, because the caller reads the JSON messages on stdout.
fn run_nested_cargo(command: &mut Command, action: &str) -> Result<Output, String> {
    let output = command
        .output()
        .map_err(|error| format!("run nested cargo for {action}: {error}"))?;
    if output.status.success() {
        return Ok(output);
    }
    Err(format!(
        "nested cargo failed for {action}:\n{}",
        String::from_utf8_lossy(&output.stderr)
    ))
}

fn staticlib_file_name(package: &str) -> String {
    let crate_name = package.replace('-', "_");
    if cfg!(target_env = "msvc") {
        format!("{crate_name}.lib")
    } else {
        format!("lib{crate_name}.a")
    }
}

/// Finds the static library that a nested cargo build produced for `package`.
///
/// The harness carries no JSON dependency, so the search splits the `compiler-artifact` lines on
/// the quote character. It returns an error when no line names the expected file.
fn artifact_path(output: &Output, package: &str) -> Result<PathBuf, String> {
    let wanted = staticlib_file_name(package);
    let crate_name = package.replace('-', "_");
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if !line.contains("\"compiler-artifact\"") || !line.contains(&crate_name) {
            continue;
        }
        for piece in line.split('"') {
            // A JSON string doubles the Windows path separator. The compare needs the raw form.
            let path = PathBuf::from(piece.replace("\\\\", "\\"));
            if path.file_name() == Some(OsStr::new(&wanted)) {
                return Ok(path);
            }
        }
    }
    Err(format!(
        "nested cargo produced no {wanted} artifact for {package}"
    ))
}

/// An immutable archive with a shared lease that protects it from cache cleanup.
struct LinkArchive {
    path: PathBuf,
    _lease: File,
}

/// The facade link arguments and the lease for their archive.
struct FacadeLinkInputs {
    inputs: Vec<String>,
    _archive: LinkArchive,
}

/// Serializes nested cargo commands and archive publication across processes.
fn lock_ship_build(target: &Path) -> Result<File, String> {
    std::fs::create_dir_all(target).map_err(|error| format!("create ship target: {error}"))?;
    let lock = open_archive_lock(&target.join("link-archives.lock"))?;
    lock.lock()
        .map_err(|error| format!("lock ship build: {error}"))?;
    Ok(lock)
}

/// Opens a persistent lock file without a content change.
fn open_archive_lock(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|error| format!("open archive lock {}: {error}", path.display()))
}

/// Copies an archive to an immutable content key under the ship-build lock.
/// Shared leases retain active versions. An exclusive lease permits removal of an unused version.
/// A byte comparison rejects a hash collision before any archive reaches the linker.
fn retain_link_archive(target: &Path, source: &Path, package: &str) -> Result<LinkArchive, String> {
    let directory = target.join("link-archives").join(package);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("create archive directory: {error}"))?;
    let contents = std::fs::read(source)
        .map_err(|error| format!("read archive {}: {error}", source.display()))?;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    contents.hash(&mut hash);
    let extension = source.extension().unwrap_or_else(|| OsStr::new("a"));
    let path = directory
        .join(format!("{:016x}", hash.finish()))
        .with_extension(extension);
    if path.exists() {
        let existing =
            std::fs::read(&path).map_err(|error| format!("read retained archive: {error}"))?;
        if existing != contents {
            return Err(format!("archive content key collision: {}", path.display()));
        }
    } else {
        let temporary = directory.join("archive.tmp");
        std::fs::write(&temporary, &contents)
            .map_err(|error| format!("write archive copy: {error}"))?;
        std::fs::rename(&temporary, &path)
            .map_err(|error| format!("publish archive copy: {error}"))?;
    }
    let lease = open_archive_lock(&path.with_extension("lock"))?;
    lease
        .lock_shared()
        .map_err(|error| format!("retain archive lease: {error}"))?;
    for entry in
        std::fs::read_dir(&directory).map_err(|error| format!("read archive directory: {error}"))?
    {
        let candidate = entry
            .map_err(|error| format!("read archive entry: {error}"))?
            .path();
        if candidate == path || candidate.extension() != Some(extension) {
            continue;
        }
        let lease_path = candidate.with_extension("lock");
        let unused = open_archive_lock(&lease_path)?;
        match unused.try_lock() {
            Ok(()) => {
                std::fs::remove_file(&candidate)
                    .map_err(|error| format!("remove unused archive: {error}"))?;
                drop(unused);
                std::fs::remove_file(&lease_path)
                    .map_err(|error| format!("remove unused archive lease: {error}"))?;
            }
            Err(TryLockError::WouldBlock) => {}
            Err(error) => return Err(format!("lock unused archive: {error}")),
        }
    }
    Ok(LinkArchive {
        path,
        _lease: lease,
    })
}

/// Builds a release static library and retains an immutable copy under the ship-build lock.
/// The returned lease protects the copy until the caller releases it.
fn build_staticlib(target: &Path, package: &str) -> Result<LinkArchive, String> {
    let _lock = lock_ship_build(target)?;
    let mut command = cargo_command();
    command.args([
        "build",
        "--manifest-path",
        SHIP_ARCHIVES_MANIFEST,
        "--locked",
        "--offline",
        "--release",
        "-p",
        package,
        "--message-format=json",
        "--target-dir",
    ]);
    command.arg(target);
    let output = run_nested_cargo(&mut command, &format!("build {package}"))?;
    retain_link_archive(target, &artifact_path(&output, package)?, package)
}

/// Builds an immutable facade archive and retains its lease with the platform link arguments.
///
/// The facade links `libloading` and the platform dynamic loader (L5), which the C link of a
/// ship-tier program must repeat. `cargo rustc --print native-static-libs` names them.
fn facade_link_inputs(target: &Path) -> Result<FacadeLinkInputs, String> {
    let _lock = lock_ship_build(target)?;
    let mut command = cargo_command();
    command.args([
        "rustc",
        "--manifest-path",
        SHIP_ARCHIVES_MANIFEST,
        "--locked",
        "--offline",
        "--release",
        "-p",
        "subscript-typegpu-facade",
        "--message-format=json",
        "--target-dir",
    ]);
    command
        .arg(target)
        .args(["--", "--print", "native-static-libs"]);
    let output = run_nested_cargo(
        &mut command,
        "build facade and query native static libraries",
    )?;
    let package = "subscript-typegpu-facade";
    let facade = retain_link_archive(target, &artifact_path(&output, package)?, package)?;
    for line in String::from_utf8_lossy(&output.stderr)
        .lines()
        .chain(String::from_utf8_lossy(&output.stdout).lines())
    {
        if let Some((_, libraries)) = line.split_once("native-static-libs:") {
            // A JSON message holds the whole note on one line. The list ends at the first
            // escaped newline.
            let libraries = libraries.split("\\n").next().unwrap_or(libraries);
            let mut inputs = vec![facade.path.to_string_lossy().into_owned()];
            inputs.extend(libraries.split_whitespace().map(str::to_owned));
            return Ok(FacadeLinkInputs {
                inputs,
                _archive: facade,
            });
        }
    }
    Err("cargo rustc reported no native static libraries for the facade".to_owned())
}

type DirectoryCache<T> = OnceLock<Mutex<BTreeMap<PathBuf, Result<T, String>>>>;

/// Returns the release runtime archive path and retains its lease for the process lifetime.
/// `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR` selects the build directory, which defaults to `target/ship-build` below the repository root.
/// The first call for each directory builds the immutable archive with `--release --offline --locked`.
/// Before each call to [`run_ship`], `SUBSCRIPT_RUNTIME_STATICLIB` must name the returned path.
pub fn ensure_runtime_staticlib() -> Result<PathBuf, String> {
    let target = ship_build_dir()?;
    static RUNTIME: DirectoryCache<LinkArchive> = OnceLock::new();
    RUNTIME
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(target.clone())
        .or_insert_with(|| build_staticlib(&target, "subscript-runtime"))
        .as_ref()
        .map(|archive| archive.path.clone())
        .map_err(Clone::clone)
}

/// Returns the directory that holds the generated `subscript-typegpu.h`.
///
/// Both tiers compile against that header, so the dev-tier session and the ship-tier C build
/// receive the same include path.
fn include_directory() -> PathBuf {
    repository_root().join("crates/facade")
}

/// The address and element count of the facade coverage counter array.
#[derive(Clone, Copy)]
struct CoverageMemory {
    address: usize,
    len: usize,
}

/// The one coverage allocation of the process. A failure stays recorded and repeats its message.
static COVERAGE_MEMORY: OnceLock<Result<CoverageMemory, String>> = OnceLock::new();

/// Returns the per-export counter array, and allocates it on the first call.
///
/// On Unix the array lives in one anonymous shared mapping, because the dev-tier runner forks
/// and the child must count into the parent's array. Other platforms leak one boxed slice.
fn coverage_counts() -> Result<&'static [AtomicU64], String> {
    let memory = COVERAGE_MEMORY
        .get_or_init(|| {
            let len = native_symbols_generated::facade_export_names().len();
            #[cfg(unix)]
            let address = {
                let byte_len = len
                    .checked_mul(std::mem::size_of::<AtomicU64>())
                    .ok_or_else(|| "facade coverage array size".to_owned())?;
                // SAFETY: The anonymous shared mapping remains live for the process lifetime.
                // Its zeroed storage is valid for `AtomicU64`.
                let address = unsafe {
                    libc::mmap(
                        std::ptr::null_mut(),
                        byte_len,
                        libc::PROT_READ | libc::PROT_WRITE,
                        libc::MAP_SHARED | libc::MAP_ANON,
                        -1,
                        0,
                    )
                };
                if address == libc::MAP_FAILED {
                    return Err("allocate facade coverage counters".to_owned());
                }
                address as usize
            };
            #[cfg(not(unix))]
            let address = {
                let counters = (0..len)
                    .map(|_| AtomicU64::new(0))
                    .collect::<Vec<_>>()
                    .into_boxed_slice();
                // SAFETY: The leaked allocation remains live for the process lifetime.
                // Each counter starts at zero with valid `AtomicU64` storage.
                Box::leak(counters).as_ptr() as usize
            };
            Ok(CoverageMemory { address, len })
        })
        .as_ref()
        .map_err(Clone::clone)?;
    // SAFETY: `coverage_counts` creates this process-lifetime storage at exactly
    // `len * size_of::<AtomicU64>()` bytes and never changes its address or length.
    Ok(unsafe { std::slice::from_raw_parts(memory.address as *const AtomicU64, memory.len) })
}

/// Counts one call of the facade export at `index` in `facade_export_names()`.
///
/// The generated native symbol wrappers call this. The counters live in one shared anonymous
/// mapping, so a forked dev-tier child records into the parent's array.
///
/// Ignores an index outside the export table or unavailable counters.
pub(crate) fn coverage_hit(index: usize) {
    if let Ok(counters) = coverage_counts() {
        if let Some(counter) = counters.get(index) {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn coverage_reset() -> Result<(), String> {
    for counter in coverage_counts()? {
        counter.store(0, Ordering::Relaxed);
    }
    Ok(())
}

/// Returns the names of the facade exports whose counter is not zero.
fn coverage_reached() -> Result<Vec<String>, String> {
    Ok(native_symbols_generated::facade_export_names()
        .iter()
        .zip(coverage_counts()?)
        .filter(|(_, counter)| counter.load(Ordering::Relaxed) != 0)
        .map(|(name, _)| (*name).to_owned())
        .collect())
}

/// Returns the facade library for the ship tier, with the archive and its platform libraries.
///
/// The link inputs are empty on the dev tier, because the JIT calls the exports that this
/// process already links.
fn ship_facade_library() -> Result<NativeLibrary, String> {
    let inputs = ship_link_inputs()?.into_iter().map(PathBuf::from).collect();
    // SAFETY: the generated table contains static facade exports with
    // the signatures declared by the committed ambient mirror.
    Ok(unsafe {
        NativeLibrary::new(
            vec![include_directory()],
            inputs,
            native_symbols_generated::facade_symbols(),
        )
    })
}

/// Loads the program and its dependencies and generates its support module.
///
/// Returns a rejection that carries the rendered diagnostics when a check or the generation
/// fails.
fn prepare_program(program: &Path, modules: &Path) -> Result<Vec<SourceFile>, ProgramLoadError> {
    let mut files = subscript_typegpu_gen::load_program_files_in(
        &repository_root().join("lib"),
        program,
        modules,
    )
    .map_err(|error| match error {
        subscript_typegpu_gen::LibraryLoadError::Read(message) => {
            ProgramLoadError::message(message)
        }
        subscript_typegpu_gen::LibraryLoadError::Parse { file, diagnostics } => {
            ProgramLoadError::rejected(&[file], diagnostics)
        }
    })?;
    let support = subscript_typegpu_gen::program_support(&files)
        .map_err(|diagnostics| ProgramLoadError::rejected(&files, diagnostics))?;
    files.extend(support);
    Ok(files)
}

/// Loads the library and application modules, the entry, and its generated support module.
pub fn program_files(program: &Path) -> Result<Vec<SourceFile>, String> {
    program_files_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Returns the sources and generated support for `program` with registered modules at `modules`.
///
/// # Errors
///
/// Returns a load error or rendered diagnostics if the program or its dependencies are rejected.
pub fn program_files_in(program: &Path, modules: &Path) -> Result<Vec<SourceFile>, String> {
    prepare_program(program, modules).map_err(|error| error.to_string())
}

/// Returns the WGSL files of [`subscript_typegpu_gen::generate_files`] for one program.
///
/// The library directory is the repository `lib` directory, the same one that [`load_program`]
/// uses. The function runs no child process. It needs the 8 MiB compiler stack. Call it inside
/// [`run_on_compiler_stack`]. If the load, generation, or check fails, returns the error text of
/// `generate_files`.
pub fn generated_wgsl(program: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    generated_wgsl_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Returns the relative WGSL paths and shader sources of `program` with registered modules at
/// `modules`. Call on the compiler stack.
///
/// # Errors
///
/// Returns an error if loading, checking, or shader generation fails.
pub fn generated_wgsl_in(program: &Path, modules: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    Ok(
        subscript_typegpu_gen::generate_files_in(&repository_root().join("lib"), program, modules)?
            .wgsl,
    )
}

/// Compiles one program into a development session against `library`.
fn load_program_with_library(
    program: &Path,
    modules: &Path,
    library: NativeLibrary,
) -> Result<ReloadSession, ProgramLoadError> {
    load_program_with_exports_and_library(program, modules, library).map(|(session, _)| session)
}

/// Compiles one program and returns the session with the host entry names of the program.
///
/// The names come from the checked module's host entry table, which the program file, as the
/// entry module, declares. A library export never appears.
fn load_program_with_exports_and_library(
    program: &Path,
    modules: &Path,
    library: NativeLibrary,
) -> Result<(ReloadSession, Vec<String>), ProgramLoadError> {
    let files = prepare_program(program, modules)?;
    let module = subscript_compiler::check_program(&files)
        .map_err(|diagnostics| ProgramLoadError::rejected(&files, diagnostics))?;
    // The result lists the entries in export order, which is their source order.
    let mut entries = module.host_entries.iter().collect::<Vec<_>>();
    entries.sort_by_key(|entry| (entry.pos.line, entry.pos.col));
    let exports = entries.iter().map(|entry| entry.name.clone()).collect();
    match ReloadSession::new_with_native_libraries(&files, &[library]) {
        Ok(session) => Ok((session, exports)),
        Err(RunError::Rejected(diagnostics)) => {
            Err(ProgramLoadError::rejected(&files, diagnostics))
        }
        Err(error) => Err(ProgramLoadError::message(format!("compile: {error}"))),
    }
}

/// Generates, checks, and compiles one program into a development session.
pub fn load_program(program: &Path) -> Result<ReloadSession, ProgramLoadError> {
    load_program_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Compiles `program` with registered modules at `modules` and returns its development session.
///
/// # Errors
///
/// Reports source-loading, generator, checker, and JIT errors.
pub fn load_program_in(program: &Path, modules: &Path) -> Result<ReloadSession, ProgramLoadError> {
    load_program_with_library(program, modules, facade_library())
}

/// Loads a development session and returns its checked entry function names.
pub fn load_program_with_exports(
    program: &Path,
) -> Result<(ReloadSession, Vec<String>), ProgramLoadError> {
    load_program_with_exports_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Compiles `program` with registered modules at `modules` and returns its session and host exports.
///
/// # Errors
///
/// Reports source-loading, generator, checker, and JIT errors.
pub fn load_program_with_exports_in(
    program: &Path,
    modules: &Path,
) -> Result<(ReloadSession, Vec<String>), ProgramLoadError> {
    load_program_with_exports_and_library(program, modules, facade_library())
}

/// Calls `main`, steps the session until no async work is pending, and returns the raw output.
///
/// The API layer pumps the facade inside the program's own wait, so this loop only advances the
/// session.
fn run_session(mut session: ReloadSession) -> Result<Vec<u8>, String> {
    session
        .call_export("main")
        .map_err(|error| error.to_string())?;
    while session.async_pending() != 0 {
        session.async_step().map_err(|error| error.to_string())?;
    }
    Ok(session.take_output())
}

/// Returns the facade symbols and include directory for the dev tier.
pub fn facade_library() -> NativeLibrary {
    // SAFETY: the generated table contains static facade exports with
    // the signatures declared by the committed ambient mirror.
    unsafe {
        NativeLibrary::new(
            vec![include_directory()],
            Vec::new(),
            native_symbols_generated::facade_symbols(),
        )
    }
}

/// Returns the facade library whose wrappers count each export call for the coverage run.
fn facade_counting_library() -> NativeLibrary {
    // SAFETY: the generated table contains ABI-preserving wrappers for the same
    // static facade exports declared by the committed ambient mirror.
    unsafe {
        NativeLibrary::new(
            vec![include_directory()],
            Vec::new(),
            native_symbols_generated::facade_counting_symbols(),
        )
    }
}

/// Returns an immutable facade archive path and its platform libraries.
/// `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR` selects the build directory, which defaults to `target/ship-build` below the repository root.
/// The first call for each directory builds the archive and retains its lease for the process lifetime.
pub fn ship_link_inputs() -> Result<Vec<String>, String> {
    let target = ship_build_dir()?;
    static INPUTS: DirectoryCache<FacadeLinkInputs> = OnceLock::new();
    INPUTS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(target.clone())
        .or_insert_with(|| facade_link_inputs(&target))
        .as_ref()
        .map(|inputs| inputs.inputs.clone())
        .map_err(Clone::clone)
}

/// Runs one program through the development JIT.
pub fn run_dev(program: &Path) -> Result<Vec<u8>, String> {
    run_dev_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Runs `program` on the development tier with registered modules at `modules` and returns stdout.
///
/// # Errors
///
/// Returns a load, compilation, or execution error if the program cannot finish.
pub fn run_dev_in(program: &Path, modules: &Path) -> Result<Vec<u8>, String> {
    run_session(load_program_in(program, modules).map_err(|error| error.to_string())?)
}

/// Runs one program through the development JIT and returns the facade exports reached.
pub fn run_dev_with_coverage(program: &Path) -> Result<(Vec<u8>, Vec<String>), String> {
    run_dev_with_coverage_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Runs `program` with registered modules at `modules` and returns stdout and the facade exports called.
///
/// # Errors
///
/// Reports failures from coverage collection, loading, compilation, or execution.
pub fn run_dev_with_coverage_in(
    program: &Path,
    modules: &Path,
) -> Result<(Vec<u8>, Vec<String>), String> {
    coverage_reset()?;
    let session = load_program_with_library(program, modules, facade_counting_library())
        .map_err(|error| error.to_string())?;
    let bytes = run_session(session)?;
    Ok((bytes, coverage_reached()?))
}

/// Separates a dev program's stderr from its facade coverage report.
pub const COVERAGE_SEPARATOR: &str = "--- subscript-typegpu coverage ---";

fn check_runtime_staticlib(value: Option<&OsStr>) -> Result<(), String> {
    if value.is_some_and(|path| !path.is_empty()) {
        Ok(())
    } else {
        Err(format!(
            "set {RUNTIME_STATICLIB_ENV} to the path returned by ensure_runtime_staticlib()"
        ))
    }
}

/// Runs one program through the emitted-C ship tier.
/// A nonempty `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR` selects the build directory.
/// Before each call, `SUBSCRIPT_RUNTIME_STATICLIB` must name the path from [`ensure_runtime_staticlib`].
/// If the variable is absent or empty, this function returns an error before code generation.
pub fn run_ship(program: &Path) -> Result<Vec<u8>, String> {
    run_ship_in(program, subscript_typegpu_gen::entry_directory(program))
}

/// Compiles and runs `program` on the ship tier with registered modules at `modules` and returns stdout.
/// Set `SUBSCRIPT_RUNTIME_STATICLIB` to the path from [`ensure_runtime_staticlib`].
///
/// # Errors
///
/// Reports missing runtime configuration, source-loading, compilation, linking, or execution errors.
pub fn run_ship_in(program: &Path, modules: &Path) -> Result<Vec<u8>, String> {
    check_runtime_staticlib(std::env::var_os(RUNTIME_STATICLIB_ENV).as_deref())?;
    run_c_aot_with_native_libraries(
        &program_files_in(program, modules)?,
        &[ship_facade_library()?],
    )
    .map_err(|error| error.to_string())
}

/// Returns the existing backend shared library named by the process environment.
pub fn backend_lib() -> Result<Option<PathBuf>, String> {
    let Some(value) =
        std::env::var_os("SUBSCRIPT_TYPEGPU_BACKEND_LIB").filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let path = PathBuf::from(value);
    if path.is_file() {
        Ok(Some(path))
    } else {
        Err(format!(
            "SUBSCRIPT_TYPEGPU_BACKEND_LIB points at {}, which is not a file",
            path.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing
    )]

    use super::*;

    #[test]
    fn ship_requires_runtime_staticlib() {
        for value in [None, Some(OsStr::new(""))] {
            let error = check_runtime_staticlib(value).expect_err("missing runtime archive");
            assert!(error.contains("SUBSCRIPT_RUNTIME_STATICLIB"), "{error}");
            assert!(error.contains("ensure_runtime_staticlib"), "{error}");
        }
        assert_eq!(
            check_runtime_staticlib(Some(OsStr::new("libsubscript_runtime.a"))),
            Ok(())
        );
    }

    #[test]
    fn ship_build_directory_selection() {
        let default = repository_root().join("target").join("ship-build");
        let cwd = std::env::current_dir().expect("current directory");
        let absolute = cwd.join("caller-build");
        for (value, expected) in [
            (None, &default),
            (Some(OsStr::new("")), &default),
            (Some(absolute.as_os_str()), &absolute),
            (Some(OsStr::new("caller-build")), &absolute),
        ] {
            assert_eq!(
                select_ship_build_dir(value).expect("ship directory"),
                *expected
            );
        }
    }

    fn assert_archive_unchanged(path: &Path, rebuild: impl FnOnce()) {
        let contents = std::fs::read(path).expect("read archive");
        #[cfg(unix)]
        let inode = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(path).expect("archive metadata").ino()
        };
        rebuild();
        assert_eq!(std::fs::read(path).expect("archive still exists"), contents);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(
                std::fs::metadata(path).expect("archive metadata").ino(),
                inode
            );
        }
    }

    #[test]
    fn archive_cache_retains_active_versions_and_removes_unused_versions() {
        let target = ship_build_dir().expect("ship directory");
        let _lock = lock_ship_build(&target).expect("ship build lock");
        let package = "archive-cache-test";
        let directory = target.join("link-archives").join(package);
        let source = target.join("archive-cache-test.a");
        std::fs::write(&source, b"first build").expect("first source archive");
        let first = retain_link_archive(&target, &source, package).expect("first archive copy");
        assert_archive_unchanged(&first.path, || {
            let repeated =
                retain_link_archive(&target, &source, package).expect("reuse archive copy");
            assert_eq!(first.path, repeated.path);
        });
        std::fs::write(&source, b"next build!").expect("rebuilt source archive");
        let next = retain_link_archive(&target, &source, package).expect("rebuilt archive copy");
        assert_ne!(first.path, next.path);
        assert_eq!(std::fs::read(&first.path).unwrap(), b"first build");
        assert_eq!(std::fs::read(&next.path).unwrap(), b"next build!");
        let old_path = first.path.clone();
        drop(first);
        let repeated =
            retain_link_archive(&target, &source, package).expect("remove unused archive");
        assert_eq!(next.path, repeated.path);
        assert!(!old_path.exists());
        assert!(!old_path.with_extension("lock").exists());
        drop(next);
        drop(repeated);
        std::fs::remove_dir_all(directory).expect("remove archive test cache");
        std::fs::remove_file(source).expect("remove archive test source");
    }

    #[test]
    fn facade_archive_survives_nested_cargo() {
        let inputs = ship_link_inputs().expect("facade link inputs");
        assert_archive_unchanged(Path::new(&inputs[0]), || {
            facade_link_inputs(&ship_build_dir().unwrap()).expect("repeat facade cargo command");
        });
    }

    #[test]
    fn runtime_archive_survives_nested_cargo() {
        let path = ensure_runtime_staticlib().expect("runtime archive");
        assert_archive_unchanged(&path, || {
            build_staticlib(&ship_build_dir().unwrap(), "subscript-runtime")
                .expect("repeat runtime cargo command");
        });
    }

    #[test]
    fn coverage_ignores_out_of_range_indices_and_counts_valid_calls() {
        coverage_reset().expect("reset coverage");
        let counters = coverage_counts().expect("coverage counters");
        assert!(!counters.is_empty());
        coverage_hit(counters.len());
        coverage_hit(usize::MAX);
        assert!(coverage_reached().expect("coverage report").is_empty());
        coverage_hit(0);
        coverage_hit(0);
        coverage_hit(counters.len() - 1);
        assert_eq!(counters[0].load(Ordering::Relaxed), 2);
        assert_eq!(counters[counters.len() - 1].load(Ordering::Relaxed), 1);
        let names = native_symbols_generated::facade_export_names();
        assert_eq!(
            coverage_reached().expect("coverage report"),
            vec![names[0], names[names.len() - 1]]
        );
        coverage_reset().expect("reset coverage");
        assert!(coverage_reached().expect("coverage report").is_empty());
    }
}
