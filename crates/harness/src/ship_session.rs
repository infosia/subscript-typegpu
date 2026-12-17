use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fmt::Write;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use libloading::Library;
use subscript_codegen::{
    add_c11_optimized_flags, add_executable_output, add_object_directory, emit_c_files,
    host_c_compiler, include_directory_arg, runtime_staticlib_path, runtime_system_libraries,
    tool_output_report, unreferenced_code_removal_arguments, RunError, RUNTIME_STATICLIB_ENV,
};
use subscript_compiler::Type;

use super::{
    ensure_runtime_staticlib, host_entries_in_source_order, include_directory,
    native_symbols_generated, prepare_program, run_on_compiler_stack, EntryArg, ProgramLoadError,
    ReloadSession, RunFailure,
};

/// The host interface shared by development and ship sessions.
pub trait ExportSession {
    /// Calls the named export with arguments matching its checked signature.
    ///
    /// Returns a failure for an unknown export, an invalid argument list, or a trap.
    fn call_export_with(&mut self, name: &str, args: &[EntryArg]) -> Result<(), RunFailure>;

    /// Returns the number of async jobs that a checkpoint can advance.
    fn async_pending(&self) -> usize;

    /// Runs one async checkpoint and returns the remaining pending work or a trap.
    fn async_step(&mut self) -> Result<usize, RunFailure>;

    /// Takes buffered stdout. Returning a trap failure drains the buffer.
    fn take_output(&mut self) -> Vec<u8>;
}

impl ExportSession for ReloadSession {
    fn call_export_with(&mut self, name: &str, args: &[EntryArg]) -> Result<(), RunFailure> {
        self.call_export_with(name, args)
            .map_err(|error| reload_failure(self, error))
    }

    fn async_pending(&self) -> usize {
        self.async_pending()
    }

    fn async_step(&mut self) -> Result<usize, RunFailure> {
        self.async_step()
            .map_err(|error| reload_failure(self, error))
    }

    fn take_output(&mut self) -> Vec<u8> {
        self.take_output()
    }
}

fn reload_failure(session: &mut ReloadSession, error: RunError) -> RunFailure {
    match error {
        RunError::Trap(report) => RunFailure {
            message: report.message,
            stdout: session.take_output(),
        },
        _ => RunFailure::before_start(error.to_string()),
    }
}

const SESSION_PREFIX: &str = "subscript_typegpu_session_";

const SESSION_ENTRY_C: &str = r#"#include "program.h"
#include <string.h>

#if defined(_WIN32)
#define SUBSCRIPT_TYPEGPU_SESSION_EXPORT __declspec(dllexport)
#else
#define SUBSCRIPT_TYPEGPU_SESSION_EXPORT __attribute__((visibility("default")))
#endif

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
subscript_rt_context *subscript_typegpu_session_context_new(void)
{
    return subscript_rt_ctx_new();
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
void subscript_typegpu_session_context_release(subscript_rt_context *ctx)
{
    subscript_rt_ctx_release(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
void subscript_typegpu_session_init(subscript_rt_context *ctx)
{
    subscript_init(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
void subscript_typegpu_session_enter_script(subscript_rt_context *ctx)
{
    subscript_rt_ctx_enter_script(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
void subscript_typegpu_session_exit_script(subscript_rt_context *ctx)
{
    subscript_rt_ctx_exit_script(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
uint64_t subscript_typegpu_session_async_pending(const subscript_rt_context *ctx)
{
    return subscript_rt_ctx_async_pending(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
uint64_t subscript_typegpu_session_async_step(subscript_rt_context *ctx)
{
    return subscript_rt_ctx_async_step(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
uint32_t subscript_typegpu_session_trap_kind(const subscript_rt_context *ctx)
{
    return subscript_rt_ctx_trap_kind(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
const uint8_t *subscript_typegpu_session_trap_message(const subscript_rt_context *ctx, uint64_t *len)
{
    return subscript_rt_ctx_trap_message(ctx, len);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
int32_t subscript_typegpu_session_clear_trap(subscript_rt_context *ctx)
{
    return subscript_rt_ctx_clear_trap(ctx);
}

SUBSCRIPT_TYPEGPU_SESSION_EXPORT
void subscript_typegpu_session_set_print_observer(
    subscript_rt_context *ctx, subscript_rt_print_observer observer, void *userdata)
{
    subscript_rt_ctx_set_print_observer(ctx, observer, userdata);
}
"#;

const BUILD_DIRECTORY_PREFIX: &str = "subscript-typegpu-session-";

struct BuildDirectory {
    path: PathBuf,
    _lock: File,
}

impl BuildDirectory {
    fn new() -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent = std::path::absolute(std::env::temp_dir())
            .map_err(|error| format!("resolve ship session directory: {error}"))?;
        // Hold the lock through linking and loading so cleanup cannot remove an active build.
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join("subscript-typegpu-session.lock"))
            .map_err(|error| format!("open ship session build lock: {error}"))?;
        lock.lock()
            .map_err(|error| format!("lock ship session build directory: {error}"))?;
        if let Ok(entries) = fs::read_dir(&parent) {
            for entry in entries.flatten() {
                if entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(BUILD_DIRECTORY_PREFIX)
                    && entry.file_type().is_ok_and(|kind| kind.is_dir())
                {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }
        loop {
            let path = parent.join(format!(
                "{BUILD_DIRECTORY_PREFIX}{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, _lock: lock }),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(format!("create {}: {error}", path.display())),
            }
        }
    }
}

impl Drop for BuildDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct Parameter {
    kind: &'static str,
    c_type: &'static str,
}

impl Parameter {
    fn from_type(ty: &Type) -> Result<Self, String> {
        // Any class is opaque and any string alias has an i32 wire value here.
        let (kind, c_type) = match ty {
            Type::Class(_) => ("opaque handle", "void *"),
            Type::I8 => ("i8", "int8_t"),
            Type::U8 => ("u8", "uint8_t"),
            Type::I16 => ("i16", "int16_t"),
            Type::U16 => ("u16", "uint16_t"),
            Type::I32 | Type::StringAlias(_) => ("i32", "int32_t"),
            Type::U32 => ("u32", "uint32_t"),
            Type::I64 => ("i64", "int64_t"),
            Type::U64 => ("u64", "uint64_t"),
            Type::F16 => ("f16", "uint16_t"),
            Type::F32 => ("f32", "float"),
            Type::F64 => ("f64", "double"),
            Type::Bool => ("boolean", "bool"),
            _ => {
                return Err(format!(
                    "internal lowering error: host entry has unsupported parameter type {ty:?}"
                ))
            }
        };
        Ok(Self { kind, c_type })
    }

    fn write_conversion(&self, source: &mut String, index: usize) {
        let c_type = self.c_type;
        match self.kind {
            "f32" | "f64" => {
                let bits_type = if self.kind == "f32" {
                    "uint32_t"
                } else {
                    "uint64_t"
                };
                let _ = writeln!(
                    source,
                    "    {bits_type} bits{index} = ({bits_type})args[{index}];"
                );
                let _ = writeln!(source, "    {c_type} a{index};");
                let _ = writeln!(
                    source,
                    "    memcpy(&a{index}, &bits{index}, sizeof(a{index}));"
                );
            }
            "opaque handle" => {
                let _ = writeln!(
                    source,
                    "    {c_type} a{index} = (void *)(uintptr_t)args[{index}];"
                );
            }
            _ => {
                let _ = writeln!(source, "    {c_type} a{index} = ({c_type})args[{index}];");
            }
        }
    }
}

fn argument_bits(arg: EntryArg) -> (&'static str, u64) {
    match arg {
        EntryArg::Handle(value) => ("opaque handle", value as usize as u64),
        EntryArg::I8(value) => ("i8", value as u64),
        EntryArg::U8(value) => ("u8", u64::from(value)),
        EntryArg::I16(value) => ("i16", value as u64),
        EntryArg::U16(value) => ("u16", u64::from(value)),
        EntryArg::I32(value) => ("i32", value as u64),
        EntryArg::U32(value) => ("u32", u64::from(value)),
        EntryArg::I64(value) => ("i64", value as u64),
        EntryArg::U64(value) => ("u64", value),
        EntryArg::F16(value) => ("f16", u64::from(value)),
        EntryArg::F32(value) => ("f32", u64::from(value.to_bits())),
        EntryArg::F64(value) => ("f64", value.to_bits()),
        EntryArg::Bool(value) => ("boolean", u64::from(value)),
        _ => ("unsupported argument kind", 0),
    }
}

struct ExportSignature {
    name: String,
    parameters: Vec<Parameter>,
}

impl ExportSignature {
    fn adapter_name(&self) -> String {
        format!("{SESSION_PREFIX}call_{}", self.name)
    }

    fn write_adapter(&self, source: &mut String) {
        let adapter = self.adapter_name();
        let _ = writeln!(source, "\nSUBSCRIPT_TYPEGPU_SESSION_EXPORT\nvoid {adapter}(subscript_rt_context *ctx, const uint64_t *args)\n{{");
        if self.parameters.is_empty() {
            source.push_str("    (void)args;\n");
        }
        for (index, parameter) in self.parameters.iter().enumerate() {
            parameter.write_conversion(source, index);
        }
        let _ = write!(source, "    subscript_export_{}(ctx", self.name);
        for index in 0..self.parameters.len() {
            let _ = write!(source, ", a{index}");
        }
        source.push_str(");\n}\n");
    }
}

fn emit_session(
    program: &Path,
    modules: &Path,
    directory: &Path,
) -> Result<Vec<ExportSignature>, String> {
    let files = prepare_program(program, modules, &[]).map_err(|error| error.to_string())?;
    let module = subscript_compiler::check_program(&files)
        .map_err(|diagnostics| ProgramLoadError::rejected(&files, diagnostics).to_string())?;
    let signatures = host_entries_in_source_order(&module)
        .into_iter()
        .map(|entry| {
            Ok(ExportSignature {
                name: entry.name.clone(),
                parameters: entry
                    .signature
                    .parameters
                    .iter()
                    .map(Parameter::from_type)
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    emit_c_files(&files, directory, "program", false).map_err(|error| error.to_string())?;
    let mut adapters = SESSION_ENTRY_C.to_owned();
    for signature in &signatures {
        signature.write_adapter(&mut adapters);
    }
    let path = directory.join("session.c");
    std::fs::write(&path, adapters)
        .map_err(|error| format!("write {}: {error}", path.display()))?;
    Ok(signatures)
}

fn compile_library(directory: &Path, library: &Path) -> Result<(), String> {
    let runtime = if std::env::var_os(RUNTIME_STATICLIB_ENV).is_some_and(|path| !path.is_empty()) {
        runtime_staticlib_path().map_err(|error| error.to_string())?
    } else {
        ensure_runtime_staticlib()?
    };
    let compiler = host_c_compiler().map_err(|error| {
        format!("{error}; install the host C toolchain or set $CC (compiler.md §11c)")
    })?;
    let style = compiler.style();
    let mut command = compiler.command();
    add_c11_optimized_flags(&mut command, style);
    if style.is_msvc() {
        command.arg("/LD");
    } else if cfg!(target_os = "macos") {
        command.args(["-dynamiclib", "-fvisibility=hidden"]);
    } else {
        command.args([
            "-shared",
            "-fPIC",
            "-fvisibility=hidden",
            "-Wl,--no-undefined",
        ]);
    }
    add_object_directory(&mut command, directory, style);
    command
        .arg(include_directory_arg(style, directory))
        .arg(include_directory_arg(style, &include_directory()))
        .arg(directory.join("program.c"))
        .arg(directory.join("session.c"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("c/subscript_typegpu_forward.c"))
        .arg(runtime)
        .args(runtime_system_libraries(style));
    add_executable_output(&mut command, library, style);
    command.args(unreferenced_code_removal_arguments(style));
    let output = command.output().map_err(|error| {
        format!(
            "the platform C compiler `{}` could not be run: {error}; \
             install the host C toolchain or set $CC (compiler.md §11c)",
            compiler.program().to_string_lossy()
        )
    })?;
    if !output.status.success() {
        return Err(format!(
            "compiling/linking the ship session failed:\n{}",
            tool_output_report(&output)
        ));
    }
    Ok(())
}

type Context = NonNull<c_void>;
type ContextCall = unsafe extern "C" fn(Context);
type ExportCall = unsafe extern "C" fn(Context, *const u64);
type AsyncCount = unsafe extern "C" fn(Context) -> u64;
type PrintObserver = unsafe extern "C" fn(*mut c_void, *const u8, u64);
type FacadeLookup = unsafe extern "C" fn(*const c_char) -> *const c_void;

struct SessionApi {
    context_new: unsafe extern "C" fn() -> *mut c_void,
    context_release: ContextCall,
    init: ContextCall,
    enter_script: ContextCall,
    exit_script: ContextCall,
    async_pending: AsyncCount,
    async_step: AsyncCount,
    trap_kind: unsafe extern "C" fn(Context) -> u32,
    trap_message: unsafe extern "C" fn(Context, *mut u64) -> *const u8,
    clear_trap: unsafe extern "C" fn(Context) -> i32,
    set_print_observer: unsafe extern "C" fn(Context, PrintObserver, *mut c_void),
}

impl SessionApi {
    fn load(library: &Library) -> Result<Self, String> {
        // SAFETY: these signatures match the entry points emitted in session.c.
        unsafe {
            Ok(Self {
                context_new: library_symbol(library, "subscript_typegpu_session_context_new")?,
                context_release: library_symbol(
                    library,
                    "subscript_typegpu_session_context_release",
                )?,
                init: library_symbol(library, "subscript_typegpu_session_init")?,
                enter_script: library_symbol(library, "subscript_typegpu_session_enter_script")?,
                exit_script: library_symbol(library, "subscript_typegpu_session_exit_script")?,
                async_pending: library_symbol(library, "subscript_typegpu_session_async_pending")?,
                async_step: library_symbol(library, "subscript_typegpu_session_async_step")?,
                trap_kind: library_symbol(library, "subscript_typegpu_session_trap_kind")?,
                trap_message: library_symbol(library, "subscript_typegpu_session_trap_message")?,
                clear_trap: library_symbol(library, "subscript_typegpu_session_clear_trap")?,
                set_print_observer: library_symbol(
                    library,
                    "subscript_typegpu_session_set_print_observer",
                )?,
            })
        }
    }
}

// The caller supplies the C signature for `name` and keeps the library loaded.
unsafe fn library_symbol<T: Copy>(library: &Library, name: &str) -> Result<T, String> {
    // SAFETY: the caller guarantees the symbol's type and lifetime.
    unsafe { library.get::<T>(name.as_bytes()) }
        .map(|symbol| *symbol)
        .map_err(|error| format!("load ship session symbol {name}: {error}"))
}

unsafe extern "C" fn lookup_facade_symbol(name: *const c_char) -> *const c_void {
    static SYMBOLS: OnceLock<BTreeMap<String, usize>> = OnceLock::new();
    let symbols = SYMBOLS.get_or_init(|| {
        native_symbols_generated::facade_symbols()
            .into_iter()
            .map(|(name, address)| (name, address as usize))
            .collect()
    });
    // SAFETY: the forwarder passes a NUL-terminated literal for each symbol name.
    let Ok(name) = (unsafe { CStr::from_ptr(name) }).to_str() else {
        return std::ptr::null();
    };
    symbols
        .get(name)
        .map_or(std::ptr::null(), |address| *address as *const c_void)
}

#[derive(Default)]
struct OutputCapture(Vec<u8>);

unsafe extern "C" fn capture_line(userdata: *mut c_void, line: *const u8, len: u64) {
    // SAFETY: the session holds this boxed capture until its context is released.
    let output = unsafe { &mut *userdata.cast::<OutputCapture>() };
    if len != 0 {
        // SAFETY: the runtime supplies a live slice of len bytes during the callback.
        output
            .0
            .extend_from_slice(unsafe { std::slice::from_raw_parts(line, len as usize) });
    }
    output.0.push(b'\n');
}

struct LoadedExport {
    parameters: Vec<Parameter>,
    call: ExportCall,
}

fn invalid_call(message: String) -> RunFailure {
    RunFailure::before_start(format!("internal lowering error: {message}"))
}

/// A checked AOT program with a context in the calling process.
pub struct ShipSession {
    context: Context,
    api: SessionApi,
    entries: BTreeMap<String, LoadedExport>,
    output: NonNull<OutputCapture>,
}

impl ShipSession {
    /// Calls the named export with arguments matching its checked signature.
    ///
    /// Returns a failure for an unknown export, an invalid argument list, or a trap.
    pub fn call_export_with(&mut self, name: &str, args: &[EntryArg]) -> Result<(), RunFailure> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| invalid_call(format!("`{name}` is not a host-callable export")))?;
        if entry.parameters.len() != args.len() {
            return Err(invalid_call(format!(
                "`{name}` expects {} argument(s), got {}",
                entry.parameters.len(),
                args.len(),
            )));
        }
        let mut values = Vec::with_capacity(args.len());
        for (index, (expected, arg)) in entry.parameters.iter().zip(args).enumerate() {
            let (kind, value) = argument_bits(*arg);
            if expected.kind != kind {
                return Err(invalid_call(format!(
                    "`{name}` argument {index} expects {}, got {kind}",
                    expected.kind,
                )));
            }
            values.push(value);
        }
        let call = entry.call;
        self.run_script(|context| {
            // SAFETY: the live Context and the argument words match the adapter's signature.
            unsafe { call(context, values.as_ptr()) }
        })
    }

    /// Returns the number of async jobs that a checkpoint can advance.
    pub fn async_pending(&self) -> usize {
        // SAFETY: the context is live and the query only reads it.
        unsafe { (self.api.async_pending)(self.context) as usize }
    }

    /// Runs one async checkpoint and returns the remaining pending work or a trap.
    pub fn async_step(&mut self) -> Result<usize, RunFailure> {
        let step = self.api.async_step;
        self.run_script(|context| {
            // SAFETY: the context is exclusive and all queued code remains loaded.
            unsafe { step(context) as usize }
        })
    }

    /// Takes buffered stdout. Returning a trap failure drains the buffer.
    pub fn take_output(&mut self) -> Vec<u8> {
        // SAFETY: the session owns this capture and script execution has returned.
        std::mem::take(&mut unsafe { self.output.as_mut() }.0)
    }

    fn run_script<T>(&mut self, call: impl FnOnce(Context) -> T) -> Result<T, RunFailure> {
        let context = self.context;
        // SAFETY: the context is live and exclusively owned. `call` invokes code from its library.
        unsafe { (self.api.enter_script)(context) };
        let result = call(context);
        // SAFETY: pairs with the preceding enter, including after a script trap.
        unsafe { (self.api.exit_script)(context) };
        // SAFETY: the context is live and execution has returned to the host.
        if unsafe { (self.api.trap_kind)(context) } == 0 {
            return Ok(result);
        }
        let mut len = 0;
        // SAFETY: the pending trap's message is readable until the trap is cleared.
        let bytes = unsafe { (self.api.trap_message)(context, &mut len) };
        let mut message = if len == 0 {
            String::new()
        } else {
            // SAFETY: the runtime returned len live bytes for the pending trap.
            String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(bytes, len as usize) })
                .into_owned()
        };
        // SAFETY: clearance runs at script depth zero, after copying the message.
        if unsafe { (self.api.clear_trap)(context) } == 0 {
            message = format!("could not clear the trap: {message}");
        }
        Err(RunFailure {
            message,
            stdout: self.take_output(),
        })
    }
}

impl ExportSession for ShipSession {
    fn call_export_with(&mut self, name: &str, args: &[EntryArg]) -> Result<(), RunFailure> {
        self.call_export_with(name, args)
    }

    fn async_pending(&self) -> usize {
        self.async_pending()
    }

    fn async_step(&mut self) -> Result<usize, RunFailure> {
        self.async_step()
    }

    fn take_output(&mut self) -> Vec<u8> {
        self.take_output()
    }
}

impl std::fmt::Debug for ShipSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShipSession")
            .field("exports", &self.entries.keys())
            .finish_non_exhaustive()
    }
}

impl Drop for ShipSession {
    fn drop(&mut self) {
        // SAFETY: this is the sole owner of the context, and the code and observer are still live.
        unsafe {
            (self.api.context_release)(self.context);
            drop(Box::from_raw(self.output.as_ptr()));
        }
    }
}

/// Builds and loads a ship session for `program` with registered modules at `modules`.
///
/// Returns the host-callable export names in source order. Each call builds a separate
/// library and binds it to the facade of the host process. The library stays loaded
/// for the process lifetime, including after the session is dropped.
///
/// # Errors
///
/// Reports source-loading, checking, C compilation, linking, loading, or initialization failures.
pub fn load_ship_program_with_exports_in(
    program: &Path,
    modules: &Path,
) -> Result<(ShipSession, Vec<String>), String> {
    let directory = BuildDirectory::new()?;
    let program = program.to_path_buf();
    let modules = modules.to_path_buf();
    let output_directory = directory.path.clone();
    let signatures =
        run_on_compiler_stack(move || emit_session(&program, &modules, &output_directory))??;
    let library_path = directory
        .path
        .join(format!("session{}", std::env::consts::DLL_SUFFIX));
    compile_library(&directory.path, &library_path)?;
    // SAFETY: this is the linked session library. The loader calls the generated script
    // initializer after it binds the facade.
    let library = unsafe { Library::new(&library_path) }
        .map_err(|error| format!("load {}: {error}", library_path.display()))?;
    drop(directory);
    let library = Box::leak(Box::new(library));
    // SAFETY: the committed forwarder defines this binding entry point with this ABI.
    let bind: unsafe extern "C" fn(FacadeLookup) -> c_int =
        unsafe { library_symbol(library, "subscript_typegpu_forward_bind") }?;
    // SAFETY: lookup returns live addresses with the ABI declared in the forwarder's header.
    let missing = unsafe { bind(lookup_facade_symbol) };
    if missing != 0 {
        return Err(format!(
            "ship session facade is missing {missing} symbol(s)"
        ));
    }

    let mut entries = BTreeMap::new();
    let mut names = Vec::with_capacity(signatures.len());
    for signature in signatures {
        // SAFETY: each generated adapter has the uniform ExportCall signature.
        let call = unsafe { library_symbol(library, &signature.adapter_name()) }?;
        names.push(signature.name.clone());
        entries.insert(
            signature.name,
            LoadedExport {
                parameters: signature.parameters,
                call,
            },
        );
    }
    let api = SessionApi::load(library)?;
    // SAFETY: the runtime creates an exclusive context owned by this session.
    let context = NonNull::new(unsafe { (api.context_new)() })
        .ok_or_else(|| "create ship session context".to_owned())?;
    let output = NonNull::from(Box::leak(Box::<OutputCapture>::default()));
    let mut session = ShipSession {
        context,
        api,
        entries,
        output,
    };
    // SAFETY: the observer and its boxed output live through the context's release.
    unsafe { (session.api.set_print_observer)(context, capture_line, output.as_ptr().cast()) };
    let init = session.api.init;
    session
        .run_script(|context| {
            // SAFETY: this is the first call into the session's live context and the facade is bound.
            unsafe { init(context) }
        })
        .map_err(|failure| format!("initializer trap: {failure}"))?;
    Ok((session, names))
}
