//! Typed schema layout and WGSL support generation.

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

mod emit;
mod kernel;
pub mod layout;
mod library;
mod mapping;
mod pipeline;
mod render;
mod schema;
mod shell;

/// `load_program_files` and its library loader `read_libraries` report failures through `LibraryLoadError`.
pub use library::{
    entry_directory, load_program_files, load_program_files_in, registered_library,
    support_module_key, LibraryLoadError,
};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use subscript_compiler::hir::{Callee, ClassDef, Expr, ExprKind, Module, Symbol};
use subscript_compiler::{module_key, CheckOptions, Diagnostic, Pos, RuleCode, SourceFile};

use crate::layout::{Layout, TypeTree};

/// Formats a value as a WGSL `u32` literal with the `u` suffix that K14 requires.
pub(crate) fn wgsl_u32_literal(value: impl std::fmt::Display) -> String {
    format!("{value}u")
}

/// Formats a value as a WGSL `i32` literal with the `i` suffix that K14 requires.
///
/// The `i32` minimum becomes `(-2147483647i - 1i)`. WGSL reads `-2147483648i` as the negation of
/// a literal above the maximum, and Tint refuses that form.
pub(crate) fn wgsl_i32_literal(value: i64) -> String {
    if value == i64::from(i32::MIN) {
        "(-2147483647i - 1i)".to_owned()
    } else {
        format!("{value}i")
    }
}

/// Returns the source spelling of a declaration symbol without its generic arguments.
///
/// A generic instance symbol spells `name<args>`. The result is `name`.
pub(crate) fn base_name(symbol: &Symbol) -> String {
    let mut source = symbol.source_name();
    if let Some(start) = source.find('<') {
        source.truncate(start);
    }
    source
}

/// Reads one field of a descriptor literal by name.
///
/// The outer `None` reports that the expression is not a descriptor literal. The inner `None`
/// reports that the literal leaves the field unset.
pub(crate) fn descriptor_field<'a>(
    module: &Module,
    expr: &'a Expr,
    field_name: &str,
) -> Result<Option<Option<&'a Expr>>, Diagnostic> {
    let ExprKind::DescriptorLit { class, fields } = &expr.kind else {
        return Ok(None);
    };
    Ok(
        crate::class(module, class.0, "descriptor_field", &expr.pos)?
            .fields
            .iter()
            .position(|field| field.name == field_name)
            .map(|index| fields.get(index).and_then(Option::as_ref)),
    )
}

/// The generated layouts for one schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedLayout {
    /// The schema name, qualified for classes that share their source name.
    pub name: String,
    /// The normalized module key of the schema's class declaration.
    pub module: String,
    /// The source name of the schema's class declaration.
    pub source_name: String,
    /// The schema type tree.
    pub tree: TypeTree,
    /// The C layout.
    pub c: Layout,
    /// The WGSL layout.
    pub wgsl: Layout,
}

/// The source module and local name of a pipeline declaration (LB6).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PipelineId {
    /// The normalized key of the declaring module.
    pub module: String,
    /// The name of the module-level declaration.
    pub name: String,
}

impl PipelineId {
    fn new(pos: &Pos, name: &str) -> Self {
        Self {
            module: module_key(&pos.file),
            name: name.to_owned(),
        }
    }

    /// The path of the WGSL golden relative to the module root.
    pub fn wgsl_path(&self) -> String {
        format!("{}.{}.wgsl", self.module, self.name)
    }
}

/// One generated compute pipeline and its host-simulation facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedComputePipeline {
    /// The module-level pipeline declaration.
    pub declaration: PipelineId,
    /// The declaration symbol of the kernel function, as a function reference carries it.
    pub kernel: Symbol,
    /// Whether sequential host simulation preserves the kernel's behavior.
    pub host_runnable: bool,
}

/// A named author-WGSL line range in one generated module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedWgslSpan {
    /// The pipeline declaration that owns the module.
    pub pipeline: PipelineId,
    /// `shell <name>` or `declarations`.
    pub label: String,
    /// First one-based line in the range.
    pub start_line: u32,
    /// Last one-based line in the range.
    pub end_line: u32,
}

/// Generated TypeGPU support for one checked program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// The in-memory subscript support module.
    pub support_module: String,
    /// Application support text by declaring module key.
    pub application_support: BTreeMap<String, String>,
    /// Schema names and their WGSL struct text.
    pub wgsl_structs: Vec<(String, String)>,
    /// The complete WGSL module.
    pub wgsl_module: String,
    /// Schema trees and their C and WGSL layouts.
    pub layouts: Vec<GeneratedLayout>,
    /// Pipeline declaration names and their complete WGSL modules.
    pub pipelines: Vec<(PipelineId, String)>,
    /// Compute pipeline declarations and their host-simulation facts.
    pub compute_pipelines: Vec<GeneratedComputePipeline>,
    /// Recorded author-WGSL ranges for K31 attribution.
    pub wgsl_spans: Vec<GeneratedWgslSpan>,
}

impl Generated {
    /// Returns all generated sources for the complete compiler check.
    pub fn support_files(&self, entry_key: &str) -> impl Iterator<Item = SourceFile> + '_ {
        let entry = SourceFile::new(
            format!("{entry_key}.typegpu.ts"),
            self.support_module.clone(),
        );
        self.application_support
            .iter()
            .map(|(owner, text)| SourceFile::new(format!("{owner}.typegpu.ts"), text.clone()))
            .chain(std::iter::once(entry))
    }
}

/// The files that the generator produces for one program.
///
/// Paths are relative to the module root shared by the entry, the registered modules, and
/// the reachable application sources (LB5).
#[derive(Debug)]
pub struct GeneratedFiles {
    /// The support modules in the order of [`Generated::support_files`]: the application support
    /// modules sorted by module key, then the entry support module.
    pub support: Vec<(PathBuf, String)>,
    /// One WGSL file per pipeline declaration, in the order of [`Generated::pipelines`].
    pub wgsl: Vec<(PathBuf, String)>,
}

/// Generates the files for one program and checks them.
///
/// The function loads `program` against the `library` directory and generates its support
/// modules and WGSL. Then it runs the complete compiler check over the program and the support modules.
/// It returns the files that `subscript-typegpu-gen gen` writes below `-o`, with the same paths
/// and bytes. It writes no file.
///
/// # Errors
///
/// If the load fails, returns the load error text. If generation or the check fails, returns
/// the rendered diagnostics.
pub fn generate_files(library: &Path, program: &Path) -> Result<GeneratedFiles, String> {
    generate_files_in(library, program, entry_directory(program))
}

/// Returns the checked support and WGSL files for `program`. The sources in `library`
/// supply the registered modules at `modules`. Output paths are relative to the module root.
///
/// # Errors
///
/// Returns a load error or rendered diagnostics if loading, generation, or checking fails.
pub fn generate_files_in(
    library: &Path,
    program: &Path,
    modules: &Path,
) -> Result<GeneratedFiles, String> {
    generate_files_with_modules_in(library, program, modules, &[])
}

/// Returns the checked support and WGSL files with the named standard modules enabled.
///
/// # Errors
///
/// Returns a load error or rendered diagnostics if loading, generation, or checking fails.
pub fn generate_files_with_modules_in(
    library: &Path,
    program: &Path,
    modules: &Path,
    enabled: &[&str],
) -> Result<GeneratedFiles, String> {
    let mut files =
        load_program_files_in(library, program, modules).map_err(|error| error.to_string())?;
    let entry = files.last().ok_or("missing program entry")?;
    let stem = module_key(&entry.name);
    let generated = generate_with_modules(&files, enabled)
        .map_err(|diagnostics| subscript_compiler::render_diagnostics(&files, &diagnostics))?;
    let support_start = files.len();
    files.extend(generated.support_files(&stem));
    // Discovery permits absent support facts. Check the complete source set before this function returns the files.
    subscript_compiler::check_program_with(&files, &check_options(enabled))
        .map_err(|diagnostics| subscript_compiler::render_diagnostics(&files, &diagnostics))?;
    Ok(GeneratedFiles {
        support: files
            .into_iter()
            .skip(support_start)
            .map(|file| (PathBuf::from(file.name), file.source))
            .collect(),
        wgsl: generated
            .pipelines
            .into_iter()
            .map(|(id, text)| (PathBuf::from(id.wgsl_path()), text))
            .collect(),
    })
}

/// Builds the diagnostic for a broken generator invariant.
///
/// `site` names the function that found the break. The `internal:` prefix marks the generator as
/// the source, never the author. A reader who sees one has found a generator defect.
pub(crate) fn internal(site: &str, what: impl std::fmt::Display, pos: &Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("internal: {site}: {what}"),
        pos.clone(),
    )
}

/// Resolves one class id against the checked module.
///
/// # Errors
///
/// If the module holds no class at `index`, returns an internal diagnostic that names `site`. The
/// checker assigns every class id, so an absent entry is a generator defect.
pub(crate) fn class<'a>(
    module: &'a Module,
    index: usize,
    site: &str,
    pos: &Pos,
) -> Result<&'a subscript_compiler::hir::ClassDef, Diagnostic> {
    // The checker assigns each class id to an entry in this module.
    module
        .classes
        .get(index)
        .ok_or_else(|| internal(site, format!("missing class {index}"), pos))
}

/// Builds one author-facing diagnostic.
///
/// `rule` is the single rule id the diagnostic enforces, and the message names the author as the
/// source (SC14, PI13, K17).
fn diagnostic(rule: &str, message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("{rule}: {} (author)", message.into()),
        pos,
    )
}

/// Attaches the importing site's location and resolved support key to an author diagnostic.
fn with_import_note(mut error: Diagnostic, owner: &str, pos: &Pos) -> Diagnostic {
    // The compiler's structured note holds static text. The key and position belong to this program.
    let reason = error.message.trim_end_matches(" (author)");
    error.message = format!("{reason} (note: import of `{owner}.typegpu` at {pos}) (author)");
    error
}

/// Layout classes are the leading callback parameters of compute and render declarations.
fn layout_symbols(module: &Module) -> impl Iterator<Item = &Symbol> {
    module
        .globals
        .iter()
        .filter_map(|global| {
            let ExprKind::Call {
                callee: Callee::Func(callee),
                box_fill: _,
                ..
            } = &global.init.kind
            else {
                return None;
            };
            let count = pipeline::compute_arity(module, callee)
                .or_else(|| render::render_shape(module, callee).map(|shape| shape.layout_count))?;
            let callback = pipeline::callback_type(module, callee, 0, &global.init.pos).ok()?;
            Some(callback.params.iter().take(count))
        })
        .flatten()
        .filter_map(|ty| pipeline::class_symbol(module, ty))
}

/// The struct spelling before WGSL identifier mapping (LB5 rule 7a).
fn struct_name(module: &Module, class: &ClassDef) -> String {
    if module
        .classes
        .iter()
        .filter(|other| other.name == class.name && other.pos != class.pos)
        .any(|other| {
            (other.is_value && !other.is_boundary)
                || layout_symbols(module).any(|symbol| *symbol == other.symbol)
        })
    {
        format!("{}_{}", class.name, module_key(&class.pos.file))
    } else {
        class.name.clone()
    }
}

fn class_collision(name: &str, first: &Pos, second: &Pos, reason: &str) -> Diagnostic {
    diagnostic(
        "K14",
        format!(
            "class `{name}` in modules `{}` and `{}`: {reason}",
            module_key(&first.file),
            module_key(&second.file)
        ),
        second.clone(),
    )
}

/// Rejects a shared GPU class name when either declaration belongs to a registered module.
/// Generic instantiations at one declaration site represent one source declaration.
///
/// # Errors
///
/// Returns K14 with the source class name and the keys of the two declaring modules.
fn validate_class_modules(module: &Module) -> Result<(), Diagnostic> {
    let mut first = BTreeMap::<&str, &ClassDef>::new();
    let layouts: BTreeSet<_> = layout_symbols(module).collect();
    for class in module
        .classes
        .iter()
        .filter(|class| (class.is_value && !class.is_boundary) || layouts.contains(&class.symbol))
    {
        let owner = first.entry(&class.name).or_insert(class);
        if owner.pos != class.pos
            && (registered_library(module, &owner.pos.file).is_some()
                || registered_library(module, &class.pos.file).is_some())
        {
            return Err(class_collision(
                &class.name,
                &owner.pos,
                &class.pos,
                "a registered module declares the shared name",
            ));
        }
    }
    Ok(())
}

/// SC11 constants and layout resources use the source class name within each support module.
fn register_support_class<'a>(
    classes: &mut BTreeMap<(String, &'a str), &'a Pos>,
    owner: &str,
    name: &'a str,
    pos: &'a Pos,
) -> Result<(), Diagnostic> {
    if let Some(previous) = classes.insert((owner.to_owned(), name), pos) {
        if previous != pos {
            return Err(class_collision(
                name,
                previous,
                pos,
                &format!("both require exports in `{owner}.typegpu`"),
            ));
        }
    }
    Ok(())
}

fn check_options(enabled: &[&str]) -> CheckOptions {
    let mut options = CheckOptions::default();
    options.enabled_modules = enabled.iter().map(|name| (*name).to_owned()).collect();
    options
}

/// Selects the entry and reserves every application support key before discovery.
fn discovery_options(
    files: &[SourceFile],
    enabled: &[&str],
) -> Result<(String, CheckOptions), Vec<Diagnostic>> {
    let ordinary = files
        .iter()
        .filter(|file| !file.dts && file.name.ends_with(".ts"))
        .map(|file| (file, module_key(&file.name)))
        .collect::<Vec<_>>();
    let mirror_prefix = files
        .iter()
        .filter(|file| file.dts)
        .find_map(|file| library::mirror_prefix(&file.name));
    let explicit = ordinary.iter().find(|(file, _)| file.entry);
    let entry = explicit.or_else(|| {
        ordinary.iter().find(|(_, key)| {
            library::registered(
                mirror_prefix.unwrap_or_else(|| library::directory_prefix(key)),
                key,
            )
            .is_none()
        })
    });
    let mut options = check_options(enabled);
    let Some((_, entry)) = entry else {
        return Ok((String::new(), options));
    };
    let prefix = mirror_prefix.unwrap_or_else(|| library::directory_prefix(entry));
    for (file, key) in &ordinary {
        if library::registered(prefix, key).is_some() {
            continue;
        }
        if explicit.is_none() && key != entry {
            return Err(vec![diagnostic(
                "SC1",
                "one generator run received more than one program file",
                Pos::new(&file.name, 1, 1),
            )]);
        }
        options
            .poison_missing_modules
            .push(format!("{key}.typegpu"));
    }
    Ok((entry.clone(), options))
}

/// Groups poisoned names by the module that owns the requested support.
fn support_imports(module: &Module) -> BTreeMap<String, Vec<(&str, &Pos)>> {
    let mut imports = BTreeMap::<_, Vec<_>>::new();
    for import in &module.poisoned_imports {
        let Some(key) =
            subscript_compiler::resolve_module_specifier(&import.pos.file, &import.module)
        else {
            continue;
        };
        if let Some(owner) = key.strip_suffix(".typegpu") {
            imports.entry(owner.to_owned()).or_default().extend(
                import
                    .names
                    .iter()
                    .map(|(name, _)| (name.as_str(), &import.pos)),
            );
        }
    }
    imports
}

/// Recovers the schema name from one imported constant name (SC11).
///
/// `X_SIZE` and `X_OFFSET_field` both name `X`. A field name never carries an underscore, so the
/// split is unambiguous. The result is `None` when the name is not a schema constant.
fn schema_name(export: &str) -> Option<&str> {
    // A resources class belongs to a layout class, not to a schema (PI8).
    if export.ends_with("Resources") {
        return None;
    }
    for suffix in ["_SIZE", "_ALIGN", "_STRIDE", "_WGSL"] {
        if let Some(name) = export.strip_suffix(suffix) {
            return Some(name);
        }
    }
    export
        .split_once("_OFFSET_")
        .or_else(|| export.split_once("_STRIDE_"))
        .map(|(name, _)| name)
}

/// Returns the names the generated support module exports.
///
/// The generator writes one export per line, so a line scan is exact. The caller compares the set
/// with the program's imported names and reports each name that no schema or pipeline produces.
fn support_export_names(source: &str) -> BTreeSet<&str> {
    source
        .lines()
        .filter_map(|line| {
            ["export const ", "export function ", "export class "]
                .into_iter()
                .find_map(|prefix| line.strip_prefix(prefix))
        })
        .map(|tail| {
            tail.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .next()
                .unwrap_or("")
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Selects each struct once. Direct struct members follow their parent in compute modules.
/// Render modules declare their directly referenced schemas first.
fn struct_closure<'a>(
    references: &[Symbol],
    schemas: &'a [schema::Schema],
    render: Option<&render::RenderPipeline>,
) -> Vec<&'a schema::Schema> {
    let mut pending: std::collections::VecDeque<_> = references
        .iter()
        .filter_map(|symbol| {
            schemas
                .iter()
                .find(|schema| schema.symbol == *symbol)
                .map(|schema| &schema.tree)
        })
        .collect();
    let mut seen = BTreeSet::new();
    if let Some(pipeline) = render {
        for (_, symbol) in pipeline.interface_classes() {
            if let Some(schema) = schemas.iter().find(|schema| &schema.symbol == symbol) {
                seen.insert(schema.struct_name.as_str());
            }
        }
    }
    let mut selected = Vec::new();
    while let Some(tree) = pending.pop_front() {
        match tree {
            TypeTree::Array(element, _) if render.is_none() => pending.push_front(element),
            TypeTree::Array(element, _) => pending.push_back(element),
            TypeTree::Struct(structure) if seen.insert(&structure.name) => {
                if let Some(schema) = schemas
                    .iter()
                    .find(|schema| schema.struct_name == structure.name)
                {
                    selected.push(schema);
                }
                if render.is_some() {
                    pending.extend(structure.members.iter().map(|member| &member.ty));
                } else {
                    for member in structure.members.iter().rev() {
                        pending.push_front(&member.ty);
                    }
                }
            }
            _ => {}
        }
    }
    selected
}

/// Discovers imports and builds in-memory support for the program loader.
///
/// # Errors
///
/// Returns the compiler or generator diagnostics for a rejected program.
pub fn program_support(files: &[SourceFile]) -> Result<Vec<SourceFile>, Vec<Diagnostic>> {
    program_support_with_modules(files, &[])
}

/// Builds in-memory support with the named standard modules enabled.
///
/// # Errors
///
/// Returns the compiler or generator diagnostics for a rejected program.
pub fn program_support_with_modules(
    files: &[SourceFile],
    enabled: &[&str],
) -> Result<Vec<SourceFile>, Vec<Diagnostic>> {
    let (entry, options) = discovery_options(files, enabled)?;
    let module = subscript_compiler::check_program_with(files, &options)?;
    if !module.poisoned_imports.iter().any(|import| {
        subscript_compiler::resolve_module_specifier(&import.pos.file, &import.module)
            .is_some_and(|key| options.poison_missing_modules.contains(&key))
    }) {
        return Ok(Vec::new());
    }
    Ok(generate_checked(&entry, module)?
        .support_files(&entry)
        .collect())
}

/// Checks source files and generates schema support.
///
/// # Errors
///
/// Returns compiler or schema diagnostics with source positions.
pub fn generate(files: &[SourceFile]) -> Result<Generated, Vec<Diagnostic>> {
    generate_with_modules(files, &[])
}

/// Checks source files and generates schema support with the named standard modules enabled.
///
/// # Errors
///
/// Returns compiler or schema diagnostics with source positions.
pub fn generate_with_modules(
    files: &[SourceFile],
    enabled: &[&str],
) -> Result<Generated, Vec<Diagnostic>> {
    // One check runs, over a program that imports a module the generator has yet to write. The
    // poisoned import carries the imported names, and nothing here lowers this HIR (SC1a).
    let sources;
    let files = if files.iter().any(|file| file.name.ends_with(".typegpu.ts")) {
        sources = files
            .iter()
            .filter(|file| !file.name.ends_with(".typegpu.ts"))
            .cloned()
            .collect::<Vec<_>>();
        &sources
    } else {
        files
    };
    let (entry, options) = discovery_options(files, enabled)?;
    let module = subscript_compiler::check_program_with(files, &options)?;
    generate_checked(&entry, module)
}

fn generate_checked(entry: &str, module: Module) -> Result<Generated, Vec<Diagnostic>> {
    validate_class_modules(&module).map_err(|item| vec![item])?;
    let imports = support_imports(&module);
    let shell_program = shell::discover(&module)?;
    let pipeline_definitions = pipeline::discover(&module, &shell_program)?;
    let render_definitions = render::discover(&module)?;
    let kernel_names = pipeline_definitions
        .iter()
        .map(|pipeline| &pipeline.entry)
        .chain(
            render_definitions
                .iter()
                .flat_map(|pipeline| pipeline.entries()),
        )
        .collect::<BTreeSet<_>>();
    // A shell keeps its subscript body for the host lane and never reaches the walker. A kernel is
    // the opposite, so one function cannot be both (K29).
    if let Some(shell) = shell_program
        .shells
        .iter()
        .find(|shell| kernel_names.contains(&shell.function))
    {
        return Err(vec![diagnostic(
            "K29",
            format!("WGSL shell `{}` is also a pipeline kernel", shell.name),
            shell.pos.clone(),
        )]);
    }
    let all_layouts = pipeline_definitions
        .iter()
        .flat_map(|pipeline| &pipeline.layouts)
        .chain(
            render_definitions
                .iter()
                .flat_map(|pipeline| &pipeline.layouts),
        )
        .cloned()
        .collect::<Vec<_>>();
    for shell in &shell_program.shells {
        shell::validate_signature(&module, shell, &all_layouts).map_err(|item| vec![item])?;
    }
    let mut declarations = BTreeMap::<String, BTreeSet<String>>::new();
    let mut support_classes = BTreeMap::new();
    let mut layout_owners = BTreeMap::new();
    for (pos, name, layouts) in pipeline_definitions
        .iter()
        .map(|p| (&p.pos, &p.declaration, &p.layouts))
        .chain(
            render_definitions
                .iter()
                .map(|p| (&p.pos, &p.declaration, &p.layouts)),
        )
    {
        let owner = module_key(&pos.file);
        declarations
            .entry(owner.clone())
            .or_default()
            .insert(name.clone());
        for layout in layouts {
            if let Some(class) = module.classes.iter().find(|c| c.symbol == layout.symbol) {
                register_support_class(&mut support_classes, &owner, &class.name, &class.pos)
                    .map_err(|error| vec![error])?;
            }
            if let Some(previous) = layout_owners.insert(&layout.symbol, owner.clone()) {
                if previous != owner {
                    return Err(vec![diagnostic(
                        "PI8",
                        format!(
                            "layout `{}` is used by {previous}.typegpu and {owner}.typegpu",
                            layout.name
                        ),
                        pos.clone(),
                    )]);
                }
            }
        }
    }
    let mut imported = BTreeMap::<String, Vec<schema::SchemaImport>>::new();
    for (owner, names) in &imports {
        let local_pipelines = declarations.entry(owner.clone()).or_default();
        for &(fact, pos) in names {
            if let Some(name) = schema_name(fact).filter(|name| !local_pipelines.contains(*name)) {
                let sites = imported.entry(name.to_owned()).or_default();
                let site = schema::SchemaImport {
                    owner: owner.clone(),
                    pos: pos.clone(),
                };
                if !sites.contains(&site) {
                    sites.push(site);
                }
            }
        }
    }
    let mut intended = pipeline::schema_classes(&module, &pipeline_definitions);
    intended.extend(render::schema_classes(&render_definitions));
    for pipeline in &pipeline_definitions {
        intended.extend(
            kernel::referenced_schema_classes(&module, pipeline, &shell_program)
                .map_err(|item| vec![item])?,
        );
    }
    for pipeline in &render_definitions {
        intended.extend(
            kernel::referenced_render_schema_classes(&module, pipeline, &shell_program)
                .map_err(|item| vec![item])?,
        );
    }
    let schemas = schema::discover(&module, &intended, &imported)?;
    // Every name the emitter writes at module scope. A shell or a raw declaration that repeats one
    // of them is a diagnostic, so the set must be complete before the collision check (K30).
    let mut generated_names = schemas
        .iter()
        .filter(|schema| schema.name == schema.struct_name)
        .map(|schema| schema.name.clone())
        .collect::<BTreeSet<_>>();
    generated_names.extend(
        pipeline_definitions
            .iter()
            .map(|pipeline| base_name(&pipeline.entry)),
    );
    generated_names.extend(
        render_definitions
            .iter()
            .flat_map(|pipeline| pipeline.entries())
            .map(base_name),
    );
    for layouts in pipeline_definitions
        .iter()
        .map(|pipeline| &pipeline.layouts)
        .chain(render_definitions.iter().map(|pipeline| &pipeline.layouts))
    {
        let shared = pipeline::shared_binding_fields(layouts);
        generated_names.extend(
            layouts
                .iter()
                .flat_map(|layout| &layout.bindings)
                .filter(|binding| !shared.contains(binding.name.as_str()))
                .map(|binding| binding.name.clone()),
        );
    }
    for pipeline in &pipeline_definitions {
        generated_names.extend(
            kernel::reached_global_names(&module, pipeline, &shell_program)
                .map_err(|item| vec![item])?,
        );
    }
    for pipeline in &render_definitions {
        generated_names.extend(
            kernel::reached_render_global_names(&module, pipeline, &shell_program)
                .map_err(|item| vec![item])?,
        );
    }
    generated_names.extend(render_definitions.iter().filter_map(|pipeline| {
        pipeline
            .fragment_output
            .as_ref()
            .filter(|output| output.name == output.symbol.source_name())
            .map(|output| output.name.clone())
    }));
    shell::validate_collisions(&shell_program, &generated_names)?;
    // A varyings class carries `@builtin` and `@location` attributes and never gets a layout, so
    // one class cannot serve as both a varyings class and a schema (RN7).
    if let Some(pipeline) = render_definitions.iter().find(|pipeline| {
        schemas
            .iter()
            .any(|schema| schema.symbol == pipeline.varyings_symbol)
    }) {
        return Err(vec![diagnostic(
            "RN7",
            format!(
                "varyings `{}` is also a schema or binding item",
                pipeline.varyings_symbol
            ),
            pipeline.pos.clone(),
        )]);
    }
    // The standalone schema WGSL module includes every discovered schema.
    let mut struct_owners = BTreeMap::new();
    for schema in &schemas {
        if let Some(previous) = struct_owners.insert(mapping::ident(&schema.struct_name), schema) {
            let (alias, other) = if schema.struct_name != schema.name {
                (schema, previous)
            } else {
                (previous, schema)
            };
            return Err(vec![class_collision(
                &alias.name,
                &alias.pos,
                &other.pos,
                "the struct alias collides in WGSL",
            )]);
        }
    }
    let wgsl_structs = schemas
        .iter()
        .map(|schema| (schema.generated_name(), emit::wgsl_struct(schema)))
        .collect::<Vec<_>>();
    let wgsl_module = emit::wgsl_module(&schemas, &wgsl_structs);
    let emitted_compute = pipeline_definitions
        .iter()
        .map(|pipeline| {
            let references = kernel::referenced_schema_classes(&module, pipeline, &shell_program)?;
            let selected_structs = struct_closure(&references, &schemas, None);
            let uses_f16 = references.iter().any(|symbol| {
                schemas
                    .iter()
                    .any(|schema| schema.symbol == *symbol && emit::uses_f16(&schema.tree))
            });
            let emitted = kernel::emit(
                &module,
                pipeline,
                &selected_structs,
                uses_f16,
                &shell_program,
                &kernel_names,
            )?;
            Ok((
                PipelineId::new(&pipeline.pos, &pipeline.declaration),
                emitted,
            ))
        })
        .collect::<Result<Vec<_>, Diagnostic>>()
        .map_err(|diagnostic| vec![diagnostic])?;
    let emitted_render = render_definitions
        .iter()
        .map(|pipeline| {
            let references =
                kernel::referenced_render_schema_classes(&module, pipeline, &shell_program)?;
            let selected_structs = struct_closure(&references, &schemas, Some(pipeline));
            let emitted = kernel::emit_render(
                &module,
                pipeline,
                &selected_structs,
                &shell_program,
                &kernel_names,
            )?;
            Ok((
                PipelineId::new(&pipeline.pos, &pipeline.declaration),
                emitted,
            ))
        })
        .collect::<Result<Vec<_>, Diagnostic>>()
        .map_err(|diagnostic| vec![diagnostic])?;
    let pipelines = emitted_compute
        .iter()
        .chain(&emitted_render)
        .map(|(id, emitted)| (id.clone(), emitted.text.clone()))
        .collect();
    let wgsl_spans = emitted_compute
        .iter()
        .chain(&emitted_render)
        .flat_map(|(pipeline, emitted)| {
            emitted.spans.iter().map(|span| GeneratedWgslSpan {
                pipeline: pipeline.clone(),
                label: span.label.clone(),
                start_line: span.start_line,
                end_line: span.end_line,
            })
        })
        .collect();
    declarations.entry(entry.to_owned()).or_default();
    let mut application_support = BTreeMap::new();
    let mut support_module = String::new();
    let mut missing = Vec::new();
    let module_prefix =
        library::checked_mirror_prefix(&module).unwrap_or_else(|| library::directory_prefix(entry));
    for owner in declarations.into_keys() {
        let compute = pipeline_definitions
            .iter()
            .zip(&emitted_compute)
            .filter(|(_, (id, _))| id.module == owner)
            .map(|(p, (_, wgsl))| (p, wgsl.text.as_str()))
            .collect::<Vec<_>>();
        let render = render_definitions
            .iter()
            .zip(&emitted_render)
            .filter(|(_, (id, _))| id.module == owner)
            .map(|(p, (_, wgsl))| (p, wgsl.text.as_str()))
            .collect::<Vec<_>>();
        let names = imports.get(&owner);
        let mut exported_schemas = BTreeSet::new();
        for schema in &schemas {
            let entry_default = owner == entry
                && (schema.name == schema.struct_name || module_key(&schema.pos.file) == owner);
            if entry_default || schema.support_owners.contains(&owner) {
                register_support_class(&mut support_classes, &owner, &schema.name, &schema.pos)
                    .map_err(|error| vec![error])?;
                exported_schemas.insert(&schema.symbol);
            }
        }
        let source = emit::support_module(
            &module,
            &schemas,
            &compute,
            &render,
            &library::relative_library_prefix(&owner, module_prefix),
            |schema| exported_schemas.contains(&schema.symbol),
        )
        .map_err(|error| vec![error])?;
        let exports = support_export_names(&source);
        for &(name, pos) in names.into_iter().flatten() {
            if !exports.contains(name) {
                let primary = schema_name(name)
                    .and_then(|class| {
                        schemas.iter().find(|schema| {
                            schema.name == class && exported_schemas.contains(&schema.symbol)
                        })
                    })
                    .map_or(pos, |schema| &schema.pos);
                missing.push(with_import_note(
                    diagnostic(
                        "SC1",
                        format!("imported `{name}` is not a schema or pipeline fact"),
                        primary.clone(),
                    ),
                    &owner,
                    pos,
                ));
            }
        }
        if owner == entry {
            support_module = source;
        } else {
            application_support.insert(owner, source);
        }
    }
    if !missing.is_empty() {
        return Err(missing);
    }
    let layouts = schemas
        .iter()
        .map(|schema| GeneratedLayout {
            name: schema.generated_name(),
            module: module_key(&schema.pos.file),
            source_name: schema.name.clone(),
            tree: schema.tree.clone(),
            c: layout::c_layout(&schema.tree),
            wgsl: layout::wgsl_layout(&schema.tree),
        })
        .collect();
    let compute_pipelines = pipeline_definitions
        .iter()
        .map(|pipeline| GeneratedComputePipeline {
            declaration: PipelineId::new(&pipeline.pos, &pipeline.declaration),
            kernel: pipeline.entry.clone(),
            host_runnable: pipeline.host_runnable,
        })
        .collect();
    Ok(Generated {
        support_module,
        application_support,
        wgsl_structs,
        wgsl_module,
        layouts,
        pipelines,
        compute_pipelines,
        wgsl_spans,
    })
}

/// `Iterator::any` over a predicate that returns a diagnostic.
pub(crate) trait TryAny: Iterator + Sized {
    /// Returns `true` at the first item the predicate accepts, and stops there.
    ///
    /// # Errors
    ///
    /// Returns the first diagnostic the predicate returns. The remaining items stay unvisited.
    fn try_any(
        mut self,
        mut predicate: impl FnMut(Self::Item) -> Result<bool, Diagnostic>,
    ) -> Result<bool, Diagnostic> {
        for item in &mut self {
            if predicate(item)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
impl<I: Iterator> TryAny for I {}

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
    use subscript_compiler::types::ClassId;
    use subscript_compiler::Type;

    #[test]
    fn missing_hir_class_returns_internal_diagnostics() {
        let module = subscript_compiler::check_program(&[SourceFile::new("empty.ts", "")])
            .expect("empty module");
        let pos = Pos::new("broken.ts", 7, 11);
        let ty = Type::Class(ClassId(module.classes.len()));
        let errors = [
            class(&module, module.classes.len(), "test lookup", &pos).unwrap_err(),
            kernel::wgsl_type(&module, &ty, &pos).unwrap_err(),
            pipeline::type_name(&module, &ty, &pos).unwrap_err(),
            pipeline::layout(&module, &ty, 0, &pos).unwrap_err(),
            render::type_uses_f16(&module, &ty, &pos).unwrap_err(),
            schema::is_bool_vector(&module, &ty, &pos).unwrap_err(),
        ];
        for error in errors {
            assert_eq!(error.code, RuleCode::S100);
            assert!(error.message.starts_with("internal:"));
            assert!(!error.message.contains("(author)"));
            assert!(!error.message.contains("(generator)"));
            assert_eq!(error.pos, pos);
        }
    }
}
