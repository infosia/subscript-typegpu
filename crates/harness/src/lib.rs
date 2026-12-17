//! The headless development and ship-tier harness.

// T22: library code holds no panic site. A test module allows the lints again.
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

mod ship_session;
pub use ship_session::{load_ship_program_with_exports_in, ExportSession, ShipSession};

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions, TryLockError};
use std::hash::{Hash, Hasher};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use subscript_codegen::{
    emit_c_files_with_options, run_c_aot_configured, NativeLibrary, RunConfig, RunError,
    AOT_ENTRY_C, RUNTIME_STATICLIB_ENV,
};
use subscript_compiler::{CheckOptions, SourceFile};

/// Entry argument accepted by a live development session.
pub use subscript_codegen::EntryArg;
/// In-process development session used by the window host.
pub use subscript_codegen::ReloadSession;
/// File provider and callbacks used by development hosts.
pub use subscript_runtime::ffi::{FileProvider, FileReadCallback, FileWriteCallback};
/// Native facade types and functions used by non-script hosts.
pub use subscript_typegpu_facade as native;

/// Standard modules and host inputs for the configured harness functions.
#[derive(Clone, Copy, Default)]
#[non_exhaustive]
pub struct ProgramConfig<'a> {
    /// Standard modules enabled during checking and execution.
    pub enabled_modules: &'a [&'a str],
    /// Native libraries supplied after the facade library.
    pub native_libraries: &'a [NativeLibrary],
    /// C hook that ship calls before script initialization.
    pub pre_init_hook: Option<&'a str>,
    file_provider: Option<FileProvider>,
}

impl<'a> ProgramConfig<'a> {
    /// Enables the named standard modules.
    #[must_use]
    pub fn with_enabled_modules(mut self, modules: &'a [&'a str]) -> Self {
        self.enabled_modules = modules;
        self
    }

    /// Supplies native libraries for foreign calls.
    #[must_use]
    pub fn with_native_libraries(mut self, libraries: &'a [NativeLibrary]) -> Self {
        self.native_libraries = libraries;
        self
    }

    /// Names the C hook that ship calls before script initialization.
    #[must_use]
    pub fn with_pre_init_hook(mut self, hook: &'a str) -> Self {
        self.pre_init_hook = Some(hook);
        self
    }

    /// Installs the development-tier file provider before script initialization.
    ///
    /// # Safety
    ///
    /// Keep the userdata and callbacks valid while each run or session that uses this config is
    /// alive. Each callback must accept the supplied userdata. Use the provider on the context
    /// owner thread.
    #[must_use]
    pub unsafe fn with_file_provider(mut self, provider: FileProvider) -> Self {
        self.file_provider = Some(provider);
        self
    }

    fn check_options(self) -> CheckOptions {
        let mut options = CheckOptions::default();
        options.enabled_modules = self
            .enabled_modules
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        options
    }
}

fn repository_root() -> PathBuf {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.pop();
    root.pop();
    root
}

const SHIP_BUILD_DIR_ENV: &str = "SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR";
const SHIP_ARCHIVES_MANIFEST: &str = "crates/ship-archives/Cargo.toml";
const FACADE_PACKAGE: &str = "subscript-typegpu-facade";
const RUNTIME_PACKAGE: &str = "subscript-runtime";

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

/// A failed program run and the stdout that it wrote before the failure.
#[derive(Debug)]
#[non_exhaustive]
pub struct RunFailure {
    /// The error text returned by the corresponding non-capturing runner.
    pub message: String,
    /// Raw stdout bytes up to the failure. Empty if the program did not start.
    pub stdout: Vec<u8>,
}

impl RunFailure {
    fn before_start(message: String) -> Self {
        Self {
            message,
            stdout: Vec::new(),
        }
    }
}

impl std::fmt::Display for RunFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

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

fn staticlib_file_name(package: &str, triple: Option<&str>) -> String {
    let crate_name = package.replace('-', "_");
    if triple.map_or(cfg!(target_env = "msvc"), |triple| {
        triple.ends_with("-msvc")
    }) {
        format!("{crate_name}.lib")
    } else {
        format!("lib{crate_name}.a")
    }
}

/// Finds the static library that a nested cargo build produced for `package`.
///
/// The harness carries no JSON dependency, so the search splits the `compiler-artifact` lines on
/// the quote character. It returns an error when no line names the expected file.
fn artifact_path(output: &Output, package: &str, triple: Option<&str>) -> Result<PathBuf, String> {
    let wanted = staticlib_file_name(package, triple);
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

/// Link arguments and the leases for their archives.
struct LinkInputs {
    inputs: Vec<String>,
    _archives: Vec<LinkArchive>,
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
fn retain_link_archive(
    target: &Path,
    source: &Path,
    package: &str,
    triple: Option<&str>,
) -> Result<LinkArchive, String> {
    let mut directory = target.join("link-archives");
    if let Some(triple) = triple {
        directory.push(triple);
    }
    directory.push(package);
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
    build_ship_archive(target, package, None, false).map(|(archive, _)| archive)
}

fn build_ship_archive(
    directory: &Path,
    package: &str,
    triple: Option<&str>,
    print_libraries: bool,
) -> Result<(LinkArchive, Output), String> {
    let subcommand = if print_libraries { "rustc" } else { "build" };
    let _lock = lock_ship_build(directory)?;
    let mut command = cargo_command();
    command.args([
        subcommand,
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
    command.arg(directory);
    if let Some(triple) = triple {
        command.args(["--target", triple]);
    }
    if print_libraries {
        if package == RUNTIME_PACKAGE {
            // Cargo replays the cached native-static-libs note of a git dependency with -vv.
            command.arg("-vv");
        }
        command.args(["--lib", "--", "--print", "native-static-libs"]);
    }
    let output = run_nested_cargo(&mut command, &format!("build {package}"))?;
    let archive = retain_link_archive(
        directory,
        &artifact_path(&output, package, triple)?,
        package,
        triple,
    )?;
    Ok((archive, output))
}

/// Builds an archive and queries the platform libraries needed to link it from C.
fn archive_link_inputs(
    directory: &Path,
    package: &str,
    triple: Option<&str>,
) -> Result<(LinkArchive, Vec<String>), String> {
    let (archive, output) = build_ship_archive(directory, package, triple, true)?;
    for line in String::from_utf8_lossy(&output.stderr)
        .lines()
        .chain(String::from_utf8_lossy(&output.stdout).lines())
    {
        if let Some((_, libraries)) = line.split_once("native-static-libs:") {
            // A JSON message holds the whole note on one line. The list ends at the first
            // escaped newline.
            let libraries = libraries.split("\\n").next().unwrap_or(libraries);
            return Ok((
                archive,
                libraries.split_whitespace().map(str::to_owned).collect(),
            ));
        }
    }
    Err(format!(
        "cargo rustc reported no native static libraries for {package}"
    ))
}

/// Builds an immutable facade archive and retains its lease with the platform link arguments.
fn facade_link_inputs(directory: &Path) -> Result<LinkInputs, String> {
    let (facade, libraries) = archive_link_inputs(directory, FACADE_PACKAGE, None)?;
    let mut inputs = vec![facade.path.to_string_lossy().into_owned()];
    inputs.extend(libraries);
    Ok(LinkInputs {
        inputs,
        _archives: vec![facade],
    })
}

type ShipBuildCache<K, T> = OnceLock<Mutex<BTreeMap<K, Result<T, String>>>>;

/// Returns the release runtime archive path and retains its lease for the process lifetime.
/// `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR` selects the build directory, which defaults to `target/ship-build` below the repository root.
/// The first call for each directory builds the immutable archive with `--release --offline --locked`.
/// Before each call to [`run_ship`], `SUBSCRIPT_RUNTIME_STATICLIB` must name the returned path.
pub fn ensure_runtime_staticlib() -> Result<PathBuf, String> {
    let target = ship_build_dir()?;
    static RUNTIME: ShipBuildCache<PathBuf, LinkArchive> = OnceLock::new();
    RUNTIME
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry(target.clone())
        .or_insert_with(|| build_staticlib(&target, RUNTIME_PACKAGE))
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
fn prepare_program(
    program: &Path,
    modules: &Path,
    enabled_modules: &[&str],
) -> Result<Vec<SourceFile>, ProgramLoadError> {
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
    let support = subscript_typegpu_gen::program_support_with_modules(&files, enabled_modules)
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
    program_files_configured_in(program, modules, ProgramConfig::default())
}

/// Returns the sources and generated support with the configured standard modules enabled.
///
/// # Errors
///
/// Returns a load error or rendered diagnostics if the program or its dependencies are rejected.
pub fn program_files_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<SourceFile>, String> {
    prepare_program(program, modules, config.enabled_modules).map_err(|error| error.to_string())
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
    generated_wgsl_configured_in(program, modules, ProgramConfig::default())
}

/// Returns relative WGSL paths and sources with the configured standard modules enabled.
/// Call on the compiler stack.
///
/// # Errors
///
/// Returns an error if loading, checking, or shader generation fails.
pub fn generated_wgsl_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<(PathBuf, String)>, String> {
    Ok(subscript_typegpu_gen::generate_files_with_modules_in(
        &repository_root().join("lib"),
        program,
        modules,
        config.enabled_modules,
    )?
    .wgsl)
}

/// Compiles one program and returns the session with the host entry names of the program.
///
/// The names come from the checked module's host entry table, which the program file, as the
/// entry module, declares. A library export never appears.
fn load_program_with_exports_and_library(
    program: &Path,
    modules: &Path,
    library: NativeLibrary,
    config: ProgramConfig<'_>,
) -> Result<(ReloadSession, Vec<String>), ProgramLoadError> {
    if config.pre_init_hook.is_some() {
        return Err(ProgramLoadError::message(
            "pre_init_hook requires the ship tier",
        ));
    }
    let files = prepare_program(program, modules, config.enabled_modules)?;
    let module = subscript_compiler::check_program_with(&files, &config.check_options())
        .map_err(|diagnostics| ProgramLoadError::rejected(&files, diagnostics))?;
    let exports = host_entries_in_source_order(&module)
        .into_iter()
        .map(|entry| entry.name.clone())
        .collect();
    let mut libraries = vec![library];
    libraries.extend_from_slice(config.native_libraries);
    let mut run = RunConfig::default()
        .with_enabled_modules(config.enabled_modules)
        .with_native_libraries(&libraries);
    if let Some(provider) = config.file_provider {
        // SAFETY: ProgramConfig requires the same callback and userdata lifetime as RunConfig.
        run = unsafe { run.with_file_provider(provider) };
    }
    match ReloadSession::new_configured(&files, run) {
        Ok(session) => Ok((session, exports)),
        Err(RunError::Rejected(diagnostics)) => {
            Err(ProgramLoadError::rejected(&files, diagnostics))
        }
        Err(error) => Err(ProgramLoadError::message(format!("compile: {error}"))),
    }
}

fn host_entries_in_source_order(
    module: &subscript_compiler::hir::Module,
) -> Vec<&subscript_compiler::hir::HostEntry> {
    let mut entries = module.host_entries.iter().collect::<Vec<_>>();
    entries.sort_by_key(|entry| (entry.pos.line, entry.pos.col));
    entries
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
    load_program_configured_in(program, modules, ProgramConfig::default())
}

/// Compiles a development session with the configured modules, libraries, and file provider.
///
/// # Errors
///
/// Reports an unsupported hook or a source-loading, generator, checker, or JIT error.
pub fn load_program_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<ReloadSession, ProgramLoadError> {
    load_program_with_exports_configured_in(program, modules, config).map(|(session, _)| session)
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
    load_program_with_exports_configured_in(program, modules, ProgramConfig::default())
}

/// Compiles a configured development session and returns its host export names.
///
/// # Errors
///
/// Reports an unsupported hook or a source-loading, generator, checker, or JIT error.
pub fn load_program_with_exports_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<(ReloadSession, Vec<String>), ProgramLoadError> {
    load_program_with_exports_and_library(program, modules, facade_library(), config)
}

/// Calls `main` and steps the session until no async work is pending or the program fails.
///
/// The API layer pumps the facade inside the program's own wait, so this loop only advances the
/// session.
fn run_session(mut session: ReloadSession) -> Result<Vec<u8>, RunFailure> {
    let result = session.call_export("main").and_then(|()| {
        while session.async_pending() != 0 {
            session.async_step()?;
        }
        Ok(())
    });
    let stdout = session.take_output();
    match result {
        Ok(()) => Ok(stdout),
        Err(error) => Err(RunFailure {
            message: error.to_string(),
            stdout,
        }),
    }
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
    static INPUTS: ShipBuildCache<PathBuf, LinkInputs> = OnceLock::new();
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

/// Returns both immutable ship archives and their native link arguments for `target`.
///
/// The arguments are ordered for the C linker. The first call per build directory and target
/// builds the archives. Returned archive paths remain valid while the calling process lives.
/// `SUBSCRIPT_TYPEGPU_SHIP_BUILD_DIR` selects the directory, as in [`ship_link_inputs`].
///
/// # Errors
///
/// Returns an error if the Rust standard library for `target` is missing or the build fails.
pub fn ship_link_inputs_for(target: &str) -> Result<Vec<String>, String> {
    let directory = ship_build_dir()?;
    static INPUTS: ShipBuildCache<(PathBuf, String), LinkInputs> = OnceLock::new();
    INPUTS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .entry((directory.clone(), target.to_owned()))
        .or_insert_with(|| target_link_inputs(&directory, target))
        .as_ref()
        .map(|inputs| inputs.inputs.clone())
        .map_err(Clone::clone)
}

fn target_link_inputs(directory: &Path, triple: &str) -> Result<LinkInputs, String> {
    check_rust_target(triple)?;
    let (facade, facade_libraries) = archive_link_inputs(directory, FACADE_PACKAGE, Some(triple))?;
    let (runtime, runtime_libraries) =
        archive_link_inputs(directory, RUNTIME_PACKAGE, Some(triple))?;
    let mut inputs = vec![
        facade.path.to_string_lossy().into_owned(),
        runtime.path.to_string_lossy().into_owned(),
    ];
    let mut seen = BTreeSet::new();
    for libraries in [facade_libraries, runtime_libraries] {
        let mut libraries = libraries.into_iter();
        while let Some(argument) = libraries.next() {
            // A framework option and its name form one link input.
            let operand = if argument == "-framework" {
                Some(libraries.next().ok_or_else(|| {
                    "native static libraries contain an unnamed framework".to_owned()
                })?)
            } else {
                None
            };
            if seen.insert((argument.clone(), operand.clone())) {
                inputs.push(argument);
                inputs.extend(operand);
            }
        }
    }
    Ok(LinkInputs {
        inputs,
        _archives: vec![facade, runtime],
    })
}

fn check_rust_target(triple: &str) -> Result<(), String> {
    let missing =
        || format!("Rust standard library for {triple} is missing. Run rustup target add {triple}");
    if Path::new(triple).file_name() != Some(OsStr::new(triple)) {
        return Err(missing());
    }
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc)
        .current_dir(repository_root())
        .args(["--print", "sysroot"])
        .output()
        .map_err(|error| format!("find Rust sysroot for {triple}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "find Rust sysroot for {triple}: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let sysroot = String::from_utf8(output.stdout)
        .map_err(|error| format!("read Rust sysroot for {triple}: {error}"))?;
    let sysroot = sysroot.trim_end_matches(['\r', '\n']);
    if !Path::new(sysroot)
        .join("lib/rustlib")
        .join(triple)
        .join("lib")
        .is_dir()
    {
        return Err(missing());
    }
    Ok(())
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
    run_dev_configured_in(program, modules, ProgramConfig::default())
}

/// Runs a configured development program and returns stdout.
///
/// # Errors
///
/// Returns a configuration, load, compilation, or execution error.
pub fn run_dev_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<u8>, String> {
    run_dev_capture_configured_in(program, modules, config).map_err(|failure| failure.message)
}

/// Runs `program` on the development tier with registered modules at `modules` and captures stdout.
///
/// # Errors
///
/// Returns the failure message and any stdout written before a trap or abnormal termination.
pub fn run_dev_capture_in(program: &Path, modules: &Path) -> Result<Vec<u8>, RunFailure> {
    run_dev_capture_configured_in(program, modules, ProgramConfig::default())
}

/// Runs a configured development program and captures stdout.
///
/// # Errors
///
/// Returns the failure message and any stdout written before the failure.
pub fn run_dev_capture_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<u8>, RunFailure> {
    let session = load_program_configured_in(program, modules, config)
        .map_err(|error| RunFailure::before_start(error.to_string()))?;
    run_session(session)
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
    let (session, _) = load_program_with_exports_and_library(
        program,
        modules,
        facade_counting_library(),
        ProgramConfig::default(),
    )
    .map_err(|error| error.to_string())?;
    let bytes = run_session(session).map_err(|failure| failure.message)?;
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

/// Selects the C entry point for emitted ship sources.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShipEntry<'a> {
    /// Emit the standalone C `main` used by [`run_ship_in`].
    Main,
    /// Emit an `int name(void)` entry for a host-owned `main`.
    ///
    /// The name must be a portable C identifier. The names `main`, `call_script_entry`, and
    /// `write_stdout_line` and the prefix `subscript_` are reserved. The function drives the script
    /// and its async work to completion, writes stdout and any trap on stderr, and returns the
    /// standalone entry's exit status.
    Function(&'a str),
}

/// Compile inputs written by [`emit_ship_sources_in`].
#[derive(Debug)]
pub struct ShipSources {
    /// The program and entry translation units, in that order.
    pub c_files: Vec<PathBuf>,
    /// The directory containing the C sources and their headers.
    pub include_dir: PathBuf,
    /// Paths to every file written.
    pub files: Vec<PathBuf>,
}

fn is_ship_function_name(name: &str) -> bool {
    const C11_KEYWORDS: &str = "auto break case char const continue default do double else enum \
        extern float for goto if inline int long register restrict return short signed sizeof \
        static struct switch typedef union unsigned void volatile while _Alignas _Alignof \
        _Atomic _Bool _Complex _Generic _Imaginary _Noreturn _Static_assert _Thread_local";
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !matches!(name, "main" | "call_script_entry" | "write_stdout_line")
        && !name.starts_with("subscript_")
        && !C11_KEYWORDS
            .split_ascii_whitespace()
            .any(|keyword| name == keyword)
}

fn entry_has_identifier(mut source: &str, name: &str) -> bool {
    loop {
        let mut chars = source.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if let Some(comment) = source.strip_prefix("/*") {
            source = comment.split_once("*/").map_or("", |(_, tail)| tail);
        } else if source.starts_with("//") || source.starts_with("#include ") {
            source = source.split_once('\n').map_or("", |(_, tail)| tail);
        } else if matches!(first, '\'' | '"') {
            while let Some(character) = chars.next() {
                if character == first {
                    break;
                }
                if character == '\\' {
                    chars.next();
                }
            }
            source = chars.as_str();
        } else if first.is_ascii_alphanumeric() || first == '_' {
            let end = source
                .find(|character: char| !character.is_ascii_alphanumeric() && character != '_')
                .unwrap_or(source.len());
            let (token, tail) = source.split_at(end);
            if token == name {
                return true;
            }
            source = tail;
        } else {
            source = chars.as_str();
        }
    }
}

fn validate_ship_config(config: ProgramConfig<'_>) -> Result<(), String> {
    if config.file_provider.is_some() {
        return Err("a Rust file provider requires the development tier; use pre_init_hook on the ship tier".to_owned());
    }
    if let Some(hook) = config.pre_init_hook {
        if !is_ship_function_name(hook) || entry_has_identifier(AOT_ENTRY_C, hook) {
            return Err(format!("invalid pre_init_hook name {hook:?}"));
        }
    }
    Ok(())
}

fn ship_function_entry(name: &str) -> Result<String, String> {
    if !is_ship_function_name(name) {
        return Err(format!("invalid ship function name {name:?}"));
    }
    const MAIN_HEADER: &str = "int main(void) {";
    if AOT_ENTRY_C.matches(MAIN_HEADER).count() != 1
        || !AOT_ENTRY_C.lines().any(|line| line == MAIN_HEADER)
    {
        return Err("subscript AOT entry must contain exactly one C main header".to_owned());
    }
    Ok(AOT_ENTRY_C.replacen(MAIN_HEADER, &format!("int {name}(void) {{"), 1))
}

fn ship_entry_with_hook(entry: &str, hook: &str) -> Result<String, String> {
    const DECLARATION: &str =
        "extern void subscript_kick_async_exports(subscript_rt_context *ctx);";
    const INIT: &str = "    call_script_entry(ctx, subscript_init);";
    for anchor in [DECLARATION, INIT] {
        if entry.matches(anchor).count() != 1 || !entry.lines().any(|line| line == anchor) {
            return Err(format!(
                "subscript AOT entry must contain exactly one line {anchor:?}"
            ));
        }
    }
    Ok(entry
        .replacen(
            DECLARATION,
            &format!("{DECLARATION}\nextern void {hook}(subscript_rt_context *ctx);"),
            1,
        )
        .replacen(INIT, &format!("    {hook}(ctx);\n{INIT}"), 1))
}

/// Checks `program` with registered modules at `modules` and writes its C inputs to `out_dir`.
///
/// The check runs on a compiler stack. The output contains the program and entry C files,
/// their generated headers, and the facade header.
///
/// # Errors
///
/// Returns an error if the entry name is invalid, the program fails to load or compile, or
/// a file cannot be written.
pub fn emit_ship_sources_in(
    program: &Path,
    modules: &Path,
    out_dir: &Path,
    entry: ShipEntry<'_>,
) -> Result<ShipSources, String> {
    emit_ship_sources_configured_in(program, modules, out_dir, entry, ProgramConfig::default())
}

/// Writes C sources with the configured standard modules and pre-init hook.
///
/// The caller compiles and links the native libraries, including the hook.
///
/// # Errors
///
/// Reports invalid configuration, source-loading, compilation, or file write errors.
pub fn emit_ship_sources_configured_in(
    program: &Path,
    modules: &Path,
    out_dir: &Path,
    entry: ShipEntry<'_>,
    config: ProgramConfig<'_>,
) -> Result<ShipSources, String> {
    validate_ship_config(config)?;
    let mut entry_source = match entry {
        ShipEntry::Main => None,
        ShipEntry::Function(name) => {
            if config.pre_init_hook == Some(name) {
                return Err(format!(
                    "pre_init_hook must differ from the ship entry name {name:?}"
                ));
            }
            Some(ship_function_entry(name)?)
        }
    };
    if let Some(hook) = config.pre_init_hook {
        entry_source = Some(ship_entry_with_hook(
            entry_source.as_deref().unwrap_or(AOT_ENTRY_C),
            hook,
        )?);
    }
    let options = config.check_options();
    let program = program.to_path_buf();
    let modules = modules.to_path_buf();
    let out_dir = out_dir.to_path_buf();
    run_on_compiler_stack(move || {
        let enabled = options
            .enabled_modules
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let files =
            prepare_program(&program, &modules, &enabled).map_err(|error| error.to_string())?;
        let emitted = emit_c_files_with_options(&files, &out_dir, "program", true, &options)
            .map_err(|error| error.to_string())?;
        let entry = emitted
            .entry
            .ok_or_else(|| "subscript emitted no ship entry".to_owned())?;
        if let Some(entry_source) = entry_source {
            std::fs::write(&entry, entry_source)
                .map_err(|error| format!("write {}: {error}", entry.display()))?;
        }
        let header = out_dir.join("subscript-typegpu.h");
        std::fs::copy(include_directory().join("subscript-typegpu.h"), &header)
            .map_err(|error| format!("copy {}: {error}", header.display()))?;
        let c_files = vec![emitted.source, entry];
        let files = c_files
            .iter()
            .cloned()
            .chain([emitted.host_header, emitted.allocation_metadata, header])
            .collect();
        Ok(ShipSources {
            c_files,
            include_dir: out_dir,
            files,
        })
    })?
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
    run_ship_configured_in(program, modules, ProgramConfig::default())
}

/// Compiles and runs a configured ship program and returns stdout.
/// Set `SUBSCRIPT_RUNTIME_STATICLIB` to the path from [`ensure_runtime_staticlib`].
///
/// # Errors
///
/// Reports configuration, source-loading, compilation, linking, or execution errors.
pub fn run_ship_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<u8>, String> {
    run_ship_capture_configured_in(program, modules, config).map_err(|failure| failure.message)
}

/// Runs `program` on the ship tier with registered modules at `modules` and captures stdout.
/// Set `SUBSCRIPT_RUNTIME_STATICLIB` to the path from [`ensure_runtime_staticlib`].
///
/// # Errors
///
/// Returns the failure message and any stdout written before a trap or abnormal termination.
pub fn run_ship_capture_in(program: &Path, modules: &Path) -> Result<Vec<u8>, RunFailure> {
    run_ship_capture_configured_in(program, modules, ProgramConfig::default())
}

/// Runs a configured ship program and captures stdout.
/// Set `SUBSCRIPT_RUNTIME_STATICLIB` to the path from [`ensure_runtime_staticlib`].
///
/// # Errors
///
/// Returns the failure message and any stdout written before the failure.
pub fn run_ship_capture_configured_in(
    program: &Path,
    modules: &Path,
    config: ProgramConfig<'_>,
) -> Result<Vec<u8>, RunFailure> {
    validate_ship_config(config).map_err(RunFailure::before_start)?;
    check_runtime_staticlib(std::env::var_os(RUNTIME_STATICLIB_ENV).as_deref())
        .map_err(RunFailure::before_start)?;
    let files =
        program_files_configured_in(program, modules, config).map_err(RunFailure::before_start)?;
    let mut libraries = vec![ship_facade_library().map_err(RunFailure::before_start)?];
    libraries.extend_from_slice(config.native_libraries);
    let mut run = RunConfig::default()
        .with_enabled_modules(config.enabled_modules)
        .with_native_libraries(&libraries);
    run.pre_init_hook = config.pre_init_hook;
    run_c_aot_configured(&files, run)
        .map(|output| output.stdout)
        .map_err(|error| {
            let message = error.to_string();
            let stdout = match error {
                RunError::Trap(report) => report.stdout,
                RunError::AbnormalTermination(report) => report.stdout,
                _ => Vec::new(),
            };
            RunFailure { message, stdout }
        })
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
        let first =
            retain_link_archive(&target, &source, package, None).expect("first archive copy");
        assert_archive_unchanged(&first.path, || {
            let repeated =
                retain_link_archive(&target, &source, package, None).expect("reuse archive copy");
            assert_eq!(first.path, repeated.path);
        });
        std::fs::write(&source, b"next build!").expect("rebuilt source archive");
        let next =
            retain_link_archive(&target, &source, package, None).expect("rebuilt archive copy");
        assert_ne!(first.path, next.path);
        assert_eq!(std::fs::read(&first.path).unwrap(), b"first build");
        assert_eq!(std::fs::read(&next.path).unwrap(), b"next build!");
        let old_path = first.path.clone();
        drop(first);
        let repeated =
            retain_link_archive(&target, &source, package, None).expect("remove unused archive");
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
