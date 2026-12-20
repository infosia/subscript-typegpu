//! Typed-HIR to WGSL kernel emission.

use crate::registered_library;
use crate::TryAny;

use std::collections::{BTreeMap, BTreeSet};

use subscript_compiler::hir::{
    BinOp, Callee, Expr, ExprKind, ForOfKind, Function, HirChild, Module, Param, Stmt, Symbol, UnOp,
};
use subscript_compiler::{Diagnostic, Pos, RuleCode, Type};

use crate::mapping::{self, MethodEmission};
use crate::pipeline::{
    library_class, sampled_binding_kind, BindingKind, Pipeline, StorageTextureAccess,
    TextureSampleType, TextureViewDimension,
};
use crate::render::RenderPipeline;
use crate::schema::Schema;

/// Returns constructor argument indices in field order (K9).
fn constructor_order(
    module: &Module,
    class: &subscript_compiler::hir::ClassDef,
    argument_count: usize,
    pos: &Pos,
) -> Result<Vec<usize>, Diagnostic> {
    if registered_library(module, &class.pos.file) == Some("typegpu-types.ts") {
        return Ok((0..argument_count).collect());
    }
    let invalid = || {
        diagnostic(
            "K9",
            format!(
                "constructor of `{}` must assign each field from one distinct parameter and contain no other statements",
                class.name
            ),
            pos.clone(),
        )
    };
    let ctor = class.ctor.as_ref().ok_or_else(invalid)?;
    if ctor.params.len() != class.fields.len()
        || ctor.body.len() != class.fields.len()
        || argument_count != ctor.params.len()
    {
        return Err(invalid());
    }
    let mut order = vec![None; class.fields.len()];
    let mut used = BTreeSet::new();
    for statement in &ctor.body {
        let Stmt::Expr(expr) = statement else {
            return Err(invalid());
        };
        let ExprKind::Assign {
            op: None,
            target,
            value,
            ..
        } = &expr.kind
        else {
            return Err(invalid());
        };
        let ExprKind::Field { obj, name } = &target.kind else {
            return Err(invalid());
        };
        let ExprKind::Local(parameter, _, _) = &value.kind else {
            return Err(invalid());
        };
        if !matches!(obj.kind, ExprKind::This) {
            return Err(invalid());
        }
        let field = class
            .fields
            .iter()
            .position(|field| field.name == *name)
            .ok_or_else(invalid)?;
        let parameter = ctor
            .params
            .iter()
            .position(|param| param.name == *parameter)
            .ok_or_else(invalid)?;
        let slot = order.get_mut(field).ok_or_else(invalid)?;
        if slot.is_some() || !used.insert(parameter) {
            return Err(invalid());
        }
        *slot = Some(parameter);
    }
    order
        .into_iter()
        .map(|index| index.ok_or_else(invalid))
        .collect()
}

/// Reorders constructor arguments after the constructor check.
fn constructor_arguments<T: Clone>(
    args: &[T],
    order: &[usize],
    pos: &Pos,
) -> Result<Vec<T>, Diagnostic> {
    order
        .iter()
        .map(|index| {
            args.get(*index).cloned().ok_or_else(|| {
                generator_diagnostic("constructor argument index is absent", pos.clone())
            })
        })
        .collect()
}

/// Returns the conditional assignment and its branch for a boolean place (K7).
fn logical_assignment(expr: &Expr) -> Option<(&Expr, &Expr, bool)> {
    fn same_place(a: &Expr, b: &Expr) -> bool {
        match (&a.kind, &b.kind) {
            (ExprKind::Local(a, _, _), ExprKind::Local(b, _, _)) => a == b,
            (ExprKind::Field { obj: a, name: an }, ExprKind::Field { obj: b, name: bn }) => {
                an == bn && same_place(a, b)
            }
            _ => false,
        }
    }
    let ExprKind::Cond { cond, then, els } = &expr.kind else {
        return None;
    };
    if cond.ty != Type::Bool {
        return None;
    }
    for (assignment, read, negated) in [
        (then.as_ref(), els.as_ref(), false),
        (els.as_ref(), then.as_ref(), true),
    ] {
        if let ExprKind::Assign {
            op: None,
            update: None,
            target,
            ..
        } = &assignment.kind
        {
            if same_place(cond, read) && same_place(cond, target) {
                return Some((cond, assignment, negated));
            }
        }
    }
    None
}

/// A write also counts as a read (K35).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    #[default]
    Pure,
    Read,
    Write,
}

impl Effect {
    fn conflicts(self, other: Self) -> bool {
        self != Self::Pure && other != Self::Pure && self.max(other) == Self::Write
    }
}

type Prelude = Vec<(usize, String)>;

/// WGSL operand order for a source expression.
enum OperandOrder<'a> {
    Source,
    ReceiverLast,
    Fields {
        order: &'a [usize],
        args: &'a [Expr],
    },
}

impl OperandOrder<'_> {
    fn crosses(&self, index: usize, parts: &[Snippet], effect: Effect) -> bool {
        match self {
            Self::Source => false,
            Self::ReceiverLast => {
                index == 0
                    && parts
                        .iter()
                        .skip(1)
                        .any(|part| effect.conflicts(part.eval.inline))
            }
            Self::Fields { order, .. } => order
                .iter()
                .copied()
                .take_while(|source| *source != index)
                .filter(|source| *source > index)
                .filter_map(|source| parts.get(source))
                .any(|part| effect.conflicts(part.eval.inline)),
        }
    }
}

/// Keep the effects of the statements separate from the effects of the expression text.
#[derive(Debug, Clone, Default)]
struct Evaluation {
    prelude: Prelude,
    before: Effect,
    inline: Effect,
}

impl Evaluation {
    fn expression(self, text: String, precedence: u8) -> Snippet {
        Snippet {
            text,
            precedence,
            eval: self,
        }
    }
}

/// One author-WGSL line range inside an emitted module (K31).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WgslSpan {
    /// `shell <name>` or `declarations`.
    pub(crate) label: String,
    /// First one-based line of the range.
    pub(crate) start_line: u32,
    /// Last one-based line of the range.
    pub(crate) end_line: u32,
}

/// One emitted WGSL module and the author-WGSL ranges inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EmittedWgsl {
    /// The complete module text, which the committed `.wgsl` golden holds (K16).
    pub(crate) text: String,
    /// The recorded ranges, in emission order.
    pub(crate) spans: Vec<WgslSpan>,
}

/// One emitted WGSL expression and the statements that must precede it.
///
/// The emitter parenthesizes an operand by the precedence of the emitted WGSL operator, never by
/// the subscript expression kind (K14).
#[derive(Debug, Clone)]
pub(crate) struct Snippet {
    /// The WGSL expression text.
    pub(crate) text: String,
    precedence: u8,
    eval: Evaluation,
}

impl Snippet {
    /// Builds a snippet whose text needs parentheses below `precedence`. A higher number binds
    /// tighter.
    fn new(text: String, precedence: u8) -> Self {
        Self {
            text,
            precedence,
            eval: Evaluation::default(),
        }
    }

    /// Builds a snippet that never needs parentheses, such as a literal, a name, or a call.
    fn atom(text: String) -> Self {
        Self::new(text, 10)
    }
}

/// Each index has its own expression. Fields after that index form its suffix.
#[derive(Default)]
struct Place {
    root: String,
    indices: Vec<Snippet>,
    suffixes: Vec<String>,
}

impl Place {
    fn index(&mut self, index: Snippet) {
        self.indices.push(index);
        self.suffixes.push(String::new());
    }

    /// Appends the suffix after the last index or directly to the root.
    fn push_suffix(&mut self, suffix: &str) {
        self.suffixes
            .last_mut()
            .unwrap_or(&mut self.root)
            .push_str(suffix);
    }
}

/// Builds one author-facing diagnostic that names `rule`, the single rule it enforces (K17).
fn diagnostic(rule: &str, message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("{rule}: {} (author)", message.into()),
        pos,
    )
}

/// Builds a diagnostic that names the generator as its source (K15).
///
/// The author's program passed the checker, so a reader who sees one has found a generator defect.
fn generator_diagnostic(message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("K15: {} (generator)", message.into()),
        pos,
    )
}

/// Returns the module-level function of this declaration symbol, and `None` when the module
/// declares none.
fn function<'a>(module: &'a Module, symbol: &Symbol) -> Option<&'a Function> {
    crate::pipeline::function(module, symbol).or_else(|| {
        module.classes.iter().find_map(|class| {
            class
                .methods
                .iter()
                .find(|method| method_symbol(class, method) == *symbol)
        })
    })
}

/// Gives a value method a declaration identity within its class (K33).
fn method_symbol(class: &subscript_compiler::hir::ClassDef, method: &Function) -> Symbol {
    Symbol::from_full_text(format!(
        "{}::{}",
        class.symbol.full_text(),
        method.symbol.full_text()
    ))
}

/// Returns the receiver class of a method body.
fn receiver_class<'a>(
    module: &'a Module,
    function: &Function,
) -> Option<&'a subscript_compiler::hir::ClassDef> {
    module.classes.iter().find(|class| {
        class
            .methods
            .iter()
            .any(|method| std::ptr::eq(method, function))
    })
}

fn local_function_identity(symbol: &Symbol) -> Option<String> {
    fn identity(text: &str, kind: &str) -> Option<String> {
        let marker = format!("[[identity:{kind}:");
        let encoded = text.split(&marker).nth(1)?.split_once("]]")?.0;
        let bytes = encoded
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                std::str::from_utf8(pair)
                    .ok()
                    .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            })
            .collect::<Option<Vec<_>>>()?;
        String::from_utf8(bytes).ok()
    }
    let instance = identity(symbol.full_text(), "instance");
    let origin = instance.as_deref().unwrap_or(symbol.full_text());
    identity(origin, "local")
}

/// Uses source type names for vector, matrix, and schema arguments (K33).
fn helper_name(symbol: &Symbol) -> String {
    let source = symbol.source_name();
    let mut name = source
        .replace("::", "_")
        .replace(['<', ','], "_")
        .replace(['>', ' '], "");
    if let Some(path) = local_function_identity(symbol) {
        if let Some((path, _)) = path.rsplit_once('#') {
            let suffix = source
                .find('<')
                .and_then(|start| source.get(start..))
                .unwrap_or("");
            name = format!("{}{suffix}", path.replace('/', "_"))
                .replace(['<', ','], "_")
                .replace(['>', ' '], "");
        }
    }
    name
}

/// Selects an enum representation from its checked members (K32).
fn enum_type(
    module: &Module,
    id: subscript_compiler::types::EnumId,
    pos: &Pos,
) -> Result<&'static str, Diagnostic> {
    let definition = module
        .enums
        .get(id.0)
        .ok_or_else(|| generator_diagnostic("enum disappeared from typed HIR", pos.clone()))?;
    let signed = definition.members.iter().any(|(_, value)| *value < 0);
    Ok(if signed { "i32" } else { "u32" })
}

/// Returns the class name of a class type, and `None` for every other type.
fn class_name<'a>(module: &'a Module, ty: &Type) -> Option<&'a str> {
    let Type::Class(id) = ty else { return None };
    module.classes.get(id.0).map(|class| class.name.as_str())
}

/// Returns the source position of one statement. A block gives its first statement's position.
fn statement_pos(statement: &Stmt) -> Option<&Pos> {
    match statement {
        Stmt::Let { pos, .. }
        | Stmt::Return { pos, .. }
        | Stmt::If { pos, .. }
        | Stmt::While { pos, .. }
        | Stmt::DoWhile { pos, .. }
        | Stmt::For { pos, .. }
        | Stmt::ForOf { pos, .. }
        | Stmt::GeneratorForOf { pos, .. }
        | Stmt::Switch { pos, .. }
        | Stmt::Throw { pos, .. }
        | Stmt::Try { pos, .. }
        | Stmt::Using { pos, .. }
        | Stmt::Break(pos)
        | Stmt::Continue(pos) => Some(pos),
        Stmt::Expr(expr) => Some(&expr.pos),
        Stmt::Block(body) => body.first().and_then(statement_pos),
    }
}

/// Reports whether the named function comes from `file`.
///
/// The generator recognizes a library function by declaring file, never by name alone (RN1). A
/// generic instantiation can carry a position outside the library, so a parameter's file and the
/// first statement's file both count.
fn function_declared_in(module: &Module, name: &Symbol, file: &str) -> bool {
    function(module, name).is_some_and(|function| {
        registered_library(module, &function.pos.file) == Some(file)
            || function
                .params
                .iter()
                .any(|param| registered_library(module, &param.pos.file) == Some(file))
            || function
                .body
                .first()
                .and_then(statement_pos)
                .is_some_and(|pos| registered_library(module, &pos.file) == Some(file))
    })
}

/// Returns the WGSL scalar of an atomic library class, and `None` for every other type (K21).
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn atomic_scalar(
    module: &Module,
    ty: &Type,
    pos: &Pos,
) -> Result<Option<&'static str>, Diagnostic> {
    let Type::Class(id) = ty else {
        return Ok(None);
    };
    let class = crate::class(module, id.0, "kernel::atomic_scalar", pos)?;
    if registered_library(module, &class.pos.file) != Some("typegpu-types.ts") {
        return Ok(None);
    }

    Ok(match class.name.as_str() {
        "AtomicU32" => Some("u32"),
        "AtomicI32" => Some("i32"),
        _ => None,
    })
}

/// Reports whether `ty` holds an atomic at any depth (K21).
///
/// An atomic cannot be copied to a local or written as a whole, so a schema that holds one is
/// restricted wherever a plain schema is not.
///
/// # Errors
///
/// If a field names a class the module does not hold, returns an internal diagnostic.
fn type_contains_atomic(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    /// Descends one type. `seen` holds the class ids already visited, so a cycle terminates.
    fn visit(
        module: &Module,
        ty: &Type,
        seen: &mut BTreeSet<usize>,
        pos: &Pos,
    ) -> Result<bool, Diagnostic> {
        if atomic_scalar(module, ty, pos)?.is_some() {
            return Ok(true);
        }
        match ty {
            Type::FixedArray(item, _) | Type::Array(item) => visit(module, item, seen, pos),
            Type::Class(id) if seen.insert(id.0) => {
                crate::class(module, id.0, "kernel::type_contains_atomic", pos)?
                    .fields
                    .iter()
                    .try_any(|field| visit(module, &field.ty, seen, &field.pos))
            }
            _ => Ok(false),
        }
    }
    visit(module, ty, &mut BTreeSet::new(), pos)
}

/// Reports whether `ty` is the `PrivateVar<T>` wrapper that `privateVar` returns (K20).
fn is_private_var(module: &Module, ty: &Type) -> bool {
    library_class(module, ty).is_some_and(|class| class.name.starts_with("PrivateVar<"))
}

/// The WGSL form of one module-level declaration that a kernel reads (K19, K20).
#[derive(Debug, Clone)]
enum KernelGlobalKind {
    /// A `const` whose initializer the generator folds.
    Constant(Expr),
    /// A `var<private>` and its initializer expression.
    Private(Expr),
    /// A `var<workgroup>` of one value, which takes no initializer.
    WorkgroupVar,
    /// A `var<workgroup>` array of this literal length.
    WorkgroupArray(u32),
}

/// One module-level declaration that a kernel's call graph reads.
#[derive(Debug, Clone)]
struct KernelGlobal {
    /// The checker's declaration symbol, which a global reference carries.
    symbol: Symbol,
    /// The author's declaration name, which the emitter mangles (K14).
    name: String,
    /// The value type. A wrapper gives the `T` it carries, never the wrapper class.
    ty: Type,
    /// The WGSL form.
    kind: KernelGlobalKind,
    /// The declaration position.
    pos: Pos,
}

/// Returns the declaration and the explicit argument count of a kernel call.
fn declared_call<'a>(module: &'a Module, expr: &Expr) -> Option<(&'a Function, usize)> {
    let (function, count) = match &expr.kind {
        ExprKind::Call {
            callee: Callee::Func(name),
            args,
            reference_writes: _,
            box_fill: _,
        } => (crate::pipeline::function(module, name)?, args.len()),
        ExprKind::Call {
            callee: Callee::Method { recv, name },
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            let Type::Class(id) = recv.ty else {
                return None;
            };
            let class = module.classes.get(id.0)?;
            if !class.is_value {
                return None;
            }
            (
                class.methods.iter().find(|method| method.symbol == *name)?,
                args.len(),
            )
        }
        ExprKind::New { class, args } => (module.classes.get(class.0)?.ctor.as_ref()?, args.len()),
        _ => return None,
    };
    if matches!(
        registered_library(module, &function.pos.file),
        Some("typegpu-types.ts" | "typegpu.ts")
    ) {
        return None;
    }
    Some((function, count))
}

/// Supplies the trailing arguments before the emitter applies the call or constructor rules.
fn expanded_call(module: &Module, expr: &Expr) -> Option<Expr> {
    let (function, count) = declared_call(module, expr)?;
    if count >= function.params.len() {
        return None;
    }
    let mut call = expr.clone();
    let (ExprKind::Call {
        args,
        callee: _,
        reference_writes: _,
        box_fill: _,
    }
    | ExprKind::New { args, .. }) = &mut call.kind
    else {
        return None;
    };
    args.extend(
        function
            .params
            .iter()
            .skip(count)
            .filter_map(|param| param.default.clone()),
    );
    Some(call)
}

fn invalid_default(
    module: &Module,
    function: &Function,
    param: &Param,
    reason: &str,
) -> Diagnostic {
    let owner = module.classes.iter().find(|class| {
        class
            .ctor
            .iter()
            .chain(&class.methods)
            .any(|member| std::ptr::eq(member, function))
    });
    let name = owner.map_or_else(
        || function.name.clone(),
        |class| format!("{}.{}", class.name, function.name),
    );
    diagnostic(
        "K34",
        format!(
            "default for parameter `{}` of `{name}` {reason}",
            param.name
        ),
        param.pos.clone(),
    )
}

/// Checks a declared default against the same expression rules as an explicit argument.
fn validate_call_defaults(module: &Module, expr: &Expr) -> Result<(), Diagnostic> {
    let Some((function, _)) = declared_call(module, expr) else {
        return Ok(());
    };
    for param in &function.params {
        let Some(default) = &param.default else {
            continue;
        };
        if binding_parameter_kind(module, &param.ty).is_some() {
            return Err(invalid_default(
                module,
                function,
                param,
                "is on a binding parameter",
            ));
        }
        let mut reached = BTreeSet::new();
        visit_call_expressions(
            module,
            HirChild::Expr(default),
            &mut Vec::new(),
            &mut |value| {
                match &value.kind {
                    ExprKind::Local(..) | ExprKind::This => {
                        return Err(invalid_default(
                            module,
                            function,
                            param,
                            "reads a parameter or receiver",
                        ))
                    }
                    ExprKind::Global(symbol, _) => {
                        reached.insert(symbol.clone());
                    }
                    _ => {}
                }
                Ok(())
            },
        )?;
        let globals = globals_for_symbols(module, &reached)
            .map_err(|_| invalid_default(module, function, param, "uses an unsupported global"))?;
        let names = ModuleNames::default();
        Emitter::helper(module, function, &globals, &names, &[])
            .snippet(default)
            .map_err(|_| {
                invalid_default(
                    module,
                    function,
                    param,
                    "contains an unsupported expression",
                )
            })?;
    }
    Ok(())
}

/// Visits explicit expressions and the defaults that the caller evaluates.
fn visit_call_expressions<'a>(
    module: &'a Module,
    node: HirChild<'a>,
    active: &mut Vec<&'a Expr>,
    visit: &mut impl FnMut(&'a Expr) -> Result<(), Diagnostic>,
) -> Result<(), Diagnostic> {
    let children = match node {
        HirChild::Expr(expr) => {
            visit(expr)?;
            if let Some((function, count)) = declared_call(module, expr) {
                for param in function.params.iter().skip(count) {
                    if let Some(default) = &param.default {
                        if active.iter().any(|prior| std::ptr::eq(*prior, default)) {
                            return Err(invalid_default(
                                module,
                                function,
                                param,
                                "recursively requires itself",
                            ));
                        }
                        active.push(default);
                        visit_call_expressions(module, HirChild::Expr(default), active, visit)?;
                        active.pop();
                    }
                }
            }
            expr.children()
        }
        HirChild::Stmt(stmt) => stmt.children(),
    };
    for child in children {
        visit_call_expressions(module, child, active, visit)?;
    }
    Ok(())
}

fn global_names(
    module: &Module,
    node: HirChild<'_>,
    out: &mut BTreeSet<Symbol>,
) -> Result<(), Diagnostic> {
    visit_call_expressions(module, node, &mut Vec::new(), &mut |expr| {
        if let ExprKind::Global(name, _) = &expr.kind {
            out.insert(name.clone());
        }
        Ok(())
    })
}

/// Returns the `T` that a library wrapper class carries in its host-body field.
///
/// `field_name` is that field, `value` for one value and `values` for an array. A `T[]` field
/// gives the element type. The result is `None` when the class holds no such field.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn wrapper_item_type(
    module: &Module,
    ty: &Type,
    field_name: &str,
    pos: &Pos,
) -> Result<Option<Type>, Diagnostic> {
    let Type::Class(id) = ty else { return Ok(None) };
    let class = crate::class(module, id.0, "kernel::wrapper_item_type", pos)?;
    Ok(class
        .fields
        .iter()
        .find(|field| field.name == field_name)
        .map(|field| match &field.ty {
            Type::Array(item) => (**item).clone(),
            item => item.clone(),
        }))
}

/// Returns the module-level declarations that one kernel's call graph reads (K19, K20).
///
/// The result follows the module's declaration order, which the emitter writes them in (K14).
///
/// # Errors
///
/// A kernel that reads a mutable global gives a K19 diagnostic. A variable wrapper with no value
/// type or a non-literal length gives a K20 diagnostic. A cycle in the call graph gives a K2
/// diagnostic.
fn kernel_globals(
    module: &Module,
    kernel: &Function,
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<KernelGlobal>, Diagnostic> {
    let helpers = dependencies(module, kernel, shells)?;
    let mut reached = BTreeSet::new();
    for statement in &kernel.body {
        global_names(module, HirChild::Stmt(statement), &mut reached)?;
    }
    for helper in helpers {
        if let Some(function) = function(module, &helper) {
            for statement in &function.body {
                global_names(module, HirChild::Stmt(statement), &mut reached)?;
            }
        }
    }
    // A reached constant's initializer can read another constant, which the kernel never names.
    // The set grows until it stops, so the emitted module declares every name it uses (K19).
    loop {
        let before = reached.len();
        for global in &module.globals {
            if reached.contains(&global.symbol) {
                global_names(module, HirChild::Expr(&global.init), &mut reached)?;
            }
        }
        if reached.len() == before {
            break;
        }
    }

    globals_for_symbols(module, &reached)
}

fn globals_for_symbols(
    module: &Module,
    reached: &BTreeSet<Symbol>,
) -> Result<Vec<KernelGlobal>, Diagnostic> {
    let mut globals = Vec::new();
    for global in module
        .globals
        .iter()
        .filter(|global| reached.contains(&global.symbol))
    {
        if global.mutable {
            return Err(diagnostic(
                "K19",
                format!("mutable global `{}` is read by a kernel", global.name),
                global.pos.clone(),
            ));
        }
        // The three library factories decide the address space (K20). Every other initializer is
        // a module constant, which the emitter folds (K19).
        let wrapper = match &global.init.kind {
            ExprKind::Call {
                callee: Callee::Func(name),
                args,
                reference_writes: _,
                box_fill: _,
            } if function_declared_in(module, name, "typegpu.ts") => {
                Some((crate::base_name(name), args.as_slice()))
            }
            _ => None,
        };
        let (ty, kind) = match wrapper.as_ref().map(|(name, args)| (name.as_str(), *args)) {
            Some(("privateVar", [init])) => (
                wrapper_item_type(module, &global.ty, "value", &global.pos)?.ok_or_else(|| {
                    diagnostic(
                        "K20",
                        "private variable has no value type",
                        global.pos.clone(),
                    )
                })?,
                KernelGlobalKind::Private(init.clone()),
            ),
            Some(("workgroupVar", [])) => (
                wrapper_item_type(module, &global.ty, "values", &global.pos)?.ok_or_else(|| {
                    diagnostic(
                        "K20",
                        "workgroup variable has no value type",
                        global.pos.clone(),
                    )
                })?,
                KernelGlobalKind::WorkgroupVar,
            ),
            Some(("workgroupArray", [length])) => {
                let ExprKind::Int(length) = length.kind else {
                    return Err(diagnostic(
                        "K20",
                        "workgroup array length is not an integer literal",
                        length.pos.clone(),
                    ));
                };
                let length = u32::try_from(length).map_err(|_| {
                    diagnostic(
                        "K20",
                        "workgroup array length is outside u32",
                        global.pos.clone(),
                    )
                })?;
                (
                    wrapper_item_type(module, &global.ty, "values", &global.pos)?.ok_or_else(
                        || {
                            diagnostic(
                                "K20",
                                "workgroup array has no item type",
                                global.pos.clone(),
                            )
                        },
                    )?,
                    KernelGlobalKind::WorkgroupArray(length),
                )
            }
            _ => (
                global.ty.clone(),
                KernelGlobalKind::Constant(global.init.clone()),
            ),
        };
        globals.push(KernelGlobal {
            symbol: global.symbol.clone(),
            name: global.name.clone(),
            ty,
            kind,
            pos: global.pos.clone(),
        });
    }
    Ok(globals)
}

fn render_kernels<'a>(
    module: &'a Module,
    pipeline: &RenderPipeline,
) -> Result<Vec<&'a Function>, Diagnostic> {
    pipeline
        .entries()
        .map(|entry| {
            function(module, entry).ok_or_else(|| {
                generator_diagnostic(
                    "a render kernel disappeared from typed HIR",
                    pipeline.pos.clone(),
                )
            })
        })
        .collect()
}

/// Returns the declarations that the render entry points read, with no repeat (RN9).
///
/// Shared declarations appear once, in the module's declaration order (K14).
///
/// # Errors
///
/// Returns the diagnostics of `kernel_globals`.
fn render_kernel_globals(
    module: &Module,
    kernels: &[&Function],
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<KernelGlobal>, Diagnostic> {
    let mut reached = BTreeMap::new();
    for kernel in kernels {
        for global in kernel_globals(module, kernel, shells)? {
            reached.insert(global.symbol.clone(), global);
        }
    }
    Ok(module
        .globals
        .iter()
        .filter_map(|global| reached.remove(&global.symbol))
        .collect())
}

/// Returns the module constants and variables that the kernel's call graph reads (K19, K20).
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in the call graph. A reached global with no WGSL form
/// gives a K19 or K20 diagnostic.
pub(crate) fn reached_global_names(
    module: &Module,
    pipeline: &Pipeline,
    shells: &crate::shell::ShellProgram,
) -> Result<BTreeSet<String>, Diagnostic> {
    let kernel = function(module, &pipeline.entry)
        .ok_or_else(|| generator_diagnostic("kernel disappeared from HIR", pipeline.pos.clone()))?;
    Ok(kernel_globals(module, kernel, shells)?
        .into_iter()
        .map(|global| global.name)
        .collect())
}

/// Returns the module constants and variables that the render entry points read (K19, K20).
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in a call graph. A reached global with no WGSL form
/// gives a K19 or K20 diagnostic.
pub(crate) fn reached_render_global_names(
    module: &Module,
    pipeline: &RenderPipeline,
    shells: &crate::shell::ShellProgram,
) -> Result<BTreeSet<String>, Diagnostic> {
    let kernels = render_kernels(module, pipeline)?;
    Ok(render_kernel_globals(module, &kernels, shells)?
        .into_iter()
        .map(|global| global.name)
        .collect())
}

/// Reports whether `expr` holds a construct that sequential host simulation cannot keep (CL2).
///
/// A barrier call, an atomic method, and a write to a private variable each give `true`. The host
/// lane runs invocations in sequence, which is not the GPU's per-invocation state.
///
/// # Errors
///
/// If a receiver type names a class the module does not hold, returns an internal diagnostic.
fn expression_blocks_host(module: &Module, expression: &Expr) -> Result<bool, Diagnostic> {
    let expanded = expanded_call(module, expression);
    let expression = expanded.as_ref().unwrap_or(expression);
    Ok(match &expression.kind {
        ExprKind::Seq { effects, value } => effects
            .iter()
            .chain(std::iter::once(value.as_ref()))
            .try_any(|item| expression_blocks_host(module, item))?,
        ExprKind::AbsenceTest { value: operand, .. }
        | ExprKind::Unary { operand, .. }
        | ExprKind::Cast(operand)
        | ExprKind::Length(operand)
        | ExprKind::Field { obj: operand, .. } => expression_blocks_host(module, operand)?,
        ExprKind::Binary { left, right, .. }
        | ExprKind::Assign {
            target: left,
            value: right,
            ..
        } => expression_blocks_host(module, left)? || expression_blocks_host(module, right)?,
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            let callee_blocks = match callee {
                Callee::Func(name) => {
                    matches!(
                        crate::base_name(name).as_str(),
                        "workgroupBarrier" | "storageBarrier"
                    ) && function_declared_in(module, name, "typegpu.ts")
                }
                Callee::Method { recv, name } => {
                    atomic_scalar(module, &recv.ty, &expression.pos)?.is_some()
                        || (name.source_name() == "$=" && is_private_var(module, &recv.ty))
                        || expression_blocks_host(module, recv)?
                }
                Callee::Value(value) => expression_blocks_host(module, value)?,
                _ => false,
            };
            callee_blocks
                || args
                    .iter()
                    .try_any(|arg| expression_blocks_host(module, arg))?
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => args
            .iter()
            .try_any(|arg| expression_blocks_host(module, arg))?,
        ExprKind::DescriptorLit { fields, .. } => fields
            .iter()
            .flatten()
            .try_any(|value| expression_blocks_host(module, value))?,
        ExprKind::Index { obj, index, .. } => {
            expression_blocks_host(module, obj)? || expression_blocks_host(module, index)?
        }
        ExprKind::Cond { cond, then, els } => {
            expression_blocks_host(module, cond)?
                || expression_blocks_host(module, then)?
                || expression_blocks_host(module, els)?
        }
        _ => false,
    })
}

/// Runs `expression_blocks_host` over every expression the statements hold, nested bodies
/// included.
///
/// # Errors
///
/// Returns the internal diagnostics of `expression_blocks_host`.
fn statements_block_host(module: &Module, statements: &[Stmt]) -> Result<bool, Diagnostic> {
    statements.iter().try_any(|statement| {
        Ok(match statement {
            Stmt::Let { init, .. } | Stmt::Expr(init) => expression_blocks_host(module, init)?,
            Stmt::Return { value, .. } => value
                .as_ref()
                .into_iter()
                .try_any(|value| expression_blocks_host(module, value))?,
            Stmt::If {
                cond, then, els, ..
            } => {
                expression_blocks_host(module, cond)?
                    || statements_block_host(module, then)?
                    || els
                        .as_ref()
                        .into_iter()
                        .try_any(|items| statements_block_host(module, items))?
            }
            Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                expression_blocks_host(module, cond)? || statements_block_host(module, body)?
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
                ..
            } => {
                init.as_deref()
                    .into_iter()
                    .try_any(|item| statements_block_host(module, std::slice::from_ref(item)))?
                    || cond
                        .as_ref()
                        .into_iter()
                        .try_any(|value| expression_blocks_host(module, value))?
                    || statements_block_host(module, step)?
                    || statements_block_host(module, body)?
            }
            Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
                expression_blocks_host(module, subject)? || statements_block_host(module, body)?
            }
            Stmt::Switch { disc, cases, .. } => {
                expression_blocks_host(module, disc)?
                    || cases.iter().try_any(|case| {
                        Ok({
                            case.test
                                .as_ref()
                                .into_iter()
                                .try_any(|test| expression_blocks_host(module, test))?
                                || statements_block_host(module, &case.body)?
                        })
                    })?
            }
            Stmt::Block(body) => statements_block_host(module, body)?,
            Stmt::Using {
                body, finalizer, ..
            } => {
                statements_block_host(module, body)?
                    || finalizer
                        .as_ref()
                        .into_iter()
                        .try_any(|items| statements_block_host(module, items))?
            }
            Stmt::Try { body, handler, .. } => {
                statements_block_host(module, body)? || statements_block_host(module, handler)?
            }
            Stmt::Throw { value, .. } => expression_blocks_host(module, value)?,
            Stmt::Break(_) | Stmt::Continue(_) => false,
        })
    })
}

/// Reports whether sequential host simulation keeps the kernel's behavior (CL2).
///
/// A barrier, a workgroup variable, an atomic method, and a write to a private variable each
/// give `false`. The support module exports the result as `<name>_HOST_RUNNABLE`.
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in the call graph.
pub(crate) fn host_runnable(
    module: &Module,
    kernel: &Function,
    shells: &crate::shell::ShellProgram,
) -> Result<bool, Diagnostic> {
    let globals = kernel_globals(module, kernel, shells)?;
    if globals.iter().any(|global| {
        matches!(
            global.kind,
            KernelGlobalKind::WorkgroupVar | KernelGlobalKind::WorkgroupArray(_)
        )
    }) {
        return Ok(false);
    }
    if statements_block_host(module, &kernel.body)? {
        return Ok(false);
    }
    for helper in dependencies(module, kernel, shells)? {
        if crate::shell::function_is_shell(shells, &helper) {
            continue;
        }
        if function(module, &helper)
            .into_iter()
            .try_any(|function| statements_block_host(module, &function.body))?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Reports whether the kernel or a helper it reaches calls a barrier (K22).
///
/// A shell never counts, because the lexical fence rejects a barrier token (K30). A guarded
/// declaration whose kernel reaches a barrier is a PI15 diagnostic.
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in the call graph.
pub(crate) fn reaches_barrier(
    module: &Module,
    kernel: &Function,
    shells: &crate::shell::ShellProgram,
) -> Result<bool, Diagnostic> {
    if contains_barrier(module, &kernel.body) {
        return Ok(true);
    }
    for helper in dependencies(module, kernel, shells)? {
        if crate::shell::function_is_shell(shells, &helper) {
            continue;
        }
        if function(module, &helper)
            .is_some_and(|function| contains_barrier(module, &function.body))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Returns the WGSL spelling of one kernel value type (K4).
///
/// A schema class and a varyings class give the mangled struct name (K14).
///
/// # Errors
///
/// Returns a K4 diagnostic for `f16`, and a K5 diagnostic for a reference class and for every
/// other type outside the kernel value set.
pub(crate) fn wgsl_type(module: &Module, ty: &Type, pos: &Pos) -> Result<String, Diagnostic> {
    Ok(match ty {
        Type::F32 => "f32".to_owned(),
        Type::I32 => "i32".to_owned(),
        Type::U32 => "u32".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Enum(id) => enum_type(module, *id, pos)?.to_owned(),
        Type::F16 => {
            return Err(diagnostic(
                "K4",
                "f16 is storage-only in kernels",
                pos.clone(),
            ))
        }
        Type::FixedArray(item, length) => {
            format!(
                "array<{}, {}>",
                wgsl_type(module, item, pos)?,
                crate::wgsl_u32_literal(length)
            )
        }
        Type::Class(id) => {
            let class = crate::class(module, id.0, "kernel::wgsl_type", pos)?;
            if !class.is_value {
                return Err(diagnostic(
                    "K5",
                    format!(
                        "reference class `{}` is not a kernel value type",
                        class.name
                    ),
                    pos.clone(),
                ));
            }
            if registered_library(module, &class.pos.file) != Some("typegpu-types.ts") {
                return Ok(mapping::ident(&crate::struct_name(module, class)));
            }
            match class.name.as_str() {
                "Vec2f" => "vec2<f32>".to_owned(),
                "Vec3f" => "vec3<f32>".to_owned(),
                "Vec4f" => "vec4<f32>".to_owned(),
                "Vec2i" => "vec2<i32>".to_owned(),
                "Vec3i" => "vec3<i32>".to_owned(),
                "Vec4i" => "vec4<i32>".to_owned(),
                "Vec2u" => "vec2<u32>".to_owned(),
                "Vec3u" => "vec3<u32>".to_owned(),
                "Vec4u" => "vec4<u32>".to_owned(),
                "Vec2b" => "vec2<bool>".to_owned(),
                "Vec3b" => "vec3<bool>".to_owned(),
                "Vec4b" => "vec4<bool>".to_owned(),
                "Vec2h" => "vec2<f16>".to_owned(),
                "Vec3h" => "vec3<f16>".to_owned(),
                "Vec4h" => "vec4<f16>".to_owned(),
                "Mat2x2f" => "mat2x2<f32>".to_owned(),
                "Mat3x3f" => "mat3x3<f32>".to_owned(),
                "Mat4x4f" => "mat4x4<f32>".to_owned(),
                "AtomicU32" => "atomic<u32>".to_owned(),
                "AtomicI32" => "atomic<i32>".to_owned(),
                name => mapping::ident(name),
            }
        }
        _ => {
            return Err(diagnostic(
                "K5",
                format!(
                    "type `{}` is not allowed in a kernel",
                    type_name(module, ty, pos)?
                ),
                pos.clone(),
            ))
        }
    })
}

/// Returns the `@group @binding var` declaration line of one binding (PI5, TX1).
///
/// The emitter writes these in group and binding order, which K14 fixes.
///
/// # Errors
///
/// Returns the diagnostics of `wgsl_type` for a buffer item type outside the kernel value set.
fn binding_declaration(
    module: &Module,
    group: u32,
    binding: &crate::pipeline::Binding,
    names: &ModuleNames,
) -> Result<String, Diagnostic> {
    let name = names.binding_name(group, binding);
    let declaration = match binding.kind {
        BindingKind::Uniform => format!(
            "var<uniform> {name}: {};",
            wgsl_type(module, &binding.item_ty, &binding.pos)?,
        ),
        BindingKind::Guard => format!("var<uniform> {name}: vec3<u32>;"),
        BindingKind::Storage | BindingKind::MutStorage => format!(
            "var<{}> {name}: array<{}>;",
            binding.kind.wgsl(),
            wgsl_type(module, &binding.item_ty, &binding.pos)?,
        ),
        BindingKind::Texture(sample, dimension) => {
            format!("var {name}: {};", sample.wgsl(dimension))
        }
        BindingKind::StorageTexture(format, access, dimension) => {
            format!(
                "var {name}: texture_storage_{}<{}, {}>;",
                dimension.wgsl(),
                format.wgsl(),
                access.wgsl(),
            )
        }
        BindingKind::InputAttachment(index) => format!(
            "@input_attachment_index({}) var {name}: input_attachment<f32>;",
            crate::wgsl_u32_literal(index)
        ),
        BindingKind::Sampler => format!("var {name}: sampler;"),
        BindingKind::ComparisonSampler => format!("var {name}: sampler_comparison;"),
    };
    Ok(format!(
        "@group({}) @binding({}) {declaration}\n",
        crate::wgsl_u32_literal(group),
        crate::wgsl_u32_literal(binding.index),
    ))
}

/// Renders one type the way the checker prints it, for a diagnostic message.
///
/// # Errors
///
/// If the type names a class, an enum, or a string alias the module does not hold, returns an
/// internal diagnostic.
fn type_name(module: &Module, ty: &Type, pos: &Pos) -> Result<String, Diagnostic> {
    crate::pipeline::type_name(module, ty, pos)
}

/// Returns the WGSL spelling of one binary operator, and `None` for an operator outside K9.
fn binop(op: BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        // Measured at ba6aa2e: a u32 / u32 expression has Type::U32 in typed HIR.
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        _ => return None,
    })
}

/// Returns the precedence of the emitted WGSL operator. A higher number binds tighter.
///
/// The emitter judges parentheses on the emitted operator, never on the subscript expression kind
/// (K14). An operator outside the binary set gives 0.
fn binary_precedence(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::BitOr => 3,
        BinOp::BitAnd => 4,
        BinOp::Eq | BinOp::Ne => 5,
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 6,
        BinOp::Add | BinOp::Sub => 7,
        BinOp::Mul | BinOp::Div | BinOp::Rem => 8,
        _ => 0,
    }
}

fn is_bitwise_operator(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr | BinOp::UShr
    )
}

fn is_arithmetic_or_comparison_operator(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Rem
            | BinOp::Eq
            | BinOp::Ne
            | BinOp::Lt
            | BinOp::Le
            | BinOp::Gt
            | BinOp::Ge
    )
}

/// Reports whether `operand` needs parentheses inside a `parent` bitwise expression (K14).
///
/// WGSL gives two different bitwise operators no relative precedence, and Tint refuses a bitwise
/// operator mixed with an arithmetic or a comparison operator. `naga` accepts both forms, so the
/// emitter parenthesizes on the stricter side.
fn mixed_bitwise_chain(parent: BinOp, operand: &Expr) -> bool {
    let ExprKind::Binary { op: child, .. } = &operand.kind else {
        return false;
    };
    is_bitwise_operator(parent)
        && (is_arithmetic_or_comparison_operator(*child)
            || (is_bitwise_operator(*child) && parent != *child))
}

/// Returns one operand's text, parenthesized where the emitted WGSL needs it (K14).
///
/// `parent` is the enclosing operator's precedence and `right` marks the right operand, which
/// takes parentheses at equal precedence so that the emitted tree keeps the source's grouping.
/// `mixed_bitwise` comes from `mixed_bitwise_chain`. A mixed `&&` and `||` chain also takes them,
/// because Tint requires them and `naga` does not.
fn binary_operand(value: &Snippet, parent: u8, right: bool, mixed_bitwise: bool) -> String {
    let mixed_logical = matches!((parent, value.precedence), (1, 2) | (2, 1));
    if mixed_logical
        || mixed_bitwise
        || value.precedence < parent
        || (right && value.precedence == parent)
    {
        format!("({})", value.text)
    } else {
        value.text.clone()
    }
}

/// Returns the WGSL spelling of one literal, with the suffix its HIR type gives (K6, K14).
///
/// # Errors
///
/// Returns a K5 diagnostic for an `f64` literal, and a K6 diagnostic when the literal and its type
/// do not pair.
fn literal(expr: &Expr) -> Result<String, Diagnostic> {
    match (&expr.kind, &expr.ty) {
        (ExprKind::Int(value), Type::U32) => Ok(crate::wgsl_u32_literal(value)),
        (ExprKind::Int(value), Type::I32) => Ok(crate::wgsl_i32_literal(*value)),
        (ExprKind::Float(value), Type::F32) => Ok(f32_literal(*value)),
        (ExprKind::Float(_), Type::F64) => Err(diagnostic(
            "K5",
            "f64 is outside the kernel value types",
            expr.pos.clone(),
        )),
        (ExprKind::Bool(value), Type::Bool) => Ok(value.to_string()),
        _ => Err(diagnostic(
            "K6",
            "literal has no WGSL spelling for its HIR type",
            expr.pos.clone(),
        )),
    }
}

/// Returns the value of a non-finite literal, including unary negation (K11).
fn non_finite_literal(expr: &Expr) -> Option<f64> {
    match &expr.kind {
        ExprKind::Float(value) if !value.is_finite() => Some(*value),
        ExprKind::Unary {
            op: UnOp::Neg,
            operand,
        } => non_finite_literal(operand).map(|value| -value),
        _ => None,
    }
}

/// Rejects a non-finite literal before WGSL emission (K11).
fn reject_non_finite(expr: &Expr) -> Result<(), Diagnostic> {
    let Some(value) = non_finite_literal(expr) else {
        return Ok(());
    };
    let name = if value.is_nan() {
        "NaN"
    } else if value.is_sign_negative() {
        "-Infinity"
    } else {
        "Infinity"
    };
    Err(diagnostic(
        "K11",
        format!("non-finite float literal {name}"),
        expr.pos.clone(),
    ))
}

/// Returns the WGSL `f32` spelling of a value, with a fraction part and the `f` suffix (K14).
fn f32_literal(value: f64) -> String {
    let mut text = value.to_string();
    if !text.contains('.') && !text.contains('e') && !text.contains('E') {
        text.push_str(".0");
    }
    format!("{text}f")
}

/// Reports whether `ty` can reach a kernel as a WGSL `const` (K19).
///
/// The set is a scalar, a library vector or matrix, and a `FixedArray` of a foldable type. An
/// atomic is outside it.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn constant_type(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(match ty {
        Type::F32 | Type::I32 | Type::U32 | Type::Bool => true,
        Type::FixedArray(item, _) => constant_type(module, item, pos)?,
        Type::Class(id) => {
            let class = crate::class(module, id.0, "kernel::constant_type", pos)?;
            registered_library(module, &class.pos.file) == Some("typegpu-types.ts")
                && (class.name.starts_with("Vec") || class.name.starts_with("Mat"))
                && atomic_scalar(module, ty, pos)?.is_none()
        }
        _ => false,
    })
}

/// The value of one folded module constant initializer (K19).
#[derive(Clone)]
enum FoldedConstant {
    Bool(bool),
    I32(i32),
    U32(u32),
    F32(f32),
    /// A vector, a matrix, or an array, which folds its arguments and keeps the call form.
    Construct {
        /// The emitted WGSL type spelling, such as `vec3<f32>`.
        constructor: String,
        /// The folded arguments, in order.
        args: Vec<FoldedConstant>,
    },
}

impl FoldedConstant {
    /// Returns the WGSL text of this value.
    ///
    /// A negative `i32` takes the precedence of a unary negation, so an enclosing operator
    /// parenthesizes it (K14).
    fn snippet(&self) -> Snippet {
        match self {
            Self::Bool(value) => Snippet::atom(value.to_string()),
            Self::I32(value) => {
                if *value < 0 {
                    Snippet::new(crate::wgsl_i32_literal(i64::from(*value)), 9)
                } else {
                    Snippet::atom(crate::wgsl_i32_literal(i64::from(*value)))
                }
            }
            Self::U32(value) => Snippet::atom(crate::wgsl_u32_literal(value)),
            Self::F32(value) => {
                let mut text = value.to_string();
                if !text.contains('.') && !text.contains('e') && !text.contains('E') {
                    text.push_str(".0");
                }
                Snippet::atom(format!("{text}f"))
            }
            Self::Construct { constructor, args } => Snippet::atom(format!(
                "{constructor}({})",
                args.iter()
                    .map(|arg| arg.snippet().text)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
}

/// Builds the K19 diagnostic for constant arithmetic that leaves the constant's type.
fn constant_overflow(ty: &str, pos: &Pos) -> Diagnostic {
    diagnostic(
        "K19",
        format!("module constant arithmetic overflows {ty}"),
        pos.clone(),
    )
}

/// Folds one binary operation over two constant values (K19).
///
/// The arithmetic is checked in the constant's own type, so the folded value is the value the GPU
/// reads.
///
/// # Errors
///
/// Returns a K19 diagnostic for an overflow, a division by zero, an operator the type does not
/// carry, and a pair of operands of different types.
fn fold_binary(
    op: BinOp,
    left: FoldedConstant,
    right: FoldedConstant,
    pos: &Pos,
) -> Result<FoldedConstant, Diagnostic> {
    macro_rules! checked_integer {
        ($left:expr, $right:expr, $ty:literal, $variant:ident) => {{
            let left = $left;
            let right = $right;
            let value = match op {
                BinOp::Add => left.checked_add(right),
                BinOp::Sub => left.checked_sub(right),
                BinOp::Mul => left.checked_mul(right),
                BinOp::Div if right == 0 => {
                    return Err(diagnostic(
                        "K19",
                        "module constant divides by zero",
                        pos.clone(),
                    ));
                }
                BinOp::Div => left.checked_div(right),
                BinOp::Rem if right == 0 => {
                    return Err(diagnostic(
                        "K19",
                        "module constant divides by zero",
                        pos.clone(),
                    ));
                }
                BinOp::Rem => left.checked_rem(right),
                BinOp::BitAnd => Some(left & right),
                BinOp::BitOr => Some(left | right),
                BinOp::Eq => return Ok(FoldedConstant::Bool(left == right)),
                BinOp::Ne => return Ok(FoldedConstant::Bool(left != right)),
                BinOp::Lt => return Ok(FoldedConstant::Bool(left < right)),
                BinOp::Le => return Ok(FoldedConstant::Bool(left <= right)),
                BinOp::Gt => return Ok(FoldedConstant::Bool(left > right)),
                BinOp::Ge => return Ok(FoldedConstant::Bool(left >= right)),
                _ => None,
            }
            .ok_or_else(|| constant_overflow($ty, pos))?;
            Ok(FoldedConstant::$variant(value))
        }};
    }

    match (left, right) {
        (FoldedConstant::I32(left), FoldedConstant::I32(right)) => {
            checked_integer!(left, right, "i32", I32)
        }
        (FoldedConstant::U32(left), FoldedConstant::U32(right)) => {
            checked_integer!(left, right, "u32", U32)
        }
        (FoldedConstant::F32(left), FoldedConstant::F32(right)) => {
            let value = match op {
                BinOp::Add => left + right,
                BinOp::Sub => left - right,
                BinOp::Mul => left * right,
                BinOp::Div if right == 0.0 => {
                    return Err(diagnostic(
                        "K19",
                        "module constant divides by zero",
                        pos.clone(),
                    ));
                }
                BinOp::Div => left / right,
                BinOp::Rem if right == 0.0 => {
                    return Err(diagnostic(
                        "K19",
                        "module constant divides by zero",
                        pos.clone(),
                    ));
                }
                BinOp::Rem => left % right,
                BinOp::Eq => return Ok(FoldedConstant::Bool(left == right)),
                BinOp::Ne => return Ok(FoldedConstant::Bool(left != right)),
                BinOp::Lt => return Ok(FoldedConstant::Bool(left < right)),
                BinOp::Le => return Ok(FoldedConstant::Bool(left <= right)),
                BinOp::Gt => return Ok(FoldedConstant::Bool(left > right)),
                BinOp::Ge => return Ok(FoldedConstant::Bool(left >= right)),
                _ => {
                    return Err(diagnostic(
                        "K19",
                        "module constant uses an unsupported binary operator",
                        pos.clone(),
                    ));
                }
            };
            if !value.is_finite() {
                return Err(constant_overflow("f32", pos));
            }
            Ok(FoldedConstant::F32(value))
        }
        (FoldedConstant::Bool(left), FoldedConstant::Bool(right)) => match op {
            BinOp::And => Ok(FoldedConstant::Bool(left && right)),
            BinOp::Or => Ok(FoldedConstant::Bool(left || right)),
            BinOp::Eq => Ok(FoldedConstant::Bool(left == right)),
            BinOp::Ne => Ok(FoldedConstant::Bool(left != right)),
            _ => Err(diagnostic(
                "K19",
                "module constant uses an unsupported boolean operator",
                pos.clone(),
            )),
        },
        _ => Err(diagnostic(
            "K19",
            "module constant binary operands are not foldable scalars",
            pos.clone(),
        )),
    }
}

/// Folds one module constant initializer expression to a value (K19).
///
/// The admitted forms are a literal, a unary or binary expression over folded values, another
/// module constant, a vector factory, a value-class construction, and an array literal. `cache`
/// holds the constants already folded and `visiting` holds the ones on the current path.
///
/// # Errors
///
/// Returns a K19 diagnostic for every other initializer, and the diagnostics of `fold_binary`.
fn fold_constant_expr(
    module: &Module,
    globals: &BTreeMap<Symbol, KernelGlobal>,
    cache: &mut BTreeMap<Symbol, FoldedConstant>,
    visiting: &mut BTreeSet<Symbol>,
    expr: &Expr,
) -> Result<FoldedConstant, Diagnostic> {
    validate_call_defaults(module, expr)?;
    let expanded = expanded_call(module, expr);
    let expr = expanded.as_ref().unwrap_or(expr);
    match &expr.kind {
        ExprKind::Int(value) => match expr.ty {
            Type::I32 => i32::try_from(*value)
                .map(FoldedConstant::I32)
                .map_err(|_| constant_overflow("i32", &expr.pos)),
            Type::U32 => u32::try_from(*value)
                .map(FoldedConstant::U32)
                .map_err(|_| constant_overflow("u32", &expr.pos)),
            _ => Err(diagnostic(
                "K19",
                "module constant integer has an unsupported type",
                expr.pos.clone(),
            )),
        },
        ExprKind::Float(value) if expr.ty == Type::F32 => {
            let value = *value as f32;
            if value.is_finite() {
                Ok(FoldedConstant::F32(value))
            } else {
                Err(constant_overflow("f32", &expr.pos))
            }
        }
        ExprKind::Bool(value) => Ok(FoldedConstant::Bool(*value)),
        ExprKind::Global(name, _) => fold_global_constant(module, globals, cache, visiting, name),
        ExprKind::Unary { op, operand } => {
            let operand = fold_constant_expr(module, globals, cache, visiting, operand)?;
            match (op, operand) {
                (UnOp::Neg, FoldedConstant::I32(value)) => value
                    .checked_neg()
                    .map(FoldedConstant::I32)
                    .ok_or_else(|| constant_overflow("i32", &expr.pos)),
                (UnOp::Neg, FoldedConstant::F32(value)) => Ok(FoldedConstant::F32(-value)),
                (UnOp::Not, FoldedConstant::Bool(value)) => Ok(FoldedConstant::Bool(!value)),
                (UnOp::BitNot, FoldedConstant::I32(value)) => Ok(FoldedConstant::I32(!value)),
                (UnOp::BitNot, FoldedConstant::U32(value)) => Ok(FoldedConstant::U32(!value)),
                _ => Err(diagnostic(
                    "K19",
                    "module constant uses an unsupported unary operator",
                    expr.pos.clone(),
                )),
            }
        }
        ExprKind::Binary { op, left, right } => fold_binary(
            *op,
            fold_constant_expr(module, globals, cache, visiting, left)?,
            fold_constant_expr(module, globals, cache, visiting, right)?,
            &expr.pos,
        ),
        ExprKind::Call {
            callee: Callee::Func(name),
            args,
            reference_writes: _,
            box_fill: _,
        } if function_declared_in(module, name, "typegpu-types.ts") => {
            let constructor = mapping::free_function(&crate::base_name(name)).ok_or_else(|| {
                diagnostic(
                    "K19",
                    format!(
                        "module constant calls unsupported function `{}`",
                        name.source_name()
                    ),
                    expr.pos.clone(),
                )
            })?;
            if !constructor.starts_with("vec") {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant calls non-vector factory `{}`",
                        name.source_name()
                    ),
                    expr.pos.clone(),
                ));
            }
            Ok(FoldedConstant::Construct {
                constructor: constructor.to_owned(),
                args: args
                    .iter()
                    .map(|arg| fold_constant_expr(module, globals, cache, visiting, arg))
                    .collect::<Result<Vec<_>, _>>()?,
            })
        }
        ExprKind::New { class, args } => {
            let class = crate::class(module, class.0, "kernel::fold_constant_expr", &expr.pos)?;
            if !class.is_value {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant constructs reference class `{}`",
                        class.name
                    ),
                    expr.pos.clone(),
                ));
            }
            let order = constructor_order(module, class, args.len(), &expr.pos)?;
            Ok(FoldedConstant::Construct {
                constructor: wgsl_type(module, &expr.ty, &expr.pos)?,
                args: constructor_arguments(
                    &args
                        .iter()
                        .map(|arg| fold_constant_expr(module, globals, cache, visiting, arg))
                        .collect::<Result<Vec<_>, _>>()?,
                    &order,
                    &expr.pos,
                )?,
            })
        }
        ExprKind::ArrayLit(args) => Ok(FoldedConstant::Construct {
            constructor: wgsl_type(module, &expr.ty, &expr.pos)?,
            args: args
                .iter()
                .map(|arg| fold_constant_expr(module, globals, cache, visiting, arg))
                .collect::<Result<Vec<_>, _>>()?,
        }),
        _ => Err(diagnostic(
            "K19",
            "module constant initializer is not evaluable",
            expr.pos.clone(),
        )),
    }
}

/// Folds one module constant, named by its declaration symbol, through the cache (K19).
///
/// # Errors
///
/// Returns a K19 diagnostic when the name is a variable rather than a constant, and when its type
/// is outside `constant_type`. A cycle gives a generator diagnostic: subscript rejects a module
/// initializer that reads a declaration after it, so a cycle never reaches a checked program.
fn fold_global_constant(
    module: &Module,
    globals: &BTreeMap<Symbol, KernelGlobal>,
    cache: &mut BTreeMap<Symbol, FoldedConstant>,
    visiting: &mut BTreeSet<Symbol>,
    symbol: &Symbol,
) -> Result<FoldedConstant, Diagnostic> {
    if let Some(value) = cache.get(symbol) {
        return Ok(value.clone());
    }
    let global = globals.get(symbol).ok_or_else(|| {
        generator_diagnostic(
            format!(
                "global `{}` disappeared from typed HIR",
                symbol.source_name()
            ),
            Pos::new("", 1, 1),
        )
    })?;
    let name = &global.name;
    let KernelGlobalKind::Constant(init) = &global.kind else {
        return Err(diagnostic(
            "K19",
            format!("module constant initializer reads variable `{name}`"),
            global.pos.clone(),
        ));
    };
    if !constant_type(module, &global.ty, &global.pos)? {
        return Err(diagnostic(
            "K19",
            format!(
                "module constant `{name}` has unsupported type `{}`",
                type_name(module, &global.ty, &global.pos)?
            ),
            global.pos.clone(),
        ));
    }
    if !visiting.insert(symbol.clone()) {
        return Err(generator_diagnostic(
            format!("module constant cycle includes `{name}`"),
            global.pos.clone(),
        ));
    }
    let value = fold_constant_expr(module, globals, cache, visiting, init);
    visiting.remove(symbol);
    let value = value?;
    cache.insert(symbol.clone(), value.clone());
    Ok(value)
}

/// Emits one constant expression as WGSL text, with no fold (K20).
///
/// A private variable's initializer keeps its expression form, so a named constant stays a name.
/// The parentheses follow the emitted operator, as in a kernel body (K14).
///
/// # Errors
///
/// Returns a K19 diagnostic for an operator or a call outside the constant set, and for a read of
/// a variable.
fn constant_snippet(
    module: &Module,
    globals: &BTreeMap<Symbol, KernelGlobal>,
    expr: &Expr,
) -> Result<Snippet, Diagnostic> {
    validate_call_defaults(module, expr)?;
    let expanded = expanded_call(module, expr);
    let expr = expanded.as_ref().unwrap_or(expr);
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {
            Ok(Snippet::atom(literal(expr)?))
        }
        ExprKind::Global(symbol, _) => {
            let global = globals.get(symbol).ok_or_else(|| {
                generator_diagnostic(
                    format!(
                        "global `{}` disappeared from typed HIR",
                        symbol.source_name()
                    ),
                    expr.pos.clone(),
                )
            })?;
            if !matches!(global.kind, KernelGlobalKind::Constant(_)) {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant initializer reads variable `{}`",
                        global.name
                    ),
                    expr.pos.clone(),
                ));
            }
            Ok(Snippet::atom(mapping::ident(&global.name)))
        }
        ExprKind::Unary { op, operand } => {
            let operand = constant_snippet(module, globals, operand)?;
            let spelling = match op {
                UnOp::Neg => "-",
                UnOp::Not => "!",
                UnOp::BitNot => "~",
                _ => {
                    return Err(diagnostic(
                        "K19",
                        "module constant uses an unsupported unary operator",
                        expr.pos.clone(),
                    ))
                }
            };
            let text = if operand.precedence <= 9 {
                format!("({})", operand.text)
            } else {
                operand.text
            };
            Ok(Snippet::new(format!("{spelling}{text}"), 9))
        }
        ExprKind::Binary { op, left, right } => {
            let spelling = binop(*op).ok_or_else(|| {
                diagnostic(
                    "K19",
                    "module constant uses an unsupported binary operator",
                    expr.pos.clone(),
                )
            })?;
            let left_mixed = mixed_bitwise_chain(*op, left);
            let right_mixed = mixed_bitwise_chain(*op, right);
            let left = constant_snippet(module, globals, left)?;
            let right = constant_snippet(module, globals, right)?;
            let precedence = binary_precedence(*op);
            Ok(Snippet::new(
                format!(
                    "{} {spelling} {}",
                    binary_operand(&left, precedence, false, left_mixed),
                    binary_operand(&right, precedence, true, right_mixed)
                ),
                precedence,
            ))
        }
        ExprKind::Call {
            callee: Callee::Func(name),
            args,
            reference_writes: _,
            box_fill: _,
        } if function_declared_in(module, name, "typegpu-types.ts") => {
            let Some(factory) = mapping::free_function(&crate::base_name(name)) else {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant calls unsupported function `{}`",
                        name.source_name()
                    ),
                    expr.pos.clone(),
                ));
            };
            if !factory.starts_with("vec") {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant calls non-vector factory `{}`",
                        name.source_name()
                    ),
                    expr.pos.clone(),
                ));
            }
            let args = args
                .iter()
                .map(|arg| constant_snippet(module, globals, arg).map(|value| value.text))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Snippet::atom(format!("{factory}({})", args.join(", "))))
        }
        ExprKind::New { class, args } => {
            let class = crate::class(module, class.0, "kernel::constant_snippet", &expr.pos)?;
            if !class.is_value {
                return Err(diagnostic(
                    "K19",
                    format!(
                        "module constant constructs reference class `{}`",
                        class.name
                    ),
                    expr.pos.clone(),
                ));
            }
            let order = constructor_order(module, class, args.len(), &expr.pos)?;
            let constructor = wgsl_type(module, &expr.ty, &expr.pos)?;
            let args = args
                .iter()
                .map(|arg| constant_snippet(module, globals, arg).map(|value| value.text))
                .collect::<Result<Vec<_>, _>>()?;
            let args = constructor_arguments(&args, &order, &expr.pos)?;
            Ok(Snippet::atom(format!("{constructor}({})", args.join(", "))))
        }
        _ => Err(diagnostic(
            "K19",
            "module constant initializer is not evaluable",
            expr.pos.clone(),
        )),
    }
}

/// Emits the module constant, private, and workgroup declarations, in declaration order (K14).
///
/// The text ends with one blank line when it holds a declaration, and is empty otherwise.
///
/// # Errors
///
/// A constant type or an initializer outside the fold gives a K19 diagnostic. A private
/// initializer that does not evaluate gives a K20 diagnostic, as does a zero-length workgroup
/// array. An atomic in the private address space gives a K21 diagnostic.
fn emit_kernel_globals(module: &Module, globals: &[KernelGlobal]) -> Result<String, Diagnostic> {
    let by_symbol = globals
        .iter()
        .map(|global| (global.symbol.clone(), global.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut folded = BTreeMap::new();
    let mut visiting = BTreeSet::new();
    let mut out = String::new();
    for global in globals {
        let name = mapping::ident(&global.name);
        match &global.kind {
            KernelGlobalKind::Constant(_) => {
                if !constant_type(module, &global.ty, &global.pos)? {
                    return Err(diagnostic(
                        "K19",
                        format!(
                            "module constant `{}` has unsupported type `{}`",
                            global.name,
                            type_name(module, &global.ty, &global.pos)?
                        ),
                        global.pos.clone(),
                    ));
                }
                let ty = wgsl_type(module, &global.ty, &global.pos)?;
                let value = fold_global_constant(
                    module,
                    &by_symbol,
                    &mut folded,
                    &mut visiting,
                    &global.symbol,
                )?
                .snippet();
                out.push_str(&format!("const {name}: {ty} = {};\n", value.text));
            }
            KernelGlobalKind::Private(init) => {
                if type_contains_atomic(module, &global.ty, &global.pos)? {
                    return Err(diagnostic(
                        "K21",
                        "an atomic value cannot use private address space",
                        global.pos.clone(),
                    ));
                }
                let ty = wgsl_type(module, &global.ty, &global.pos)?;
                // A private variable's initializer keeps its expression form, so a K19 failure
                // here belongs to the K20 declaration the author wrote.
                let value = constant_snippet(module, &by_symbol, init).map_err(|_| {
                    diagnostic(
                        "K20",
                        format!(
                            "private variable `{}` initializer is not evaluable",
                            global.name
                        ),
                        init.pos.clone(),
                    )
                })?;
                out.push_str(&format!("var<private> {name}: {ty} = {};\n", value.text));
            }
            KernelGlobalKind::WorkgroupVar => {
                let ty = wgsl_type(module, &global.ty, &global.pos)?;
                out.push_str(&format!("var<workgroup> {name}: {ty};\n"));
            }
            KernelGlobalKind::WorkgroupArray(length) => {
                if *length == 0 {
                    return Err(diagnostic(
                        "K20",
                        "workgroup array length is zero",
                        global.pos.clone(),
                    ));
                }
                let ty = wgsl_type(module, &global.ty, &global.pos)?;
                out.push_str(&format!(
                    "var<workgroup> {name}: array<{ty}, {}>;\n",
                    crate::wgsl_u32_literal(length)
                ));
            }
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

/// Returns the barrier name when `expr` calls `workgroupBarrier` or `storageBarrier` (K22).
///
/// The declaring file and the empty argument list both must match, so a program's own function of
/// the same name is not a barrier.
fn barrier_call(module: &Module, expr: &Expr) -> Option<String> {
    let ExprKind::Call {
        callee: Callee::Func(name),
        args,
        reference_writes: _,
        box_fill: _,
    } = &expr.kind
    else {
        return None;
    };
    if !args.is_empty() || !function_declared_in(module, name, "typegpu.ts") {
        return None;
    }
    let base = crate::base_name(name);
    matches!(base.as_str(), "workgroupBarrier" | "storageBarrier").then_some(base)
}

/// Recognizes the library `discard()` call by its declaration (K38).
fn discard_call(module: &Module, expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { callee: Callee::Func(name), .. }
        if crate::base_name(name) == "discard" && function_declared_in(module, name, "typegpu.ts"))
}

/// Recognizes a derivative builtin by its library declaration (K40).
fn derivative_call(module: &Module, expr: &Expr) -> Option<&'static str> {
    let ExprKind::Call {
        callee: Callee::Func(name),
        ..
    } = &expr.kind
    else {
        return None;
    };
    derivative_builtin(module, name)
}

/// Returns the WGSL builtin name for a derivative declared in the library (K40).
fn derivative_builtin(module: &Module, symbol: &Symbol) -> Option<&'static str> {
    let builtin = match crate::base_name(symbol).as_str() {
        "dpdx" => "dpdx",
        "dpdxCoarse" => "dpdxCoarse",
        "dpdxFine" => "dpdxFine",
        "dpdy" => "dpdy",
        "dpdyCoarse" => "dpdyCoarse",
        "dpdyFine" => "dpdyFine",
        "fwidth" => "fwidth",
        "fwidthCoarse" => "fwidthCoarse",
        "fwidthFine" => "fwidthFine",
        _ => return None,
    };
    function_declared_in(module, symbol, "typegpu.ts").then_some(builtin)
}

fn discard_value_error(pos: &Pos) -> Diagnostic {
    diagnostic(
        "K38",
        "`discard()` is legal only as a statement in a body",
        pos.clone(),
    )
}

// K18 permits continue because WGSL targets the enclosing loop through a switch.
/// Reports whether a switch case body ends with `break`, `continue`, or `return` (K18).
fn case_terminates(body: &[Stmt]) -> bool {
    match body.last() {
        Some(Stmt::Break(_) | Stmt::Continue(_) | Stmt::Return { .. }) => true,
        Some(Stmt::Block(body) | Stmt::Using { body, .. }) => case_terminates(body),
        _ => false,
    }
}

/// Rejects a statement outside the kernel statement set, before emission (K7).
///
/// # Errors
///
/// Returns a K7 diagnostic for a `for...of` over anything but a `FixedArray`. The emitter rejects
/// the remaining statements as it writes them.
fn validate_statement_subset(statements: &[Stmt]) -> Result<(), Diagnostic> {
    for statement in statements {
        match statement {
            Stmt::ForOf { kind, pos, .. } if *kind != ForOfKind::FixedArrayValues => {
                return Err(diagnostic(
                    "K7",
                    "statement is outside the current kernel subset",
                    pos.clone(),
                ));
            }
            Stmt::GeneratorForOf { pos, .. } => {
                return Err(diagnostic(
                    "K7",
                    "statement is outside the current kernel subset",
                    pos.clone(),
                ));
            }
            Stmt::If { then, els, .. } => {
                validate_statement_subset(then)?;
                if let Some(els) = els {
                    validate_statement_subset(els)?;
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForOf { body, .. } => {
                validate_statement_subset(body)?;
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    validate_statement_subset(&case.body)?;
                }
            }
            Stmt::Block(body) => validate_statement_subset(body)?,
            Stmt::Using {
                body, finalizer, ..
            } => {
                for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                    validate_statement_subset(body)?;
                }
            }
            Stmt::Throw { pos, .. } => {
                return Err(diagnostic("K7", "`throw` statement in kernel", pos.clone()));
            }
            Stmt::Try { pos, .. } => {
                return Err(diagnostic("K7", "`try` statement in kernel", pos.clone()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// One binding as the emitter needs it: the emitted name, the kind, and the item type.
#[derive(Debug, Clone)]
struct BindingRef {
    /// The mangled WGSL variable name (K14).
    name: String,
    /// The address space and the resource kind, which decides the legal methods.
    kind: BindingKind,
    /// The wrapper's item type `T`.
    item_ty: Type,
}

fn binding_parameter_kind(module: &Module, ty: &Type) -> Option<BindingKind> {
    let class = library_class(module, ty)?;
    match class.name.as_str() {
        name if name.starts_with("Storage<") => Some(BindingKind::Storage),
        name if name.starts_with("Uniform<") => Some(BindingKind::Uniform),
        name if name.starts_with("MutStorage<") => Some(BindingKind::MutStorage),
        name => sampled_binding_kind(name),
    }
}

/// Bindings in scope as layout fields in an entry or parameters in a helper.
#[derive(Default)]
struct BindingScope {
    layouts: BTreeMap<String, (usize, Type)>,
    fields: BTreeMap<(usize, String), BindingRef>,
    parameters: BTreeMap<String, (Type, BindingRef)>,
}

impl BindingScope {
    fn entry(layouts: &[crate::pipeline::Layout], kernel: &Function, names: &ModuleNames) -> Self {
        let mut scope = Self::default();
        for (group, layout) in layouts.iter().enumerate() {
            if let Some(param) = kernel.params.get(group) {
                scope
                    .layouts
                    .insert(param.name.clone(), (group, param.ty.clone()));
            }
            for binding in &layout.bindings {
                scope.fields.insert(
                    (group, binding.name.clone()),
                    BindingRef {
                        name: names.binding_name(layout.group, binding),
                        kind: binding.kind,
                        item_ty: binding.item_ty.clone(),
                    },
                );
            }
        }
        scope
    }

    fn helper(module: &Module, helper: &Function, bindings: &[BindingRef]) -> Self {
        let parameters = helper
            .params
            .iter()
            .filter(|param| binding_parameter_kind(module, &param.ty).is_some())
            .zip(bindings)
            .map(|(param, binding)| (param.name.clone(), (param.ty.clone(), binding.clone())))
            .collect();
        Self {
            parameters,
            ..Self::default()
        }
    }

    fn resolve(&self, expr: &Expr) -> Option<&BindingRef> {
        match &expr.kind {
            ExprKind::Local(name, ty, _) => self
                .parameters
                .get(name)
                .filter(|(parameter_ty, _)| parameter_ty == ty)
                .map(|(_, binding)| binding),
            ExprKind::Field { obj, name } => {
                let ExprKind::Local(param, ..) = &obj.kind else {
                    return None;
                };
                let (group, ty) = self.layouts.get(param)?;
                if obj.ty != *ty {
                    return None;
                }
                self.fields.get(&(*group, name.clone()))
            }
            _ => None,
        }
    }

    fn call_bindings<'a>(
        &self,
        module: &Module,
        helper: &Function,
        args: &'a [Expr],
    ) -> Result<Vec<(&'a Expr, BindingRef)>, Diagnostic> {
        let mut bindings = Vec::new();
        for (param, arg) in helper.params.iter().zip(args) {
            let Some(kind) = binding_parameter_kind(module, &param.ty) else {
                continue;
            };
            let binding = self
                .resolve(arg)
                .filter(|binding| binding.kind == kind && arg.ty == param.ty);
            let Some(binding) = binding else {
                return Err(diagnostic(
                    "K37",
                    format!(
                        "argument for binding parameter `{}` of `{}` must name an entry layout field or helper binding parameter",
                        param.name, helper.name
                    ),
                    arg.pos.clone(),
                ));
            };
            bindings.push((arg, binding.clone()));
        }
        Ok(bindings)
    }
}

/// Collects the local names that the statements declare, in declaration order.
///
/// A block-scoped local and a `for` variable both count, because WGSL and subscript scope them
/// differently and the emitted names must stay distinct (K14).
fn local_declarations(statements: &[Stmt], out: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Stmt::Let { name, .. } => out.push(name.clone()),
            Stmt::If { then, els, .. } => {
                local_declarations(then, out);
                if let Some(els) = els {
                    local_declarations(els, out);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } => {
                local_declarations(body, out);
            }
            Stmt::ForOf { name, body, .. } | Stmt::GeneratorForOf { name, body, .. } => {
                out.push(name.clone());
                local_declarations(body, out);
            }
            Stmt::For {
                init, step, body, ..
            } => {
                if let Some(init) = init {
                    if let Stmt::Let { name, .. } = init.as_ref() {
                        out.push(name.clone());
                    }
                }
                local_declarations(body, out);
                local_declarations(step, out);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    local_declarations(&case.body, out);
                }
            }
            Stmt::Block(body) => local_declarations(body, out),
            Stmt::Using {
                body, finalizer, ..
            } => {
                for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                    local_declarations(body, out);
                }
            }
            Stmt::Try {
                body,
                binding,
                handler,
                ..
            } => {
                local_declarations(body, out);
                if let Some((name, _)) = binding {
                    out.push(name.clone());
                }
                local_declarations(handler, out);
            }
            _ => {}
        }
    }
}

/// Maps each parameter and local of one function to the name the emitter writes (K14).
///
/// `module_names` is the module-scope name set, fixed before any body is emitted. A local whose
/// mangled name is in that set, or that another local already took, gains a `_` until it is free.
/// A binding read therefore never resolves to a local.
fn local_names(function: &Function, module_names: &BTreeSet<String>) -> BTreeMap<String, String> {
    let mut originals = function
        .params
        .iter()
        .map(|param| param.name.clone())
        .collect::<Vec<_>>();
    local_declarations(&function.body, &mut originals);
    let mut used = module_names.clone();
    let mut names = BTreeMap::new();
    for original in originals {
        if names.contains_key(&original) {
            continue;
        }
        let mut emitted = mapping::ident(&original);
        while used.contains(&emitted) {
            emitted.push('_');
        }
        used.insert(emitted.clone());
        names.insert(original, emitted);
    }
    names
}

/// Names shared by the declarations and call sites of one WGSL module.
#[derive(Default)]
struct ModuleNames<'a> {
    /// WGSL identifiers that a parameter or local must avoid.
    reserved: BTreeSet<String>,
    /// Generated names for fields that several groups share.
    binding_aliases: BTreeMap<(u32, u32), String>,
    /// Names and source position of the module's explicit WGSL declarations.
    raw_declarations: Option<&'a crate::shell::Declarations>,
    /// Each reached function's name before WGSL identifier mapping.
    functions: BTreeMap<Symbol, String>,
    /// The bindings in parameter order for each emitted helper name.
    specializations: HelperSpecializations,
}

impl ModuleNames<'_> {
    fn binding_name(&self, group: u32, binding: &crate::pipeline::Binding) -> String {
        self.binding_aliases
            .get(&(group, binding.index))
            .cloned()
            .unwrap_or_else(|| mapping::ident(&binding.name))
    }

    /// Returns the selected helper name for a declaration or call site.
    fn function_name(&self, symbol: &Symbol) -> String {
        self.functions
            .get(symbol)
            .cloned()
            .unwrap_or_else(|| helper_name(symbol))
    }

    fn specialized_name<'b>(
        &self,
        symbol: &Symbol,
        bindings: impl Iterator<Item = &'b BindingRef>,
    ) -> String {
        let mut name = mapping::ident(&self.function_name(symbol));
        for binding in bindings {
            name.push('_');
            name.push_str(&binding.name);
        }
        name
    }
}

/// Selects the WGSL names of the functions in one pipeline.
/// Ordinary helpers with the same name in separate application modules get their module keys as suffixes.
fn module_function_names(
    module: &Module,
    helpers: &[Symbol],
    entries: &[&Symbol],
    shells: &crate::shell::ShellProgram,
    kernel_symbols: &BTreeSet<&Symbol>,
    globals: &[KernelGlobal],
) -> Result<BTreeMap<Symbol, String>, Diagnostic> {
    let mut groups = BTreeMap::<String, Vec<&Symbol>>::new();
    for symbol in helpers.iter().chain(entries.iter().copied()) {
        groups.entry(helper_name(symbol)).or_default().push(symbol);
    }
    let mut names = BTreeMap::new();
    for (name, group) in groups {
        if group.len() > 1 && !globals.iter().any(|global| global.name == name) {
            let modules: Option<Vec<_>> = group
                .iter()
                .map(|symbol| {
                    let helper = crate::pipeline::function(module, symbol)?;
                    let key = subscript_compiler::module_key(&helper.pos.file);
                    (symbol.source_name() == name
                        && !kernel_symbols.contains(*symbol)
                        && helper.pos.file != module.entry_pos.file
                        && registered_library(module, &helper.pos.file).is_none()
                        && !crate::shell::function_is_shell(shells, symbol))
                    .then_some(key)
                })
                .collect();
            if let Some(keys) = modules {
                for (symbol, key) in group.into_iter().zip(keys) {
                    let alias = format!("{name}_{key}");
                    if let Some(raw) = &shells.declarations {
                        if raw.names.contains(&mapping::ident(&alias)) {
                            return Err(alias_collision(&name, &key, &raw.pos));
                        }
                    }
                    names.insert(symbol.clone(), alias);
                }
                continue;
            }
        }
        for symbol in group {
            names.insert(symbol.clone(), name.clone());
        }
    }
    Ok(names)
}

/// Reports the source helper and both module keys for an alias collision.
fn alias_collision(name: &str, key: &str, other: &Pos) -> Diagnostic {
    let other_key = subscript_compiler::module_key(&other.file);
    diagnostic("K14", format!("helper `{name}` in module `{key}` collides with a WGSL declaration from module `{other_key}`"), other.clone())
}

/// Emits the WGSL of one function body, entry point or helper.
struct Emitter<'a> {
    names: &'a ModuleNames<'a>,
    module: &'a Module,
    /// The layout class names, which a kernel local must never take (PI6).
    layout_symbols: BTreeSet<Symbol>,
    /// The invocation parameter name, whose field reads are builtins (PI4, RN3).
    invocation_param: String,
    /// The entry point kind, which decides the legal builtins and the legal texture methods.
    invocation_kind: InvocationKind,
    bindings: BindingScope,
    /// Every module-level declaration the call graph reads, by name.
    globals: BTreeMap<Symbol, KernelGlobal>,
    /// The emitted name of each parameter and local (K14).
    local_names: BTreeMap<String, String>,
    /// Parameter roots of assignments in this body, in source names.
    written_parameters: BTreeSet<String>,
    /// The value-method receiver name, distinct from module and local names (K14, K33).
    receiver_name: Option<String>,
    /// The builtins the body reads. The entry point declares these parameters and no other (PI4).
    used_builtins: BTreeSet<String>,
    /// The output fields to copy if the result class also has input attributes.
    color_result_fields: Option<&'a [String]>,
    color_result_index: usize,
    /// The counter behind each lowered conditional's placeholder name (K9).
    conditional_index: u32,
    operand_index: usize,
    logic_index: usize,
    /// Local effects in lexical declaration order.
    local_effects: Vec<(String, Effect)>,
    /// The enclosing loop count, which `break` and `continue` need (K18).
    loop_depth: u32,
    /// The enclosing switch count, which `break` needs (K18).
    switch_depth: u32,
    /// Whether this body is a helper, where a barrier is illegal (K22).
    in_helper: bool,
}

/// The entry point kind that a body belongs to. A helper belongs to none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InvocationKind {
    None,
    Compute,
    Vertex,
    Fragment,
}

impl<'a> Emitter<'a> {
    /// Builds the emitter of one entry point.
    ///
    /// `invocation_index` is the invocation parameter's position, which follows the layouts and,
    /// for a vertex kernel, the vertex and instance values (PI2, RN2). `module_names` fixes the
    /// module-scope names before any body is emitted (K14).
    ///
    /// The emitter retains every layout and maps only the parameters that the entry declares.
    fn entry(
        module: &'a Module,
        layouts: &'a [crate::pipeline::Layout],
        kernel: &Function,
        invocation_index: usize,
        invocation_kind: InvocationKind,
        globals: &[KernelGlobal],
        module_names: &'a ModuleNames<'a>,
    ) -> Self {
        let local_names = local_names(kernel, &module_names.reserved);

        Self {
            names: module_names,
            module,
            layout_symbols: layouts.iter().map(|layout| layout.symbol.clone()).collect(),
            invocation_param: kernel
                .params
                .get(invocation_index)
                .map(|param| param.name.clone())
                .unwrap_or_default(),
            invocation_kind,
            bindings: BindingScope::entry(layouts, kernel, module_names),
            globals: globals
                .iter()
                .map(|global| (global.symbol.clone(), global.clone()))
                .collect(),
            local_names,
            written_parameters: BTreeSet::new(),
            receiver_name: None,
            used_builtins: BTreeSet::new(),
            color_result_fields: None,
            color_result_index: 0,
            conditional_index: 0,
            operand_index: 0,
            logic_index: 0,
            local_effects: Vec::new(),
            loop_depth: 0,
            switch_depth: 0,
            in_helper: false,
        }
    }

    /// Builds the emitter of one helper body.
    ///
    /// A helper reads the module declarations and the bindings supplied by its caller.
    fn helper(
        module: &'a Module,
        helper: &Function,
        globals: &[KernelGlobal],
        module_names: &'a ModuleNames<'a>,
        bindings: &[BindingRef],
    ) -> Self {
        let mut reserved = module_names.reserved.clone();
        let receiver_name = receiver_class(module, helper).map(|_| {
            let mut name = mapping::ident("self");
            while !reserved.insert(name.clone()) {
                name.push('_');
            }
            name
        });
        Self {
            names: module_names,
            module,
            layout_symbols: BTreeSet::new(),
            invocation_param: String::new(),
            invocation_kind: InvocationKind::None,
            bindings: BindingScope::helper(module, helper, bindings),
            globals: globals
                .iter()
                .map(|global| (global.symbol.clone(), global.clone()))
                .collect(),
            local_names: local_names(helper, &reserved),
            written_parameters: BTreeSet::new(),
            receiver_name,
            used_builtins: BTreeSet::new(),
            color_result_fields: None,
            color_result_index: 0,
            conditional_index: 0,
            operand_index: 0,
            logic_index: 0,
            local_effects: Vec::new(),
            loop_depth: 0,
            switch_depth: 0,
            in_helper: true,
        }
    }

    /// Emits the body and declares a local copy for each parameter that the body writes (K8).
    ///
    /// # Errors
    ///
    /// Returns diagnostics from the parameter types and the body.
    fn parameters_and_body<'p>(
        &mut self,
        function: &Function,
        parameters: impl Iterator<Item = &'p Param>,
    ) -> Result<(Vec<String>, String), Diagnostic> {
        let mut body = String::new();
        self.statements(&function.body, 1, &mut body)?;
        let mut declarations = Vec::new();
        let mut copies = String::new();
        let mut inputs = BTreeSet::new();
        for param in parameters {
            if self.bindings.parameters.contains_key(&param.name) {
                continue;
            }
            let local = self.local_name(&param.name);
            let ty = wgsl_type(self.module, &param.ty, &param.pos)?;
            let name = if self.written_parameters.contains(&param.name) {
                let mut name = format!("_g_parameter_{local}");
                while self.names.reserved.contains(&name)
                    || self.local_names.values().any(|local| local == &name)
                    || inputs.contains(&name)
                {
                    name.push('_');
                }
                inputs.insert(name.clone());
                Self::line(&mut copies, 1, &format!("var {local} = {name};"));
                name
            } else {
                local
            };
            declarations.push(format!("{name}: {ty}"));
        }
        if !copies.is_empty() {
            copies.push_str(&body);
            body = copies;
        }
        Ok((declarations, body))
    }

    /// Emits the WGSL function for a helper.
    ///
    /// # Errors
    ///
    /// Returns diagnostics from the return type, the parameter types, and the body.
    fn emit_helper(
        &mut self,
        helper: &Function,
        name: &str,
        out: &mut String,
    ) -> Result<(), Diagnostic> {
        let result = if helper.ret == Type::Void {
            String::new()
        } else {
            format!(" -> {}", wgsl_type(self.module, &helper.ret, &helper.pos)?)
        };
        let (mut params, body) = self.parameters_and_body(helper, helper.params.iter())?;
        if let Some(receiver) = self.receiver_parameter(helper) {
            params.insert(0, receiver);
        }
        out.push_str(&format!("fn {name}({}){result} {{\n", params.join(", ")));
        out.push_str(&body);
        out.push_str("}\n\n");
        Ok(())
    }

    /// Returns the first parameter of a value-method helper (K33).
    fn receiver_parameter(&self, helper: &Function) -> Option<String> {
        let class = receiver_class(self.module, helper)?;
        Some(format!(
            "{}: {}",
            self.receiver_name.as_ref()?,
            mapping::ident(&crate::struct_name(self.module, class))
        ))
    }

    /// Returns the emitted name of one local or parameter (K14).
    fn local_name(&self, name: &str) -> String {
        self.local_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| mapping::ident(name))
    }

    /// Returns the binding that a layout field or binding parameter names.
    fn binding_ref(&self, expr: &Expr) -> Option<BindingRef> {
        self.bindings.resolve(expr).cloned()
    }

    /// Returns the binding at the root of a place expression.
    ///
    /// `res.particles[i].value` and `res.particles.get(i)` both give the binding, so a nested place
    /// keeps the address space of the binding it lives in (K21, K22).
    fn binding_root(&self, expr: &Expr) -> Option<BindingRef> {
        if let Some(binding) = self.binding_ref(expr) {
            return Some(binding);
        }
        match &expr.kind {
            ExprKind::Field { obj, .. } | ExprKind::Index { obj, .. } => self.binding_root(obj),
            ExprKind::Call {
                callee: Callee::Method { recv, .. },
                args: _,
                reference_writes: _,
                box_fill: _,
            } => self.binding_root(recv),
            _ => None,
        }
    }

    /// Returns the module-level declaration at the root of a place expression.
    ///
    /// The accessor calls `$` and `get` pass through, because they are the authored access forms
    /// of a private or workgroup variable (K20).
    fn global_root(&self, expr: &Expr) -> Option<KernelGlobal> {
        match &expr.kind {
            ExprKind::Global(name, _) => self.globals.get(name).cloned(),
            ExprKind::Field { obj, .. } | ExprKind::Index { obj, .. } => self.global_root(obj),
            ExprKind::Call {
                callee: Callee::Method { recv, name },
                args,
                reference_writes: _,
                box_fill: _,
            } if (name.source_name() == "$" && args.is_empty())
                || (name.source_name() == "get" && args.len() == 1) =>
            {
                self.global_root(recv)
            }
            _ => None,
        }
    }

    /// Returns the private or workgroup variable that `expr` names directly (K20).
    ///
    /// A module constant gives `None`, because a constant carries no accessor methods.
    fn wrapper_ref(&self, expr: &Expr) -> Option<KernelGlobal> {
        let ExprKind::Global(name, _) = &expr.kind else {
            return None;
        };
        self.globals.get(name).and_then(|global| {
            (!matches!(global.kind, KernelGlobalKind::Constant(_))).then(|| global.clone())
        })
    }

    /// Returns `[<i>u]` for column `c<i>` of a library matrix (K36) and `.<name>` for other fields.
    ///
    /// # Errors
    ///
    /// If the object or field has type `f16`, returns a K4 diagnostic.
    /// If the module lacks the class for a possible matrix column, returns a generator diagnostic.
    fn field_suffix(&self, obj: &Expr, name: &str, field: &Expr) -> Result<String, Diagnostic> {
        if obj.ty == Type::F16 || field.ty == Type::F16 {
            return Err(diagnostic(
                "K4",
                "f16 field access is not admitted in a kernel",
                field.pos.clone(),
            ));
        }
        let column = ["c0", "c1", "c2", "c3"]
            .iter()
            .position(|&column_name| column_name == name);
        if let (Type::Class(id), Some(index)) = (&obj.ty, column) {
            let class = crate::class(self.module, id.0, "kernel::field_suffix", &obj.pos)?;
            if registered_library(self.module, &class.pos.file) == Some("typegpu-types.ts")
                && mapping::MATRICES.contains(&class.name.as_str())
            {
                return Ok(format!("[{}]", crate::wgsl_u32_literal(index)));
            }
        }
        Ok(format!(".{}", mapping::ident(name)))
    }

    fn place(&mut self, expr: &Expr) -> Result<Place, Diagnostic> {
        let root = match &expr.kind {
            ExprKind::Field { .. } if self.binding_ref(expr).is_some() => self.snippet(expr)?.text,
            ExprKind::Field { obj, name } => {
                let suffix = self.field_suffix(obj, name, expr)?;
                let mut place = self.place(obj)?;
                place.push_suffix(&suffix);
                return Ok(place);
            }
            ExprKind::Index { obj, index, .. } => {
                let mut place = self.place(obj)?;
                place.index(self.snippet(index)?);
                return Ok(place);
            }
            ExprKind::Call {
                callee: Callee::Method { recv, name },
                args,
                reference_writes: _,
                box_fill: _,
            } if self.binding_ref(recv).is_some() || self.wrapper_ref(recv).is_some() => {
                match (name.source_name().as_str(), args.as_slice()) {
                    ("$", []) => return self.place(recv),
                    ("get", [arg]) => {
                        let mut place = self.place(recv)?;
                        place.index(self.snippet(arg)?);
                        return Ok(place);
                    }
                    _ => {
                        return Err(diagnostic(
                            "K9",
                            "invalid assignment target",
                            expr.pos.clone(),
                        ))
                    }
                }
            }
            ExprKind::Local(..) | ExprKind::Global(..) => self.snippet(expr)?.text,
            _ => {
                return Err(diagnostic(
                    "K9",
                    "invalid assignment target",
                    expr.pos.clone(),
                ))
            }
        };
        Ok(Place {
            root,
            ..Place::default()
        })
    }

    /// Capture the indices that must precede the next prelude. Keep the destination writable.
    fn place_text(&mut self, mut place: Place, following: Effect) -> Snippet {
        let eval = self.order(&mut place.indices, OperandOrder::Source, following);
        let mut text = place.root;
        for (index, suffix) in place.indices.into_iter().zip(place.suffixes) {
            text.push_str(&format!("[{}]{suffix}", index.text));
        }
        eval.expression(text, 10)
    }

    /// Returns the emitted place of an atomic method receiver, which the builtin takes by pointer.
    ///
    /// # Errors
    ///
    /// Returns a K21 diagnostic when the receiver sits behind a uniform or read-only storage
    /// binding. A receiver that is neither a storage place nor a workgroup place gives the same
    /// diagnostic, because an atomic on a local has no address to take.
    fn atomic_place(&mut self, recv: &Expr) -> Result<Place, Diagnostic> {
        let binding = self.binding_root(recv);
        if binding
            .as_ref()
            .is_some_and(|binding| binding.kind != BindingKind::MutStorage)
        {
            return Err(diagnostic(
                "K21",
                "atomic method receiver is behind a uniform or read-only storage binding",
                recv.pos.clone(),
            ));
        }
        let storage = binding.is_some();
        let workgroup = self.global_root(recv).is_some_and(|global| {
            matches!(
                global.kind,
                KernelGlobalKind::WorkgroupVar | KernelGlobalKind::WorkgroupArray(_)
            )
        });
        if !storage && !workgroup {
            return Err(diagnostic(
                "K21",
                "atomic method receiver is not a storage or workgroup place",
                recv.pos.clone(),
            ));
        }
        self.place(recv)
    }

    /// Combine the parts in source order.
    /// A capture also moves ahead of every earlier text that remains inline.
    fn order(
        &mut self,
        parts: &mut [Snippet],
        order: OperandOrder,
        mut following: Effect,
    ) -> Evaluation {
        let mut capture = Vec::with_capacity(parts.len());
        for (index, part) in parts.iter().enumerate().rev() {
            let effect = part.eval.inline;
            let store = effect.conflicts(following) || order.crosses(index, parts, effect);
            if store {
                following = following.max(part.eval.inline);
            }
            capture.push(store);
            following = following.max(part.eval.before);
        }
        let mut eval = Evaluation::default();
        // If the field order needs no operand capture, give each nonliteral argument a constructor name.
        let constructor_args = match order {
            OperandOrder::Fields { args, .. } if !capture.contains(&true) => args,
            _ => &[],
        };
        for (index, (part, store)) in parts.iter_mut().zip(capture.into_iter().rev()).enumerate() {
            eval.prelude.append(&mut part.eval.prelude);
            eval.before = eval.before.max(part.eval.before);
            let name = if store {
                let name = format!("_g_operand_{}", self.operand_index);
                self.operand_index += 1;
                Some(name)
            } else if constructor_args.get(index).is_some_and(|arg| {
                !matches!(
                    arg.kind,
                    ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_)
                )
            }) {
                let name = format!("_g_constructor_{}", self.conditional_index);
                self.conditional_index += 1;
                Some(name)
            } else {
                None
            };
            if let Some(name) = name {
                eval.prelude
                    .push((0, format!("let {name} = {};", part.text)));
                eval.before = eval.before.max(part.eval.inline);
                *part = Snippet::atom(name);
            } else {
                eval.inline = eval.inline.max(part.eval.inline);
            }
        }
        eval
    }

    fn snippets(&mut self, args: &[Expr]) -> Result<Vec<Snippet>, Diagnostic> {
        args.iter().map(|arg| self.snippet(arg)).collect()
    }

    fn arguments<'b>(
        &mut self,
        args: impl IntoIterator<Item = &'b Expr>,
    ) -> Result<(Vec<String>, Evaluation), Diagnostic> {
        let mut parts = args
            .into_iter()
            .map(|arg| self.snippet(arg))
            .collect::<Result<Vec<_>, _>>()?;
        let eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
        Ok((parts.into_iter().map(|arg| arg.text).collect(), eval))
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: Snippet,
        right: Snippet,
        mixed: [bool; 2],
        spelling: &str,
    ) -> Snippet {
        if matches!(op, BinOp::And | BinOp::Or) && !right.eval.prelude.is_empty() {
            let name = format!("_g_logic_{}", self.logic_index);
            self.logic_index += 1;
            let mut prelude = left.eval.prelude;
            prelude.push((0, format!("var {name}: bool = {};", left.text)));
            let negation = if op == BinOp::Or { "!" } else { "" };
            prelude.push((0, format!("if ({negation}{name}) {{")));
            prelude.extend(
                right
                    .eval
                    .prelude
                    .into_iter()
                    .map(|(indent, text)| (indent + 1, text)),
            );
            prelude.push((1, format!("{name} = {};", right.text)));
            prelude.push((0, "}".to_owned()));
            let before = left
                .eval
                .before
                .max(left.eval.inline)
                .max(right.eval.before)
                .max(right.eval.inline);
            return Evaluation {
                prelude,
                before,
                inline: Effect::Pure,
            }
            .expression(name, 10);
        }
        let mut parts = [left, right];
        let eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
        let [left, right] = parts;
        let precedence = binary_precedence(op);
        let text = format!(
            "{} {spelling} {}",
            binary_operand(&left, precedence, false, mixed[0]),
            binary_operand(&right, precedence, true, mixed[1])
        );
        eval.expression(text, precedence)
    }

    /// Emits the argument of a `Math.fround` call, which lowers to the argument alone (K11).
    ///
    /// The checker types a JavaScript `Math` argument as `f64`, so this walk spells the literals
    /// and the operators as `f32`. `f64` stays outside the kernel value types (K5).
    ///
    /// # Errors
    ///
    /// Returns a K11 diagnostic for an operator outside K11, and the diagnostics of `snippet`.
    fn fround_argument(&mut self, expr: &Expr) -> Result<Snippet, Diagnostic> {
        match (&expr.kind, &expr.ty) {
            (ExprKind::Cast(value), Type::F64) if value.ty == Type::F32 => self.snippet(value),
            (ExprKind::Float(value), Type::F64) => {
                reject_non_finite(expr)?;
                Ok(Snippet::atom(f32_literal(*value)))
            }
            (ExprKind::Binary { op, left, right }, Type::F64) => {
                let Some(spelling) = binop(*op) else {
                    return Err(diagnostic(
                        "K11",
                        "Math.fround argument uses an operator outside K11",
                        expr.pos.clone(),
                    ));
                };
                let left_mixed = mixed_bitwise_chain(*op, left);
                let right_mixed = mixed_bitwise_chain(*op, right);
                let left = self.fround_argument(left)?;
                let right = self.fround_argument(right)?;
                Ok(self.binary(*op, left, right, [left_mixed, right_mixed], spelling))
            }
            _ => self.snippet(expr),
        }
    }

    /// Emits an f32 argument or a nested scalar builtin (K11).
    fn math_argument(&mut self, expr: &Expr) -> Result<Snippet, Diagnostic> {
        match (&expr.kind, &expr.ty) {
            (ExprKind::Cast(value), Type::F64) if value.ty == Type::F32 => self.snippet(value),
            (ExprKind::Float(value), Type::F64) if value.is_finite() => {
                Ok(Snippet::atom(f32_literal(*value)))
            }
            (
                ExprKind::Call {
                    callee: Callee::Math(function),
                    args,
                    reference_writes: _,
                    box_fill: _,
                },
                _,
            ) if mapping::math(*function).is_some() => {
                self.call(expr, &Callee::Math(*function), args)
            }
            _ => self.snippet(expr),
        }
    }

    /// Emits one expression as a WGSL snippet (K9).
    ///
    /// The caller emits the prelude at the source position of the expression.
    ///
    /// # Errors
    ///
    /// An expression outside the set gives a K9 diagnostic. A string and a reference class give a
    /// K5 diagnostic. A cast outside `f32`, `i32`, and `u32` gives a K12 diagnostic. An assignment,
    /// an increment, or a decrement gives a K7 diagnostic, because it is legal only in statement
    /// position ([`Self::statement_snippet`]).
    fn snippet(&mut self, expr: &Expr) -> Result<Snippet, Diagnostic> {
        let expanded = expanded_call(self.module, expr);
        let expr = expanded.as_ref().unwrap_or(expr);
        let mut part = self.expression(expr)?;
        part.eval.inline = part.eval.inline.max(self.direct_effect(expr)?);
        Ok(part)
    }

    /// The children contribute their own effects through their snippets.
    fn direct_effect(&self, expr: &Expr) -> Result<Effect, Diagnostic> {
        Ok(match &expr.kind {
            ExprKind::Assign { .. } => Effect::Write,
            ExprKind::Local(name, ..) => match self.bindings.resolve(expr) {
                Some(binding) => match binding.kind {
                    BindingKind::Sampler | BindingKind::ComparisonSampler => Effect::Pure,
                    _ => Effect::Read,
                },
                None => self
                    .local_effects
                    .iter()
                    .rev()
                    .find(|(local, _)| local == name)
                    .map(|(_, effect)| *effect)
                    .unwrap_or_default(),
            },
            ExprKind::Global(..) if self.wrapper_ref(expr).is_some() => Effect::Read,
            ExprKind::Field { .. }
                if self.binding_ref(expr).is_some_and(|binding| {
                    matches!(
                        binding.kind,
                        BindingKind::Uniform
                            | BindingKind::Storage
                            | BindingKind::MutStorage
                            | BindingKind::Guard
                    )
                }) =>
            {
                Effect::Read
            }
            ExprKind::Call {
                callee: Callee::Func(symbol),
                args: _,
                reference_writes: _,
                box_fill: _,
            } => {
                if function_declared_in(self.module, symbol, "typegpu-types.ts")
                    && mapping::free_function(&crate::base_name(symbol)).is_some()
                {
                    Effect::Pure
                } else {
                    Effect::Write
                }
            }
            ExprKind::Call {
                callee: Callee::Method { recv, name },
                args: _,
                reference_writes: _,
                box_fill: _,
            } => {
                let name = name.source_name();
                if self.wrapper_ref(recv).is_some() || self.binding_ref(recv).is_some() {
                    if matches!(name.as_str(), "$=" | "set" | "store") {
                        Effect::Write
                    } else {
                        Effect::Read
                    }
                } else if atomic_scalar(self.module, &recv.ty, &expr.pos)?.is_some() {
                    if name == "load" {
                        Effect::Read
                    } else {
                        Effect::Write
                    }
                } else if matches!(&recv.ty, Type::Class(id) if self.module.classes.get(id.0).is_some_and(|class| registered_library(self.module, &class.pos.file) == Some("typegpu-types.ts")))
                {
                    Effect::Pure
                } else {
                    Effect::Write
                }
            }
            _ => Effect::Pure,
        })
    }

    fn expression(&mut self, expr: &Expr) -> Result<Snippet, Diagnostic> {
        reject_non_finite(expr)?;
        if let ExprKind::Cast(value) = &expr.kind {
            reject_non_finite(value)?;
            if let ExprKind::Call {
                callee: callee @ Callee::Math(function),
                args,
                ..
            } = &value.kind
            {
                // Check unsupported members before K12. Emit supported calls directly for f32.
                if mapping::math(*function).is_none() || expr.ty == Type::F32 {
                    return self.call(value, callee, args);
                }
            }
            if expr.ty == Type::F32 && value.ty == Type::F64 {
                if let ExprKind::Cast(operand) = &value.kind {
                    if operand.ty == Type::F32 {
                        return self.snippet(operand);
                    }
                }
            }
            if matches!(value.ty, Type::Enum(_)) && !matches!(expr.ty, Type::U32 | Type::I32) {
                return Err(diagnostic(
                    "K12",
                    "enum casts require i32 or u32",
                    expr.pos.clone(),
                ));
            }
            if !matches!(expr.ty, Type::F32 | Type::I32 | Type::U32)
                || !matches!(value.ty, Type::F32 | Type::I32 | Type::U32 | Type::Enum(_))
            {
                return Err(diagnostic(
                    "K12",
                    "cast is not among f32, i32, and u32",
                    expr.pos.clone(),
                ));
            }
        }
        let ty = if matches!(
            expr.kind,
            ExprKind::Cast(_) | ExprKind::New { .. } | ExprKind::Cond { .. }
        ) {
            wgsl_type(self.module, &expr.ty, &expr.pos)?
        } else {
            String::new()
        };
        let local = |text: String, _ty: String| Snippet::atom(text);
        match &expr.kind {
            ExprKind::EnumMember { id, value, .. } => {
                let ty = enum_type(self.module, *id, &expr.pos)?;
                let text = if ty == "u32" {
                    format!("{value}u")
                } else if *value == i64::from(i32::MIN) {
                    "(-2147483647i - 1i)".to_owned()
                } else {
                    format!("{value}i")
                };
                Ok(Snippet::atom(text))
            }
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {
                Ok(local(literal(expr)?, ty))
            }
            ExprKind::Str(_) => Err(diagnostic(
                "K5",
                "string local or expression in kernel",
                expr.pos.clone(),
            )),
            ExprKind::AbsenceTest { .. } => Err(diagnostic(
                "K5",
                "string local or expression in kernel",
                expr.pos.clone(),
            )),
            ExprKind::This => {
                let name = self.receiver_name.as_ref().ok_or_else(|| {
                    generator_diagnostic("method receiver has no WGSL parameter", expr.pos.clone())
                })?;
                Ok(Snippet::atom(name.clone()))
            }
            ExprKind::Local(name, _, _) => Ok(Snippet::atom(
                self.bindings
                    .resolve(expr)
                    .map_or_else(|| self.local_name(name), |binding| binding.name.clone()),
            )),
            ExprKind::Global(symbol, _) => {
                let Some(global) = self.globals.get(symbol) else {
                    return Err(generator_diagnostic(
                        format!(
                            "global `{}` has no kernel declaration",
                            symbol.source_name()
                        ),
                        expr.pos.clone(),
                    ));
                };
                Ok(Snippet::atom(mapping::ident(&global.name)))
            }
            ExprKind::Unary { op, operand } => {
                let value = self.snippet(operand)?;
                let spelling = match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                    UnOp::BitNot => "~",
                    _ => {
                        return Err(diagnostic(
                            "K9",
                            "unary operator is outside K9",
                            expr.pos.clone(),
                        ))
                    }
                };
                let text = if value.precedence <= 9 {
                    format!("({})", value.text)
                } else {
                    value.text.clone()
                };
                Ok(Snippet {
                    text: format!("{spelling}{text}"),
                    precedence: 9,
                    eval: value.eval,
                })
            }
            ExprKind::Binary { op, left, right } => {
                let Some(spelling) = binop(*op) else {
                    return Err(diagnostic(
                        "K9",
                        "this binary operator is outside K9",
                        expr.pos.clone(),
                    ));
                };
                let left_mixed = mixed_bitwise_chain(*op, left);
                let right_mixed = mixed_bitwise_chain(*op, right);
                let left = self.snippet(left)?;
                let right = self.snippet(right)?;
                Ok(self.binary(*op, left, right, [left_mixed, right_mixed], spelling))
            }
            ExprKind::Assign { update, .. } => Err(diagnostic(
                "K7",
                if update.is_some() {
                    "an increment or a decrement is used as a value"
                } else {
                    "an assignment is used as a value"
                },
                expr.pos.clone(),
            )),
            ExprKind::Cast(value) => {
                if let Type::Enum(id) = value.ty {
                    if enum_type(self.module, id, &value.pos)? == ty {
                        return self.snippet(value);
                    }
                }
                let value = self.snippet(value)?;
                Ok(Snippet {
                    text: format!("{}({})", ty, value.text),
                    precedence: 10,
                    eval: value.eval,
                })
            }
            ExprKind::Field { obj, name } => {
                if let Some(binding) = self.binding_ref(expr) {
                    return Ok(Snippet::atom(binding.name));
                }
                if matches!(&obj.kind, ExprKind::Local(name, _, _) if name == &self.invocation_param)
                {
                    let builtin = match (self.invocation_kind, name.as_str()) {
                        (InvocationKind::Compute, "globalId") => "globalId",
                        (InvocationKind::Compute, "localId") => "localId",
                        (InvocationKind::Compute, "workgroupId") => "workgroupId",
                        (InvocationKind::Compute, "numWorkgroups") => "numWorkgroups",
                        (InvocationKind::Compute, "localIndex") => "localIndex",
                        (InvocationKind::Vertex, "vertexIndex") => "vertexIndex",
                        (InvocationKind::Vertex, "instanceIndex") => "instanceIndex",
                        (InvocationKind::Fragment, "frontFacing") => "frontFacing",
                        _ => {
                            return Err(generator_diagnostic(
                                format!("unknown invocation field `{name}`"),
                                expr.pos.clone(),
                            ))
                        }
                    };
                    self.used_builtins.insert(builtin.to_owned());
                    return Ok(Snippet::atom(builtin.to_owned()));
                }
                let suffix = self.field_suffix(obj, name, expr)?;
                let object = self.snippet(obj)?;
                let object_text = if object.precedence < 10 {
                    format!("({})", object.text)
                } else {
                    object.text
                };
                Ok(Snippet {
                    text: format!("{object_text}{suffix}"),
                    precedence: 10,
                    eval: object.eval,
                })
            }
            ExprKind::Index { obj, index, .. } => {
                let object = self.snippet(obj)?;
                let mut parts = [object, self.snippet(index)?];
                let eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
                let [object, index] = parts;
                let object_text = if object.precedence < 10 {
                    format!("({})", object.text)
                } else {
                    object.text.clone()
                };
                Ok(Snippet {
                    text: format!("{object_text}[{}]", index.text),
                    precedence: 10,
                    eval,
                })
            }
            ExprKind::Call {
                callee,
                args,
                reference_writes: _,
                box_fill: _,
            } => self.call(expr, callee, args),
            ExprKind::New { class, args } => {
                let class = crate::class(self.module, class.0, "kernel::snippet", &expr.pos)?;
                if !class.is_value {
                    return Err(diagnostic(
                        "K5",
                        format!("new reference class `{}` in kernel", class.name),
                        expr.pos.clone(),
                    ));
                }
                let order = constructor_order(self.module, class, args.len(), &expr.pos)?;
                let mut parts = self.snippets(args)?;
                let text_order = if order.iter().copied().ne(0..args.len()) {
                    OperandOrder::Fields {
                        order: &order,
                        args,
                    }
                } else {
                    OperandOrder::Source
                };
                let eval = self.order(&mut parts, text_order, Effect::Pure);
                let texts: Vec<_> = parts.into_iter().map(|part| part.text).collect();
                Ok(Snippet {
                    text: format!(
                        "{}({})",
                        ty,
                        constructor_arguments(&texts, &order, &expr.pos)?.join(", ")
                    ),
                    precedence: 10,
                    eval,
                })
            }
            ExprKind::Cond { cond, then, els } => {
                let cond = self.snippet(cond)?;
                let then = self.snippet(then)?;
                let els = self.snippet(els)?;
                // The conditional lowers to a `var` and an `if`/`else` in the prelude, which the
                // caller writes where the expression is evaluated. Both sides then keep
                // short-circuit evaluation (K9). The `_g_` prefix mangles, so no author name
                // collides with the placeholder (K14).
                let result = format!("_g_conditional_{}", self.conditional_index);
                self.conditional_index += 1;
                let before = [&cond, &then, &els]
                    .into_iter()
                    .map(|part| part.eval.before.max(part.eval.inline))
                    .max()
                    .unwrap_or_default();
                let mut prelude = cond.eval.prelude;
                prelude.push((0, format!("var {result}: {ty};")));
                prelude.push((0, format!("if ({}) {{", cond.text)));
                prelude.extend(
                    then.eval
                        .prelude
                        .into_iter()
                        .map(|(relative, text)| (relative + 1, text)),
                );
                prelude.push((1, format!("{result} = {};", then.text)));
                prelude.push((0, "} else {".to_owned()));
                prelude.extend(
                    els.eval
                        .prelude
                        .into_iter()
                        .map(|(relative, text)| (relative + 1, text)),
                );
                prelude.push((1, format!("{result} = {};", els.text)));
                prelude.push((0, "}".to_owned()));
                Ok(Snippet {
                    text: result,
                    precedence: 10,
                    eval: Evaluation {
                        prelude,
                        before,
                        inline: Effect::Pure,
                    },
                })
            }
            ExprKind::Seq { .. } => Err(diagnostic(
                "K9",
                "a sequence expression is outside K9",
                expr.pos.clone(),
            )),
            ExprKind::Template(_) => Err(diagnostic(
                "K9",
                "template string in kernel",
                expr.pos.clone(),
            )),
            ExprKind::Lambda { .. } => {
                Err(diagnostic("K9", "a lambda is outside K9", expr.pos.clone()))
            }
            ExprKind::AsyncSuspend | ExprKind::AsyncCall { .. } => {
                Err(diagnostic("K9", "await is outside K9", expr.pos.clone()))
            }
            ExprKind::Length(_) => Err(diagnostic(
                "K9",
                "Length of a T[] is outside the kernel subset",
                expr.pos.clone(),
            )),
            ExprKind::ArrayLit(_) => Err(diagnostic(
                "K9",
                "an array literal is outside K9",
                expr.pos.clone(),
            )),
            _ => Err(diagnostic(
                "K9",
                "this expression construct is outside K9",
                expr.pos.clone(),
            )),
        }
    }

    /// Emits one expression in statement position: an expression statement or a `for` step (K7).
    ///
    /// An assignment, an increment, and a decrement are legal only here. WGSL has no increment
    /// expression, so an update emits as a compound assignment.
    ///
    /// # Errors
    ///
    /// A write to an invocation builtin gives a K8 diagnostic. A write to the receiver gives a K33
    /// diagnostic. A whole-value write to an atomic gives a K21 diagnostic.
    fn statement_snippet(&mut self, expr: &Expr) -> Result<Snippet, Diagnostic> {
        let ExprKind::Assign {
            op, target, value, ..
        } = &expr.kind
        else {
            if let ExprKind::Call {
                callee: Callee::Method { recv, name },
                box_fill: _,
                ..
            } = &expr.kind
            {
                if name.source_name() == "load"
                    && self.binding_ref(recv).is_some_and(|binding| {
                        matches!(binding.kind, BindingKind::InputAttachment(_))
                    })
                {
                    return Err(diagnostic(
                        "RN25",
                        "use the Vec4f result of input attachment load()",
                        expr.pos.clone(),
                    ));
                }
            }
            return self.snippet(expr);
        };
        let (root, field) = assignment_root(target);
        if matches!(root.kind, ExprKind::This) {
            return Err(diagnostic(
                "K33",
                "a value method cannot write a field of this",
                expr.pos.clone(),
            ));
        }
        if (self.binding_root(target).is_some() || self.global_root(target).is_some())
            && type_contains_atomic(self.module, &target.ty, &target.pos)?
        {
            return Err(diagnostic(
                "K21",
                "an atomic value or schema cannot be written as a whole",
                target.pos.clone(),
            ));
        }
        if let ExprKind::Local(name, _, _) = &root.kind {
            // A block local can shadow a parameter with the same source name.
            if !self.local_effects.iter().any(|(local, _)| local == name) {
                if name == &self.invocation_param {
                    let builtin =
                        field.map_or_else(|| name.clone(), |field| format!("{name}.{field}"));
                    return Err(diagnostic(
                        "K8",
                        format!("a kernel cannot write an invocation builtin `{builtin}`"),
                        target.pos.clone(),
                    ));
                }
                self.written_parameters.insert(name.to_owned());
            }
        }
        let place = self.place(target)?;
        let right_mixed = op.is_some_and(|op| mixed_bitwise_chain(op, value));
        let value = self.snippet(value)?;
        let mut target = self.place_text(place, value.eval.before);
        let destination = target.text.clone();
        if op.is_some() {
            target.eval.inline = target.eval.inline.max(Effect::Read);
        }
        let mut parts = [target, value];
        let mut eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
        let [target, value] = parts;
        let text = if let Some(op) = op {
            let spelling = binop(*op).ok_or_else(|| {
                diagnostic("K9", "assignment operator is outside K9", expr.pos.clone())
            })?;
            if target.text == destination {
                format!("{destination} {spelling}= {}", value.text)
            } else {
                // Parentheses protect a compound right operand after the load moves.
                let right = binary_operand(&value, binary_precedence(*op), true, right_mixed);
                format!("{destination} = {} {spelling} {right}", target.text)
            }
        } else {
            format!("{destination} = {}", value.text)
        };
        eval.inline = self.direct_effect(expr)?;
        Ok(eval.expression(text, 0))
    }

    /// Emits one call (K10, K11, K21, PI6, TX3).
    ///
    /// The arms run in check order. An atomic receiver comes first, then a private or workgroup
    /// variable, then a binding, then a library method through the K10 table. A helper call falls
    /// through to the plain call form.
    ///
    /// # Errors
    ///
    /// A `Math` member outside K11 gives a K11 diagnostic. A barrier or discard in an expression
    /// gives a K22 or K38 diagnostic. An atomic method outside K21 gives a K21 diagnostic. A
    /// variable method that the wrapper does not carry gives a K20 diagnostic. A texture method the
    /// access forbids gives a TX3 or a TX11 diagnostic. A method with no table row gives a K10
    /// diagnostic.
    fn call(&mut self, expr: &Expr, callee: &Callee, args: &[Expr]) -> Result<Snippet, Diagnostic> {
        match callee {
            Callee::Num(
                subscript_compiler::hir::NumFn::IsNaN | subscript_compiler::hir::NumFn::IsFinite,
            ) => Err(diagnostic(
                "K11",
                "NaN and infinity tests are not portable in WGSL",
                expr.pos.clone(),
            )),
            Callee::Math(function) => {
                let Some(name) = mapping::math(*function) else {
                    return Err(diagnostic(
                        "K11",
                        format!("`Math.{}` has no WGSL form", function.name()),
                        expr.pos.clone(),
                    ));
                };
                if name.is_empty() {
                    if args.len() != 1 {
                        return Err(diagnostic(
                            "K11",
                            "Math.fround requires one argument",
                            expr.pos.clone(),
                        ));
                    }
                    return self.fround_argument(args.first().ok_or_else(|| {
                        crate::internal("kernel::call", "missing fround argument", &expr.pos)
                    })?);
                }
                let mut parts = args
                    .iter()
                    .map(|arg| self.math_argument(arg))
                    .collect::<Result<Vec<_>, _>>()?;
                let eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
                let texts: Vec<_> = parts.into_iter().map(|part| part.text).collect();
                Ok(Snippet {
                    text: format!("{name}({})", texts.join(", ")),
                    precedence: 10,
                    eval,
                })
            }
            Callee::Func(name) => {
                if discard_call(self.module, expr) {
                    return Err(discard_value_error(&expr.pos));
                }
                if let Some(builtin) = derivative_call(self.module, expr) {
                    let [value] = args else {
                        return Err(generator_diagnostic(
                            "derivative call in typed HIR requires one argument",
                            expr.pos.clone(),
                        ));
                    };
                    let vector = matches!(&value.ty, Type::Class(id)
                        if self.module.classes.get(id.0).is_some_and(|class|
                            matches!(class.name.as_str(), "Vec2f" | "Vec3f" | "Vec4f")
                                && registered_library(self.module, &class.pos.file) == Some("typegpu-types.ts")));
                    if value.ty != Type::F32 && !vector {
                        let ty = type_name(self.module, &value.ty, &expr.pos)?;
                        return Err(diagnostic(
                            "K40",
                            format!("`{builtin}` does not accept `{ty}`. Use f32, Vec2f, Vec3f, or Vec4f"),
                            expr.pos.clone(),
                        ));
                    }
                    let value = self.snippet(value)?;
                    return Ok(Snippet {
                        text: format!("{builtin}({})", value.text),
                        precedence: 10,
                        eval: value.eval,
                    });
                }
                let base = crate::base_name(name);
                if matches!(base.as_str(), "workgroupBarrier" | "storageBarrier")
                    && function_declared_in(self.module, name, "typegpu.ts")
                {
                    return Err(diagnostic(
                        "K22",
                        format!("`{base}` is legal only as a statement"),
                        expr.pos.clone(),
                    ));
                }
                let helper = function(self.module, name);
                let is_library = helper.is_some_and(|function| {
                    registered_library(self.module, &function.pos.file) == Some("typegpu-types.ts")
                });
                let mapped = is_library.then(|| mapping::free_function(&base)).flatten();
                let bindings = if let Some((helper, _)) = declared_call(self.module, expr) {
                    self.bindings.call_bindings(self.module, helper, args)?
                } else {
                    Vec::new()
                };
                let called = match mapped {
                    Some(mapped) => mapped.to_owned(),
                    None => self
                        .names
                        .specialized_name(name, bindings.iter().map(|(_, binding)| binding)),
                };
                let (args, eval) = self.arguments(args.iter().filter(|&arg| {
                    !bindings
                        .iter()
                        .any(|(binding_arg, _)| std::ptr::eq(arg, *binding_arg))
                }))?;
                Ok(Snippet {
                    text: format!("{called}({})", args.join(", ")),
                    precedence: 10,
                    eval,
                })
            }
            Callee::Method { recv, name } => {
                if let Type::Class(id) = recv.ty {
                    if let Some(class) = self.module.classes.get(id.0).filter(|class| {
                        class.is_value
                            && registered_library(self.module, &class.pos.file)
                                != Some("typegpu-types.ts")
                    }) {
                        if let Some(method) =
                            class.methods.iter().find(|method| method.symbol == *name)
                        {
                            let called = mapping::ident(
                                &self.names.function_name(&method_symbol(class, method)),
                            );
                            let mut parts = vec![self.snippet(recv)?];
                            parts.extend(self.snippets(args)?);
                            let eval = self.order(&mut parts, OperandOrder::Source, Effect::Pure);
                            let texts: Vec<_> = parts.into_iter().map(|part| part.text).collect();
                            return Ok(Snippet {
                                text: format!("{called}({})", texts.join(", ")),
                                precedence: 10,
                                eval,
                            });
                        }
                    }
                }
                let name = name.source_name();
                if atomic_scalar(self.module, &recv.ty, &expr.pos)?.is_some() {
                    let place = self.atomic_place(recv)?;
                    let (args, arg_eval) = self.arguments(args)?;
                    let place = self.place_text(place, arg_eval.before);
                    let mut eval = place.eval;
                    eval.prelude.extend(arg_eval.prelude);
                    eval.before = eval.before.max(arg_eval.before);
                    eval.inline = eval.inline.max(arg_eval.inline);
                    let receiver = class_name(self.module, &recv.ty).ok_or_else(|| {
                        crate::internal(
                            "kernel::call",
                            "atomic scalar receiver has no class name",
                            &recv.pos,
                        )
                    })?;
                    let builtin = match mapping::method(receiver, &name) {
                        Some(MethodEmission::Atomic(builtin)) => builtin,
                        _ => {
                            return Err(diagnostic(
                                "K21",
                                format!("atomic method `{name}` is outside K21"),
                                expr.pos.clone(),
                            ))
                        }
                    };
                    let text = match args.as_slice() {
                        [] if name == "load" => format!("{builtin}(&{})", place.text),
                        [value] if name != "load" => {
                            format!("{builtin}(&{}, {value})", place.text)
                        }
                        _ => {
                            return Err(diagnostic(
                                "K21",
                                format!("atomic method `{name}` has an invalid arity"),
                                expr.pos.clone(),
                            ))
                        }
                    };
                    return Ok(Snippet {
                        text,
                        precedence: 10,
                        eval,
                    });
                }
                if let Some(global) = self.wrapper_ref(recv) {
                    let (args, eval) = self.arguments(args)?;
                    let target = mapping::ident(&global.name);
                    let text = match (&global.kind, name.as_str(), args.as_slice()) {
                        (KernelGlobalKind::Private(_), "$", [])
                        | (KernelGlobalKind::WorkgroupVar, "$", []) => target,
                        (KernelGlobalKind::Private(_), "$=", [value])
                        | (KernelGlobalKind::WorkgroupVar, "$=", [value]) => {
                            if type_contains_atomic(self.module, &global.ty, &expr.pos)? {
                                return Err(diagnostic(
                                    "K21",
                                    "an atomic value or schema cannot be written as a whole",
                                    expr.pos.clone(),
                                ));
                            }
                            format!("{target} = {value}")
                        }
                        (KernelGlobalKind::WorkgroupArray(_), "get", [index]) => {
                            format!("{target}[{index}]")
                        }
                        (KernelGlobalKind::WorkgroupArray(_), "set", [index, value]) => {
                            if type_contains_atomic(self.module, &global.ty, &expr.pos)? {
                                return Err(diagnostic(
                                    "K21",
                                    "an atomic value or schema cannot be written as a whole",
                                    expr.pos.clone(),
                                ));
                            }
                            format!("{target}[{index}] = {value}")
                        }
                        (KernelGlobalKind::WorkgroupArray(length), "length", []) => {
                            format!("{length}u")
                        }
                        _ => {
                            return Err(diagnostic(
                                "K20",
                                format!("variable method `{name}` is not valid for this wrapper"),
                                expr.pos.clone(),
                            ))
                        }
                    };
                    let precedence = if matches!(name.as_str(), "$=" | "set") {
                        0
                    } else {
                        10
                    };
                    return Ok(Snippet {
                        text,
                        precedence,
                        eval,
                    });
                }
                if let Some(binding) = self.binding_ref(recv) {
                    let (args, eval) = self.arguments(args)?;
                    let text = match (binding.kind, name.as_str(), args.as_slice()) {
                        (BindingKind::InputAttachment(_), "load", []) => {
                            format!("inputAttachmentLoad({})", binding.name)
                        }
                        (BindingKind::Uniform, "$", []) => binding.name,
                        (BindingKind::Storage | BindingKind::MutStorage, "get", [index]) => {
                            format!("{}[{index}]", binding.name)
                        }
                        (BindingKind::MutStorage, "set", [index, value]) => {
                            if type_contains_atomic(self.module, &binding.item_ty, &expr.pos)? {
                                return Err(diagnostic(
                                    "K21",
                                    "an atomic schema cannot be written as a whole",
                                    expr.pos.clone(),
                                ));
                            }
                            format!("{}[{index}] = {value}", binding.name)
                        }
                        (BindingKind::Storage | BindingKind::MutStorage, "length", []) => {
                            format!("arrayLength(&{})", binding.name)
                        }
                        (BindingKind::Texture(_, _), "dimensions", []) => {
                            format!("textureDimensions({})", binding.name)
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoD),
                            "load",
                            [coords, level],
                        ) => {
                            format!("textureLoad({}, {coords}, {level})", binding.name)
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoDArray),
                            "load",
                            [coords, layer, level],
                        ) => {
                            format!("textureLoad({}, {coords}, {layer}, {level})", binding.name)
                        }
                        (
                            BindingKind::Texture(TextureSampleType::Depth, _),
                            "sampleCompareLevel",
                            [sampler, coords, reference],
                        ) => {
                            format!(
                                "textureSampleCompareLevel({}, {sampler}, {coords}, {reference})",
                                binding.name
                            )
                        }
                        (
                            BindingKind::Texture(TextureSampleType::Depth, dimension),
                            "sampleCompare",
                            [sampler, coords, reference],
                        ) => {
                            if self.invocation_kind != InvocationKind::Fragment {
                                if dimension == TextureViewDimension::Cube {
                                    return Err(diagnostic(
                                        "TX19",
                                        "TextureDepthCube.sampleCompare is legal only in a fragment kernel",
                                        expr.pos.clone(),
                                    ));
                                }
                                return Err(diagnostic(
                                    "TX16",
                                    "TextureDepth2d.sampleCompare is legal only in a fragment kernel",
                                    expr.pos.clone(),
                                ));
                            }
                            format!(
                                "textureSampleCompare({}, {sampler}, {coords}, {reference})",
                                binding.name
                            )
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoD),
                            "sampleLevel",
                            [sampler, uv, level],
                        ) => {
                            format!(
                                "textureSampleLevel({}, {sampler}, {uv}, {level})",
                                binding.name
                            )
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoD),
                            "sampleGrad",
                            [sampler, uv, ddx, ddy],
                        ) => {
                            format!(
                                "textureSampleGrad({}, {sampler}, {uv}, {ddx}, {ddy})",
                                binding.name
                            )
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoD),
                            "sample",
                            [sampler, uv],
                        ) => {
                            if self.invocation_kind != InvocationKind::Fragment {
                                return Err(diagnostic(
                                    "TX3",
                                    "Texture2d.sample is legal only in a fragment kernel",
                                    expr.pos.clone(),
                                ));
                            }
                            format!("textureSample({}, {sampler}, {uv})", binding.name)
                        }
                        (
                            BindingKind::Texture(_, TextureViewDimension::TwoDArray),
                            "sample" | "sampleLevel",
                            _,
                        ) => {
                            return Err(diagnostic(
                                "TX3",
                                "sampling is not legal on an array sampled texture",
                                expr.pos.clone(),
                            ));
                        }
                        (BindingKind::Texture(_, _), "store", _) => {
                            return Err(diagnostic(
                                "TX3",
                                "store is not legal on a sampled texture",
                                expr.pos.clone(),
                            ));
                        }
                        (BindingKind::StorageTexture(_, access, _), "dimensions", [])
                            if access.can_read() =>
                        {
                            format!("textureDimensions({})", binding.name)
                        }
                        (
                            BindingKind::StorageTexture(_, access, TextureViewDimension::TwoD),
                            "load",
                            [coords],
                        ) if access.can_read() => {
                            format!("textureLoad({}, {coords})", binding.name)
                        }
                        (
                            BindingKind::StorageTexture(_, access, TextureViewDimension::TwoDArray),
                            "load",
                            [coords, layer],
                        ) if access.can_read() => {
                            format!("textureLoad({}, {coords}, {layer})", binding.name)
                        }
                        (
                            BindingKind::StorageTexture(_, access, TextureViewDimension::TwoD),
                            "store",
                            [coords, value],
                        ) if access.can_write() => {
                            format!("textureStore({}, {coords}, {value})", binding.name)
                        }
                        (
                            BindingKind::StorageTexture(_, access, TextureViewDimension::TwoDArray),
                            "store",
                            [coords, layer, value],
                        ) if access.can_write() => {
                            format!("textureStore({}, {coords}, {layer}, {value})", binding.name)
                        }
                        (
                            BindingKind::StorageTexture(
                                _,
                                StorageTextureAccess::Write,
                                TextureViewDimension::TwoD,
                            ),
                            "load",
                            _,
                        ) => {
                            return Err(diagnostic(
                                "TX11",
                                "load is not legal on a write-only storage texture",
                                expr.pos.clone(),
                            ));
                        }
                        (
                            BindingKind::StorageTexture(
                                _,
                                StorageTextureAccess::Write,
                                TextureViewDimension::TwoDArray,
                            ),
                            "load",
                            _,
                        ) => {
                            return Err(diagnostic(
                                "TX13",
                                "load is not legal on a write-only array storage texture",
                                expr.pos.clone(),
                            ));
                        }
                        (
                            BindingKind::StorageTexture(
                                _,
                                StorageTextureAccess::Read,
                                TextureViewDimension::TwoDArray,
                            ),
                            "store",
                            _,
                        ) => {
                            return Err(diagnostic(
                                "TX13",
                                "store is not legal on a read-only array storage texture",
                                expr.pos.clone(),
                            ));
                        }
                        (BindingKind::Sampler | BindingKind::ComparisonSampler, _, _) => {
                            return Err(diagnostic(
                                "K10",
                                format!("binding method `{name}` is outside K10"),
                                expr.pos.clone(),
                            ));
                        }
                        _ => {
                            return Err(generator_diagnostic(
                                format!("binding method `{name}` is not valid for this wrapper"),
                                expr.pos.clone(),
                            ))
                        }
                    };
                    let precedence = if matches!(name.as_str(), "set" | "store") {
                        0
                    } else {
                        10
                    };
                    return Ok(Snippet {
                        text,
                        precedence,
                        eval,
                    });
                }
                let recv_value = self.snippet(recv)?;
                let receiver = class_name(self.module, &recv.ty).ok_or_else(|| {
                    diagnostic(
                        "K10",
                        "a method receiver is not a library class",
                        expr.pos.clone(),
                    )
                })?;
                let library = matches!(&recv.ty, Type::Class(id) if registered_library(self.module, &crate::class(self.module, id.0, "kernel::call", &expr.pos)?.pos.file) == Some("typegpu-types.ts"));
                if !library {
                    return Err(diagnostic(
                        "K10",
                        format!("method `{receiver}.{name}` is outside K10"),
                        expr.pos.clone(),
                    ));
                }
                let Some(emission) = mapping::method(receiver, &name) else {
                    return Err(diagnostic(
                        "K10",
                        format!("method `{receiver}.{name}` is outside K10"),
                        expr.pos.clone(),
                    ));
                };
                let mut parts = vec![recv_value];
                parts.extend(self.snippets(args)?);
                let order = if matches!(emission, MethodEmission::BuiltinReceiverLast(_)) {
                    OperandOrder::ReceiverLast
                } else {
                    OperandOrder::Source
                };
                let eval = self.order(&mut parts, order, Effect::Pure);
                let (recv_value, arg_values) = parts.split_first().ok_or_else(|| {
                    crate::internal("kernel::call", "missing method receiver", &expr.pos)
                })?;
                let (text, precedence) = match emission {
                    MethodEmission::Binary(op) if arg_values.len() == 1 => {
                        let precedence = match op {
                            "+" | "-" => 7,
                            "*" => 8,
                            "<" | "<=" | ">" | ">=" | "==" | "!=" => 5,
                            _ => 0,
                        };
                        let recv = binary_operand(recv_value, precedence, false, false);
                        let arg = binary_operand(
                            arg_values.first().ok_or_else(|| {
                                crate::internal("kernel::call", "missing binary operand", &expr.pos)
                            })?,
                            precedence,
                            true,
                            false,
                        );
                        (format!("{recv} {op} {arg}"), precedence)
                    }
                    MethodEmission::Builtin(builtin) if arg_values.is_empty() => {
                        (format!("{builtin}({})", recv_value.text), 10)
                    }
                    MethodEmission::Builtin(builtin) => {
                        let args = arg_values
                            .iter()
                            .map(|value| value.text.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        (format!("{builtin}({}, {args})", recv_value.text), 10)
                    }
                    MethodEmission::BuiltinReceiverLast(builtin) => {
                        let args = arg_values
                            .iter()
                            .map(|value| value.text.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        (format!("{builtin}({args}, {})", recv_value.text), 10)
                    }
                    MethodEmission::Unary(op) if arg_values.is_empty() => {
                        let recv = if recv_value.precedence <= 9 {
                            format!("({})", recv_value.text)
                        } else {
                            recv_value.text.clone()
                        };
                        (format!("{op}{recv}"), 9)
                    }
                    MethodEmission::Swizzle(fields) if arg_values.is_empty() => {
                        let recv = if recv_value.precedence < 10 {
                            format!("({})", recv_value.text)
                        } else {
                            recv_value.text.clone()
                        };
                        (format!("{recv}.{fields}"), 10)
                    }
                    _ => {
                        return Err(diagnostic(
                            "K10",
                            format!("wrong arity for `{receiver}.{name}`"),
                            expr.pos.clone(),
                        ))
                    }
                };
                Ok(Snippet {
                    text,
                    precedence,
                    eval,
                })
            }
            Callee::Value(_) => Err(diagnostic(
                "K9",
                "function value or lambda call in kernel",
                expr.pos.clone(),
            )),
            _ => Err(diagnostic(
                "K9",
                "call target is outside the kernel subset",
                expr.pos.clone(),
            )),
        }
    }

    fn local_declaration(&mut self, name: &str, variable: bool) -> &'static str {
        let (keyword, effect) = if variable {
            ("var", Effect::Read)
        } else {
            ("let", Effect::Pure)
        };
        self.local_effects.push((name.to_owned(), effect));
        keyword
    }

    /// Emits a statement list at `indent`, in order.
    ///
    /// # Errors
    ///
    /// Returns the first diagnostic that a statement gives.
    fn statements(
        &mut self,
        statements: &[Stmt],
        indent: usize,
        out: &mut String,
    ) -> Result<(), Diagnostic> {
        let scope = self.local_effects.len();
        for statement in statements {
            self.statement(statement, indent, out)?;
        }
        self.local_effects.truncate(scope);
        Ok(())
    }

    /// Appends one line with two-space indentation and no trailing space (K14).
    fn line(out: &mut String, indent: usize, text: &str) {
        out.push_str(&"  ".repeat(indent));
        out.push_str(text);
        out.push('\n');
    }

    /// Appends a prelude's lines, each at `indent` plus its own relative indent.
    fn emit_prelude(out: &mut String, indent: usize, prelude: Prelude) {
        for (relative, text) in prelude {
            Self::line(out, indent + relative, &text);
        }
    }

    /// Emits one statement at `indent` (K7, K8, K18).
    ///
    /// A `let` binding emits a WGSL `let`, and a mutable binding or a value-class local emits a
    /// `var`, because the kernel assigns its fields (K8).
    ///
    /// # Errors
    ///
    /// A `using` declaration gives a K5 diagnostic. A layout class as a local gives a PI6
    /// diagnostic. A copy of a schema that holds an atomic gives a K21 diagnostic. A barrier in a
    /// helper gives a K22 diagnostic. `switch`, `break`, and `continue` give K18 diagnostics.
    fn statement(
        &mut self,
        statement: &Stmt,
        indent: usize,
        out: &mut String,
    ) -> Result<(), Diagnostic> {
        match statement {
            Stmt::Let {
                name,
                ty,
                mutable,
                init,
                dispose,
                pos,
            } => {
                if *dispose {
                    return Err(diagnostic(
                        "K5",
                        "`using` declaration in kernel",
                        pos.clone(),
                    ));
                }
                if crate::pipeline::class_symbol(self.module, ty)
                    .is_some_and(|class| self.layout_symbols.contains(class))
                {
                    return Err(diagnostic(
                        "PI6",
                        "a layout class is used as a kernel local",
                        pos.clone(),
                    ));
                }
                if atomic_scalar(self.module, ty, pos)?.is_none()
                    && type_contains_atomic(self.module, ty, pos)?
                {
                    return Err(diagnostic(
                        "K21",
                        "a schema that contains an atomic cannot be copied to a local",
                        pos.clone(),
                    ));
                }
                if matches!(init.kind, ExprKind::Unassigned) {
                    // A WGSL function-scope `var` without an initializer holds the zero value.
                    let wgsl = wgsl_type(self.module, ty, pos)?;
                    self.local_declaration(name, true);
                    Self::line(
                        out,
                        indent,
                        &format!("var {}: {wgsl};", self.local_name(name)),
                    );
                    return Ok(());
                }
                let value = self.snippet(init)?;
                let _ = wgsl_type(self.module, ty, pos)?;
                Self::emit_prelude(out, indent, value.eval.prelude);
                let value_class = matches!(ty, Type::Class(id) if crate::class(self.module, id.0, "kernel::statement", pos)?.is_value);
                let declaration = self.local_declaration(name, *mutable || value_class);
                Self::line(
                    out,
                    indent,
                    &format!("{declaration} {} = {};", self.local_name(name), value.text),
                );
            }
            Stmt::Expr(expr) => {
                if discard_call(self.module, expr) {
                    Self::line(out, indent, "discard;");
                    return Ok(());
                }
                if let Some(barrier) = barrier_call(self.module, expr) {
                    if self.in_helper {
                        return Err(diagnostic(
                            "K22",
                            format!("`{barrier}` is not legal in a helper"),
                            expr.pos.clone(),
                        ));
                    }
                    Self::line(out, indent, &format!("{barrier}();"));
                    return Ok(());
                }
                if let Some((condition, assignment, negated)) = logical_assignment(expr) {
                    let condition = self.snippet(condition)?;
                    Self::emit_prelude(out, indent, condition.eval.prelude);
                    let text = if negated {
                        format!("!({})", condition.text)
                    } else {
                        condition.text
                    };
                    Self::line(out, indent, &format!("if ({text}) {{"));
                    let assignment = self.statement_snippet(assignment)?;
                    Self::emit_prelude(out, indent + 1, assignment.eval.prelude);
                    Self::line(out, indent + 1, &format!("{};", assignment.text));
                    Self::line(out, indent, "}");
                    return Ok(());
                }
                let value = self.statement_snippet(expr)?;
                Self::emit_prelude(out, indent, value.eval.prelude);
                Self::line(out, indent, &format!("{};", value.text));
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    let value = self.snippet(value)?;
                    Self::emit_prelude(out, indent, value.eval.prelude);
                    if let Some(fields) = self.color_result_fields {
                        let local = format!("_g_colors_{}", self.color_result_index);
                        self.color_result_index += 1;
                        Self::line(out, indent, &format!("let {local} = {};", value.text));
                        let args = fields
                            .iter()
                            .map(|field| format!("{local}.{}", mapping::ident(field)))
                            .collect::<Vec<_>>()
                            .join(", ");
                        Self::line(out, indent, &format!("return {COLOR_RESULT}({args});"));
                    } else {
                        Self::line(out, indent, &format!("return {};", value.text));
                    }
                } else {
                    Self::line(out, indent, "return;");
                }
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                let cond = self.snippet(cond)?;
                Self::emit_prelude(out, indent, cond.eval.prelude);
                Self::line(out, indent, &format!("if ({}) {{", cond.text));
                self.statements(then, indent + 1, out)?;
                if let Some(els) = els {
                    Self::line(out, indent, "} else {");
                    self.statements(els, indent + 1, out)?;
                }
                Self::line(out, indent, "}");
            }
            Stmt::DoWhile { cond, body, .. } => {
                let cond = self.snippet(cond)?;
                Self::line(out, indent, "loop {");
                self.loop_depth += 1;
                let result = self.statements(body, indent + 1, out);
                self.loop_depth -= 1;
                result?;
                Self::line(out, indent + 1, "continuing {");
                Self::emit_prelude(out, indent + 2, cond.eval.prelude);
                Self::line(out, indent + 2, &format!("break if !({});", cond.text));
                Self::line(out, indent + 1, "}");
                Self::line(out, indent, "}");
            }
            Stmt::While { cond, body, .. } => {
                // A condition with a prelude must run its statements on every iteration, and a
                // WGSL `while` header holds no statements. The `loop` form with an explicit
                // `break` gives the same semantics.
                let cond = self.snippet(cond)?;
                if cond.eval.prelude.is_empty() {
                    Self::line(out, indent, &format!("while ({}) {{", cond.text));
                    self.loop_depth += 1;
                    let result = self.statements(body, indent + 1, out);
                    self.loop_depth -= 1;
                    result?;
                    Self::line(out, indent, "}");
                } else {
                    Self::line(out, indent, "loop {");
                    Self::emit_prelude(out, indent + 1, cond.eval.prelude);
                    Self::line(out, indent + 1, &format!("if (!({})) {{", cond.text));
                    Self::line(out, indent + 2, "break;");
                    Self::line(out, indent + 1, "}");
                    self.loop_depth += 1;
                    let result = self.statements(body, indent + 1, out);
                    self.loop_depth -= 1;
                    result?;
                    Self::line(out, indent, "}");
                }
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
                pos,
            } => {
                let scope = self.local_effects.len();
                let (init, init_prelude) = match init.as_deref() {
                    Some(Stmt::Let {
                        name,
                        ty,
                        mutable,
                        init,
                        dispose,
                        pos,
                    }) => {
                        if *dispose {
                            return Err(diagnostic(
                                "K5",
                                "`using` declaration in kernel",
                                pos.clone(),
                            ));
                        }
                        if crate::pipeline::class_symbol(self.module, ty)
                            .is_some_and(|class| self.layout_symbols.contains(class))
                        {
                            return Err(diagnostic(
                                "PI6",
                                "a layout class is used as a for-loop local",
                                pos.clone(),
                            ));
                        }
                        let value = self.snippet(init)?;
                        let value_class = matches!(ty, Type::Class(id) if crate::class(self.module, id.0, "kernel::statement", pos)?.is_value);
                        let declaration = self.local_declaration(name, *mutable || value_class);
                        let _ = wgsl_type(self.module, ty, pos)?;
                        (
                            format!("{} {} = {}", declaration, self.local_name(name), value.text),
                            value.eval.prelude,
                        )
                    }
                    Some(Stmt::Expr(expr)) => {
                        let value = self.statement_snippet(expr)?;
                        (value.text, value.eval.prelude)
                    }
                    None => (String::new(), Vec::new()),
                    _ => {
                        return Err(diagnostic(
                            "K7",
                            "unsupported for-loop initializer",
                            pos.clone(),
                        ))
                    }
                };
                let cond = cond.as_ref().map(|value| self.snippet(value)).transpose()?;
                let step = match step.as_slice() {
                    [] => None,
                    [Stmt::Expr(value)] => Some(self.statement_snippet(value)?),
                    _ => {
                        return Err(diagnostic(
                            "K7",
                            "a `for` step must be one expression statement",
                            pos.clone(),
                        ))
                    }
                };
                // A `for` header holds no statements either, so a condition or a step with a
                // prelude takes the `loop` form. The outer block scopes the initializer.
                let loop_prelude = cond
                    .as_ref()
                    .is_some_and(|value| !value.eval.prelude.is_empty())
                    || step
                        .as_ref()
                        .is_some_and(|value| !value.eval.prelude.is_empty());
                if loop_prelude {
                    Self::line(out, indent, "{");
                    Self::emit_prelude(out, indent + 1, init_prelude);
                    if !init.is_empty() {
                        Self::line(out, indent + 1, &format!("{init};"));
                    }
                    Self::line(out, indent + 1, "loop {");
                    if let Some(cond) = cond {
                        Self::emit_prelude(out, indent + 2, cond.eval.prelude);
                        Self::line(out, indent + 2, &format!("if (!({})) {{", cond.text));
                        Self::line(out, indent + 3, "break;");
                        Self::line(out, indent + 2, "}");
                    }
                    self.loop_depth += 1;
                    let result = self.statements(body, indent + 2, out);
                    self.loop_depth -= 1;
                    result?;
                    if let Some(step) = step {
                        Self::line(out, indent + 2, "continuing {");
                        Self::emit_prelude(out, indent + 3, step.eval.prelude);
                        Self::line(out, indent + 3, &format!("{};", step.text));
                        Self::line(out, indent + 2, "}");
                    }
                    Self::line(out, indent + 1, "}");
                    Self::line(out, indent, "}");
                } else {
                    Self::emit_prelude(out, indent, init_prelude);
                    let cond = cond.map_or_else(String::new, |value| value.text);
                    let step = step.map_or_else(String::new, |value| value.text);
                    Self::line(out, indent, &format!("for ({init}; {cond}; {step}) {{"));
                    self.loop_depth += 1;
                    let result = self.statements(body, indent + 1, out);
                    self.loop_depth -= 1;
                    result?;
                    Self::line(out, indent, "}");
                }
                self.local_effects.truncate(scope);
            }
            Stmt::ForOf {
                name,
                ty,
                subject,
                kind: ForOfKind::FixedArrayValues,
                body,
                pos,
            } => {
                let Type::FixedArray(_, length) = subject.ty else {
                    return Err(diagnostic(
                        "K7",
                        "for...of subject is not a FixedArray",
                        pos.clone(),
                    ));
                };
                let subject = self.snippet(subject)?;
                Self::emit_prelude(out, indent, subject.eval.prelude);
                let index = format!("_g_{}_index", self.local_name(name));
                Self::line(
                    out,
                    indent,
                    &format!(
                        "for (var {index} = 0u; {index} < {length}u; {index} = {index} + 1u) {{"
                    ),
                );
                Self::line(
                    out,
                    indent + 1,
                    &format!("let {} = {}[{index}];", self.local_name(name), subject.text),
                );
                let _ = wgsl_type(self.module, ty, pos)?;
                let scope = self.local_effects.len();
                self.local_declaration(name, false);
                self.loop_depth += 1;
                let result = self.statements(body, indent + 1, out);
                self.loop_depth -= 1;
                self.local_effects.truncate(scope);
                result?;
                Self::line(out, indent, "}");
            }
            Stmt::Switch { disc, cases, pos } => {
                if !matches!(disc.ty, Type::I32 | Type::U32 | Type::Enum(_)) {
                    return Err(diagnostic(
                        "K18",
                        "switch discriminant is not i32 or u32",
                        disc.pos.clone(),
                    ));
                }
                let exhaustive = if let Type::Enum(id) = disc.ty {
                    enum_type(self.module, id, &disc.pos)?;
                    let values = cases
                        .iter()
                        .filter_map(|case| case.test.as_ref())
                        .filter_map(|test| match test.kind {
                            ExprKind::EnumMember { value, .. } => Some(value),
                            _ => None,
                        })
                        .collect::<BTreeSet<_>>();
                    self.module.enums.get(id.0).is_some_and(|definition| {
                        definition
                            .members
                            .iter()
                            .all(|(_, value)| values.contains(value))
                    })
                } else {
                    false
                };
                let synthetic_default = exhaustive && cases.last().is_some_and(|case| {
                    case.test.is_none() && case.pos == *pos && matches!(case.body.as_slice(),
                        [Stmt::Expr(Expr { kind: ExprKind::Call { callee: Callee::Ambient(subscript_compiler::hir::AmbientFn::Unreachable), args, reference_writes: _, box_fill: _ }, .. })] if args.is_empty())
                });
                let cases = if synthetic_default {
                    cases.split_last().map(|(_, rest)| rest).ok_or_else(|| {
                        generator_diagnostic("exhaustive enum switch has no cases", pos.clone())
                    })?
                } else {
                    cases.as_slice()
                };
                let has_default = cases.iter().any(|case| case.test.is_none());
                if !has_default && !exhaustive {
                    return Err(diagnostic("K18", "switch has no default case", pos.clone()));
                }
                let disc = self.snippet(disc)?;
                Self::emit_prelude(out, indent, disc.eval.prelude);
                Self::line(out, indent, &format!("switch ({}) {{", disc.text));
                // An empty case shares the next case's body, which WGSL writes as one selector
                // with several values. The labels accumulate until a body arrives (K18).
                let mut labels = Vec::new();
                let mut selectors = BTreeSet::new();
                for (index, case) in cases.iter().enumerate() {
                    let label = if let Some(test) = &case.test {
                        let selector = match &test.kind {
                            ExprKind::Int(value) | ExprKind::EnumMember { value, .. } => *value,
                            _ => match fold_constant_expr(
                                self.module,
                                &self.globals,
                                &mut BTreeMap::new(),
                                &mut BTreeSet::new(),
                                test,
                            ) {
                                Ok(FoldedConstant::I32(value)) => i64::from(value),
                                Ok(FoldedConstant::U32(value)) => i64::from(value),
                                _ => {
                                    return Err(diagnostic(
                                        "K18",
                                        "switch case label is not an integer constant",
                                        test.pos.clone(),
                                    ));
                                }
                            },
                        };
                        if !selectors.insert(selector) {
                            return Err(diagnostic(
                                "K18",
                                format!("repeated switch selector value {selector}"),
                                test.pos.clone(),
                            ));
                        }
                        let value = self.snippet(test)?;
                        if !value.eval.prelude.is_empty() {
                            return Err(diagnostic(
                                "K18",
                                "switch case label is not constant",
                                test.pos.clone(),
                            ));
                        }
                        value.text
                    } else {
                        "default".to_owned()
                    };
                    labels.push(label);
                    if exhaustive && !has_default && index + 1 == cases.len() {
                        labels.push("default".to_owned());
                    }
                    if case.body.is_empty() && index + 1 < cases.len() {
                        continue;
                    }
                    if !case.body.is_empty() && !case_terminates(&case.body) {
                        return Err(diagnostic(
                            "K18",
                            "switch case falls through with statements",
                            case.pos.clone(),
                        ));
                    }
                    let selector = if matches!(labels.as_slice(), [label] if label == "default") {
                        "default".to_owned()
                    } else {
                        let mut ordered = labels
                            .iter()
                            .filter(|label| label.as_str() != "default")
                            .cloned()
                            .collect::<Vec<_>>();
                        if labels.iter().any(|label| label == "default") {
                            ordered.push("default".to_owned());
                        }
                        format!("case {}", ordered.join(", "))
                    };
                    Self::line(out, indent + 1, &format!("{selector}: {{"));
                    self.switch_depth += 1;
                    let result = self.statements(&case.body, indent + 2, out);
                    self.switch_depth -= 1;
                    result?;
                    Self::line(out, indent + 1, "}");
                    labels.clear();
                }
                Self::line(out, indent, "}");
            }
            Stmt::Block(body) => {
                Self::line(out, indent, "{");
                self.statements(body, indent + 1, out)?;
                Self::line(out, indent, "}");
            }
            Stmt::ForOf { pos, .. } | Stmt::GeneratorForOf { pos, .. } => {
                return Err(diagnostic(
                    "K7",
                    "statement is outside the current kernel subset",
                    pos.clone(),
                ));
            }
            Stmt::Using { pos, .. } => {
                return Err(diagnostic(
                    "K5",
                    "`using` declaration in kernel",
                    pos.clone(),
                ));
            }
            Stmt::Throw { pos, .. } => {
                return Err(diagnostic("K7", "`throw` statement in kernel", pos.clone()));
            }
            Stmt::Try { pos, .. } => {
                return Err(diagnostic("K7", "`try` statement in kernel", pos.clone()));
            }
            Stmt::Break(pos) => {
                if self.loop_depth == 0 && self.switch_depth == 0 {
                    return Err(diagnostic(
                        "K18",
                        "break is outside a loop or switch",
                        pos.clone(),
                    ));
                }
                Self::line(out, indent, "break;");
            }
            Stmt::Continue(pos) => {
                if self.loop_depth == 0 {
                    return Err(diagnostic("K18", "continue is outside a loop", pos.clone()));
                }
                Self::line(out, indent, "continue;");
            }
        }
        Ok(())
    }
}

/// Whether a value is uniform across invocations, with the reason for a non-uniform value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum UniformityTaint {
    Uniform,
    /// The reason, which the diagnostic quotes so that the author finds the value.
    NonUniform(String),
}

impl UniformityTaint {
    /// Combines two taints. One non-uniform side makes the result non-uniform and keeps its
    /// reason.
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::NonUniform(reason), _) | (_, Self::NonUniform(reason)) => {
                Self::NonUniform(reason)
            }
            (Self::Uniform, Self::Uniform) => Self::Uniform,
        }
    }

    /// Returns the non-uniform reason, and `None` when the taint is uniform.
    fn reason(&self) -> Option<&str> {
        match self {
            Self::Uniform => None,
            Self::NonUniform(reason) => Some(reason),
        }
    }
}

/// One enclosing statement that a `break` or a `continue` can target (K18, K22).
#[derive(Debug, Clone, Copy)]
enum UniformityTarget {
    /// A loop, and whether its body holds a barrier.
    Loop { has_barrier: bool },
    /// A switch, which `break` targets and `continue` passes through.
    Switch,
}

/// Tracks local taint for barrier and derivative checks (K22, K40).
///
/// The analysis uses conservative taint tracking. It rejects some uniform programs and
/// accepts no non-uniform barrier or derivative. `naga` did not reject a barrier after a
/// non-uniform early return. Both backends refuse such a module at shader-module creation.
struct UniformityValidator<'emitter, 'module> {
    /// The emitter of the same kernel, which resolves bindings, globals, and the invocation.
    emitter: &'emitter Emitter<'module>,
    /// The taint of each local, merged over every assignment the collect pass found.
    locals: BTreeMap<String, UniformityTaint>,
    /// The line and column of the last barrier in the body, which bounds the `return` check.
    last_barrier: Option<(u32, u32)>,
    /// Enables fragment taint rules for the entry and its helpers.
    fragment: bool,
}

impl<'emitter, 'module> UniformityValidator<'emitter, 'module> {
    fn new(emitter: &'emitter Emitter<'module>) -> Self {
        Self {
            emitter,
            locals: BTreeMap::new(),
            last_barrier: None,
            fragment: false,
        }
    }

    /// Runs the two passes over one kernel body and returns the first violation (K22).
    ///
    /// The collect pass must precede the check pass: a local's taint depends on every assignment
    /// in the body. An assignment that follows the barrier in source order counts too.
    ///
    /// # Errors
    ///
    /// Returns a K22 diagnostic that names the statement and the non-uniform value.
    fn validate_barriers(mut self, kernel: &Function) -> Result<(), Diagnostic> {
        self.last_barrier = last_barrier_position(self.emitter.module, &kernel.body);
        self.collect_statements(&kernel.body, UniformityTaint::Uniform);
        self.validate_statements(
            &kernel.body,
            UniformityTaint::Uniform,
            true,
            &mut Vec::new(),
        )
    }

    /// Collects local taints and checks derivative calls in a fragment entry or helper (K40).
    ///
    /// # Errors
    /// Returns the first K40 diagnostic for a call under non-uniform control flow.
    fn validate_derivatives(
        mut self,
        function: &Function,
        helpers: &DerivativeHelpers<'_>,
    ) -> Result<(), Diagnostic> {
        self.fragment = true;
        self.locals.extend(function.params.iter().map(|param| {
            (
                param.name.clone(),
                UniformityTaint::NonUniform(format!("parameter `{}`", param.name)),
            )
        }));
        self.collect_statements(&function.body, UniformityTaint::Uniform);
        self.derivative_statements(&function.body, UniformityTaint::Uniform, helpers)?;
        Ok(())
    }

    /// Checks expressions where evaluation can split across fragment invocations (K40).
    fn derivative_expression(
        &self,
        expr: &Expr,
        control: &UniformityTaint,
        helpers: &DerivativeHelpers<'_>,
    ) -> Result<(), Diagnostic> {
        let module = self.emitter.module;
        if let Some(reason) = control.reason() {
            let call = if let Some(name) = derivative_call(module, expr) {
                Some(format!("`{name}()`"))
            } else {
                derivative_helper_call(module, expr, helpers).map(|(helper, (name, pos))| {
                    format!(
                        "call to helper `{helper}` that reaches `{name}()` at {}:{}:{}",
                        pos.file, pos.line, pos.col
                    )
                })
            };
            if let Some(call) = call {
                return Err(diagnostic(
                    "K40",
                    format!("{call} is under non-uniform control from {reason}"),
                    expr.pos.clone(),
                ));
            }
        }
        match &expr.kind {
            ExprKind::Cond { cond, then, els } => {
                self.derivative_expression(cond, control, helpers)?;
                let branch = control.clone().merge(self.expression(cond));
                self.derivative_expression(then, &branch, helpers)?;
                self.derivative_expression(els, &branch, helpers)?;
            }
            ExprKind::Binary {
                op: BinOp::And | BinOp::Or,
                left,
                right,
            } => {
                self.derivative_expression(left, control, helpers)?;
                let branch = control.clone().merge(self.expression(left));
                self.derivative_expression(right, &branch, helpers)?;
            }
            _ => {
                let expanded = expanded_call(module, expr);
                for child in expanded.as_ref().unwrap_or(expr).children() {
                    if let HirChild::Expr(value) = child {
                        self.derivative_expression(value, control, helpers)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Checks a loop condition, body, and step under the taint of the whole loop (K40).
    fn derivative_loop(
        &self,
        cond: Option<&Expr>,
        body: &[Stmt],
        step: &[Stmt],
        control: UniformityTaint,
        helpers: &DerivativeHelpers<'_>,
    ) -> Result<UniformityTaint, Diagnostic> {
        let condition = cond.map_or(UniformityTaint::Uniform, |expr| self.expression(expr));
        let control = control.merge(condition);
        let exit = self.loop_exit_taint(body, control.clone(), 0, 0);
        let control = control.merge(exit);
        if let Some(cond) = cond {
            self.derivative_expression(cond, &control, helpers)?;
        }
        let returns = self.derivative_statements(body, control.clone(), helpers)?;
        self.derivative_statements(step, control.merge(returns.clone()), helpers)?;
        Ok(returns)
    }

    /// Checks derivative placement and carries the taint of returns to later statements (K40).
    fn derivative_statements(
        &self,
        statements: &[Stmt],
        control: UniformityTaint,
        helpers: &DerivativeHelpers<'_>,
    ) -> Result<UniformityTaint, Diagnostic> {
        let mut returns = UniformityTaint::Uniform;
        for stmt in statements {
            let path = control.clone().merge(returns.clone());
            let exits = match stmt {
                Stmt::Return { value, .. } => {
                    if let Some(value) = value {
                        self.derivative_expression(value, &path, helpers)?;
                    }
                    path
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    self.derivative_expression(cond, &path, helpers)?;
                    let branch = path.merge(self.expression(cond));
                    let then = self.derivative_statements(then, branch.clone(), helpers)?;
                    let els = self.derivative_statements(
                        els.as_deref().unwrap_or_default(),
                        branch,
                        helpers,
                    )?;
                    then.merge(els)
                }
                Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                    self.derivative_loop(Some(cond), body, &[], path, helpers)?
                }
                Stmt::For {
                    init,
                    cond,
                    body,
                    step,
                    ..
                } => {
                    if let Some(init) = init {
                        self.derivative_statements(
                            std::slice::from_ref(init.as_ref()),
                            path.clone(),
                            helpers,
                        )?;
                    }
                    self.derivative_loop(cond.as_ref(), body, step, path, helpers)?
                }
                Stmt::ForOf { subject, body, .. } => {
                    self.derivative_expression(subject, &path, helpers)?;
                    let path = path.merge(self.expression(subject));
                    self.derivative_loop(None, body, &[], path, helpers)?
                }
                Stmt::Switch { disc, cases, .. } => {
                    self.derivative_expression(disc, &path, helpers)?;
                    let branch = path.merge(self.expression(disc));
                    let mut exits = UniformityTaint::Uniform;
                    for case in cases {
                        let exit = self.loop_exit_taint(&case.body, branch.clone(), 0, 0);
                        exits = exits.merge(self.derivative_statements(
                            &case.body,
                            branch.clone().merge(exit),
                            helpers,
                        )?);
                    }
                    exits
                }
                Stmt::Block(body) => self.derivative_statements(body, path, helpers)?,
                _ => {
                    let mut exits = UniformityTaint::Uniform;
                    for child in stmt.children() {
                        match child {
                            HirChild::Expr(expr) => {
                                self.derivative_expression(expr, &path, helpers)?
                            }
                            HirChild::Stmt(stmt) => {
                                exits = exits.merge(self.derivative_statements(
                                    std::slice::from_ref(stmt),
                                    path.clone(),
                                    helpers,
                                )?);
                            }
                        }
                    }
                    exits
                }
            };
            returns = returns.merge(exits);
        }
        Ok(returns)
    }

    /// Returns the taint of one expression (K22, K40).
    ///
    /// A literal, a module constant, a `Uniform<T>` read, and `length()` of a binding are uniform.
    /// A builtin, a storage read, a variable read, and a helper result are non-uniform. A local
    /// takes the taint the collect pass recorded, and an unknown local is non-uniform.
    fn expression(&self, expr: &Expr) -> UniformityTaint {
        let expanded = expanded_call(self.emitter.module, expr);
        let expr = expanded.as_ref().unwrap_or(expr);
        match &expr.kind {
            ExprKind::Seq { effects, value } => {
                self.expressions(effects).merge(self.expression(value))
            }
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => UniformityTaint::Uniform,
            ExprKind::Local(name, _, _) => self.locals.get(name).cloned().unwrap_or_else(|| {
                UniformityTaint::NonUniform(format!("local or parameter `{name}`"))
            }),
            ExprKind::Global(name, _) => match self.emitter.globals.get(name) {
                Some(KernelGlobal {
                    kind: KernelGlobalKind::Constant(_),
                    ..
                }) => UniformityTaint::Uniform,
                _ => {
                    UniformityTaint::NonUniform(format!("global variable `{}`", name.source_name()))
                }
            },
            ExprKind::Field { obj, name } if matches!(&obj.kind, ExprKind::Local(param, _, _) if param == &self.emitter.invocation_param) => {
                UniformityTaint::NonUniform(format!(
                    "builtin `{}.{name}`",
                    self.emitter.invocation_param
                ))
            }
            ExprKind::AbsenceTest { value: operand, .. }
            | ExprKind::Unary { operand, .. }
            | ExprKind::Cast(operand) => self.expression(operand),
            ExprKind::Length(operand) => {
                if self.emitter.binding_root(operand).is_some() {
                    UniformityTaint::Uniform
                } else {
                    self.expression(operand)
                }
            }
            ExprKind::Field { obj, .. } => {
                if let Some(binding) = self.emitter.binding_ref(expr) {
                    UniformityTaint::NonUniform(format!("binding `{}`", binding.name))
                } else {
                    self.expression(obj)
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.expression(left).merge(self.expression(right))
            }
            ExprKind::Assign {
                op, target, value, ..
            } => {
                let value = self.expression(value);
                if op.is_some() {
                    self.expression(target).merge(value)
                } else {
                    assignment_target_taint(self, target).merge(value)
                }
            }
            ExprKind::Call {
                callee,
                args,
                reference_writes: _,
                box_fill: _,
            } => match callee {
                Callee::Func(name)
                    if function_declared_in(self.emitter.module, name, "typegpu.ts")
                        || function_declared_in(self.emitter.module, name, "typegpu-types.ts") =>
                {
                    self.expressions(args)
                }
                Callee::Func(name) => UniformityTaint::NonUniform(format!(
                    "helper result `{}`",
                    crate::base_name(name)
                )),
                Callee::Method { recv, name }
                    if args.is_empty()
                        && name.source_name() == "$"
                        && self
                            .emitter
                            .binding_ref(recv)
                            .is_some_and(|binding| binding.kind == BindingKind::Uniform) =>
                {
                    UniformityTaint::Uniform
                }
                Callee::Method { recv, name }
                    if args.is_empty()
                        && name.source_name() == "length"
                        && self.emitter.binding_root(recv).is_some() =>
                {
                    UniformityTaint::Uniform
                }
                Callee::Method { name, .. }
                    if self.fragment && declared_call(self.emitter.module, expr).is_some() =>
                {
                    UniformityTaint::NonUniform(format!("helper result `{}`", name.source_name()))
                }
                Callee::Method { recv, .. } => {
                    if let Some(binding) = self.emitter.binding_root(recv) {
                        UniformityTaint::NonUniform(format!("binding `{}`", binding.name))
                            .merge(self.expressions(args))
                    } else {
                        self.expression(recv).merge(self.expressions(args))
                    }
                }
                Callee::Math(_) => self.expressions(args),
                Callee::Value(value) => self.expression(value).merge(self.expressions(args)),
                _ => UniformityTaint::NonUniform("call result".to_owned()),
            },
            ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => self.expressions(args),
            ExprKind::DescriptorLit { fields, .. } => {
                self.expressions(&fields.iter().flatten().cloned().collect::<Vec<_>>())
            }
            ExprKind::Index { obj, index, .. } => {
                if let Some(binding) = self.emitter.binding_root(obj) {
                    UniformityTaint::NonUniform(format!("binding `{}`", binding.name))
                        .merge(self.expression(index))
                } else {
                    self.expression(obj).merge(self.expression(index))
                }
            }
            ExprKind::Cond { cond, then, els } => self
                .expression(cond)
                .merge(self.expression(then))
                .merge(self.expression(els)),
            ExprKind::EnumMember { .. } | ExprKind::Zero | ExprKind::Unassigned => {
                UniformityTaint::Uniform
            }
            _ => UniformityTaint::NonUniform("expression value".to_owned()),
        }
    }

    /// Returns the merged taint of a list of expressions.
    fn expressions(&self, expressions: &[Expr]) -> UniformityTaint {
        expressions
            .iter()
            .fold(UniformityTaint::Uniform, |taint, expr| {
                taint.merge(self.expression(expr))
            })
    }

    /// Merges `value` into the recorded taint of the local that `target` writes.
    ///
    /// A taint never falls back to uniform, so a local assigned once under a non-uniform condition
    /// stays non-uniform for the complete body.
    fn record_assignment(&mut self, target: &Expr, value: UniformityTaint) {
        let Some(name) = assigned_local(target) else {
            return;
        };
        let prior = self
            .locals
            .get(name)
            .cloned()
            .unwrap_or(UniformityTaint::Uniform);
        self.locals.insert(name.to_owned(), prior.merge(value));
    }

    /// Records one assignment expression's effect on its target local.
    ///
    /// `control` is the taint of the enclosing conditions, so an assignment under a non-uniform
    /// branch taints its target.
    fn collect_assignment(&mut self, expr: &Expr, control: UniformityTaint) {
        if let Some((condition, assignment, _)) = logical_assignment(expr) {
            self.collect_assignment(assignment, control.merge(self.expression(condition)));
            return;
        }
        let ExprKind::Assign {
            op, target, value, ..
        } = &expr.kind
        else {
            return;
        };
        let mut taint = self.expression(value).merge(control);
        if op.is_some() {
            taint = self.expression(target).merge(taint);
        } else {
            taint = assignment_target_taint(self, target).merge(taint);
        }
        self.record_assignment(target, taint);
    }

    /// Returns the taint of early exits from a loop body (K22, K40).
    ///
    /// `nested_loops` and `switches` count the statements between here and the loop, so only a
    /// `break` or a `continue` that targets this loop counts. A `for...of` body carries its own
    /// non-uniform control. The fragment check also counts returns from any nested loop.
    fn loop_exit_taint(
        &self,
        statements: &[Stmt],
        control: UniformityTaint,
        nested_loops: usize,
        switches: usize,
    ) -> UniformityTaint {
        let mut result = UniformityTaint::Uniform;
        for statement in statements {
            let candidate = match statement {
                Stmt::If {
                    cond, then, els, ..
                } => {
                    let branch = control.clone().merge(self.expression(cond));
                    let mut value =
                        self.loop_exit_taint(then, branch.clone(), nested_loops, switches);
                    if let Some(els) = els {
                        value =
                            value.merge(self.loop_exit_taint(els, branch, nested_loops, switches));
                    }
                    value
                }
                Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => self
                    .loop_exit_taint(
                        body,
                        control.clone().merge(self.expression(cond)),
                        nested_loops + 1,
                        switches,
                    ),
                Stmt::For { cond, body, .. } => self.loop_exit_taint(
                    body,
                    control.clone().merge(
                        cond.as_ref()
                            .map_or(UniformityTaint::Uniform, |expr| self.expression(expr)),
                    ),
                    nested_loops + 1,
                    switches,
                ),
                Stmt::ForOf { body, .. } | Stmt::GeneratorForOf { body, .. } => self
                    .loop_exit_taint(
                        body,
                        UniformityTaint::NonUniform("`for...of` control".to_owned()),
                        nested_loops + 1,
                        switches,
                    ),
                Stmt::Switch { disc, cases, .. } => {
                    let branch = control.clone().merge(self.expression(disc));
                    cases.iter().fold(UniformityTaint::Uniform, |value, case| {
                        value.merge(self.loop_exit_taint(
                            &case.body,
                            branch.clone(),
                            nested_loops,
                            switches + 1,
                        ))
                    })
                }
                Stmt::Block(body) => {
                    self.loop_exit_taint(body, control.clone(), nested_loops, switches)
                }
                Stmt::Using {
                    body, finalizer, ..
                } => self
                    .loop_exit_taint(body, control.clone(), nested_loops, switches)
                    .merge(finalizer.as_ref().map_or(UniformityTaint::Uniform, |body| {
                        self.loop_exit_taint(body, control.clone(), nested_loops, switches)
                    })),
                Stmt::Try { body, handler, .. } => self
                    .loop_exit_taint(body, control.clone(), nested_loops, switches)
                    .merge(self.loop_exit_taint(handler, control.clone(), nested_loops, switches)),
                Stmt::Return { .. } if self.fragment => control.clone(),
                Stmt::Break(_) if nested_loops == 0 && switches == 0 => control.clone(),
                Stmt::Continue(_) if nested_loops == 0 => control.clone(),
                _ => UniformityTaint::Uniform,
            };
            result = result.merge(candidate);
        }
        result
    }

    /// Taints every local that the loop writes with `taint`, and does nothing when it is uniform.
    ///
    /// A `break` or a `continue` under a non-uniform condition makes every local the loop writes
    /// non-uniform, because the iteration count then differs between invocations (K22).
    fn taint_loop_writes(&mut self, body: &[Stmt], step: &[Stmt], taint: UniformityTaint) {
        if taint == UniformityTaint::Uniform {
            return;
        }
        let mut written = BTreeSet::new();
        written_locals(body, &mut written);
        written_locals(step, &mut written);
        for name in written {
            let prior = self
                .locals
                .get(&name)
                .cloned()
                .unwrap_or(UniformityTaint::Uniform);
            self.locals.insert(name, prior.merge(taint.clone()));
        }
    }

    /// Records the taint of every local the statements write (K22).
    ///
    /// `control` is the taint of the enclosing conditions. A loop body repeats until no taint
    /// changes, because a later iteration can taint a local an earlier one read.
    fn collect_statements(&mut self, statements: &[Stmt], control: UniformityTaint) {
        for statement in statements {
            match statement {
                Stmt::Let { name, init, .. } => {
                    let value = self.expression(init).merge(control.clone());
                    let prior = self
                        .locals
                        .get(name)
                        .cloned()
                        .unwrap_or(UniformityTaint::Uniform);
                    self.locals.insert(name.clone(), prior.merge(value));
                }
                Stmt::Expr(expr) => self.collect_assignment(expr, control.clone()),
                Stmt::If {
                    cond, then, els, ..
                } => {
                    let branch = control.clone().merge(self.expression(cond));
                    self.collect_statements(then, branch.clone());
                    if let Some(els) = els {
                        self.collect_statements(els, branch);
                    }
                }
                Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => loop {
                    let before = self.locals.clone();
                    let body_control = control.clone().merge(self.expression(cond));
                    self.collect_statements(body, body_control.clone());
                    let exit = self.loop_exit_taint(body, body_control, 0, 0);
                    self.taint_loop_writes(body, &[], exit);
                    if self.locals == before {
                        break;
                    }
                },
                Stmt::For {
                    init,
                    cond,
                    step,
                    body,
                    ..
                } => {
                    if let Some(init) = init {
                        self.collect_statements(std::slice::from_ref(init), control.clone());
                    }
                    loop {
                        let before = self.locals.clone();
                        let condition = cond
                            .as_ref()
                            .map_or(UniformityTaint::Uniform, |expr| self.expression(expr));
                        let loop_control = control.clone().merge(condition);
                        self.collect_statements(body, loop_control.clone());
                        self.collect_statements(step, loop_control.clone());
                        let exit = self.loop_exit_taint(body, loop_control, 0, 0);
                        self.taint_loop_writes(body, step, exit);
                        if self.locals == before {
                            break;
                        }
                    }
                }
                Stmt::ForOf {
                    name,
                    subject,
                    body,
                    ..
                }
                | Stmt::GeneratorForOf {
                    name,
                    subject,
                    body,
                    ..
                } => {
                    let subject = self.expression(subject).merge(control.clone());
                    self.locals.insert(name.clone(), subject.clone());
                    self.collect_statements(body, subject.clone());
                    if self.fragment {
                        loop {
                            let before = self.locals.clone();
                            let exit = self.loop_exit_taint(body, subject.clone(), 0, 0);
                            self.taint_loop_writes(body, &[], exit);
                            self.collect_statements(body, subject.clone());
                            if self.locals == before {
                                break;
                            }
                        }
                    }
                }
                Stmt::Switch { disc, cases, .. } => {
                    let branch = control.clone().merge(self.expression(disc));
                    for case in cases {
                        let mut case_control = branch.clone();
                        if self.fragment {
                            case_control = case_control.merge(self.loop_exit_taint(
                                &case.body,
                                branch.clone(),
                                0,
                                0,
                            ));
                        }
                        self.collect_statements(&case.body, case_control);
                    }
                }
                Stmt::Block(body) => {
                    self.collect_statements(body, control.clone());
                }
                Stmt::Using {
                    body, finalizer, ..
                } => {
                    for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                        self.collect_statements(body, control.clone());
                    }
                }
                Stmt::Try { body, handler, .. } => {
                    self.collect_statements(body, control.clone());
                    self.collect_statements(handler, control.clone());
                }
                Stmt::Return { .. } | Stmt::Throw { .. } | Stmt::Break(_) | Stmt::Continue(_) => {}
            }
        }
    }

    /// Checks every barrier and every early exit against the recorded taints (K22).
    ///
    /// `control` is the taint of the enclosing conditions. `barrier_scope_allowed` is false inside
    /// a `switch` and a `for...of`, where a barrier is illegal whatever the taint. `targets` is
    /// the stack of enclosing loops and switches, so a `break` or a `continue` resolves to the
    /// statement it leaves.
    ///
    /// # Errors
    ///
    /// Returns a K22 diagnostic in three cases. A barrier runs under non-uniform control. A
    /// `return` precedes a barrier under a non-uniform taint. A `break` or a `continue` leaves a
    /// loop that holds a barrier, under non-uniform control.
    fn validate_statements(
        &self,
        statements: &[Stmt],
        control: UniformityTaint,
        barrier_scope_allowed: bool,
        targets: &mut Vec<UniformityTarget>,
    ) -> Result<(), Diagnostic> {
        for statement in statements {
            match statement {
                Stmt::Expr(expr) => {
                    if let Some(barrier) = barrier_call(self.emitter.module, expr) {
                        let reason = if barrier_scope_allowed {
                            control.reason()
                        } else {
                            Some("`switch` or `for...of` control")
                        };
                        if let Some(reason) = reason {
                            return Err(diagnostic(
                                "K22",
                                format!(
                                    "`{barrier}` barrier statement is under non-uniform {reason}"
                                ),
                                expr.pos.clone(),
                            ));
                        }
                    }
                }
                Stmt::Return { value, pos } => {
                    let before_later_barrier = self
                        .last_barrier
                        .is_some_and(|barrier| (pos.line, pos.col) < barrier);
                    let taint = control.clone().merge(
                        value
                            .as_ref()
                            .map_or(UniformityTaint::Uniform, |value| self.expression(value)),
                    );
                    let leaves_loop_with_barrier = taint.reason().is_some()
                        && targets.iter().rev().any(|target| {
                            matches!(target, UniformityTarget::Loop { has_barrier: true })
                        });
                    if before_later_barrier || leaves_loop_with_barrier {
                        let reason = taint.reason().unwrap_or("return path");
                        return Err(diagnostic(
                            "K22",
                            format!(
                                "`return` statement precedes a barrier with non-uniform {reason}"
                            ),
                            pos.clone(),
                        ));
                    }
                }
                Stmt::If {
                    cond, then, els, ..
                } => {
                    let branch = control.clone().merge(self.expression(cond));
                    self.validate_statements(then, branch.clone(), barrier_scope_allowed, targets)?;
                    if let Some(els) = els {
                        self.validate_statements(els, branch, barrier_scope_allowed, targets)?;
                    }
                }
                Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                    let loop_control = control.clone().merge(self.expression(cond));
                    targets.push(UniformityTarget::Loop {
                        has_barrier: contains_barrier(self.emitter.module, body),
                    });
                    let result = self.validate_statements(
                        body,
                        loop_control,
                        barrier_scope_allowed,
                        targets,
                    );
                    targets.pop();
                    result?;
                }
                Stmt::For { cond, body, .. } => {
                    let condition = cond
                        .as_ref()
                        .map_or(UniformityTaint::Uniform, |expr| self.expression(expr));
                    let loop_control = control.clone().merge(condition);
                    targets.push(UniformityTarget::Loop {
                        has_barrier: contains_barrier(self.emitter.module, body),
                    });
                    let result = self.validate_statements(
                        body,
                        loop_control,
                        barrier_scope_allowed,
                        targets,
                    );
                    targets.pop();
                    result?;
                }
                Stmt::ForOf { body, .. } | Stmt::GeneratorForOf { body, .. } => {
                    let loop_control = control
                        .clone()
                        .merge(UniformityTaint::NonUniform("`for...of` control".to_owned()));
                    targets.push(UniformityTarget::Loop {
                        has_barrier: contains_barrier(self.emitter.module, body),
                    });
                    let result = self.validate_statements(body, loop_control, false, targets);
                    targets.pop();
                    result?;
                }
                Stmt::Switch { disc, cases, .. } => {
                    let switch_control = control.clone().merge(self.expression(disc));
                    targets.push(UniformityTarget::Switch);
                    for case in cases {
                        self.validate_statements(
                            &case.body,
                            switch_control.clone(),
                            false,
                            targets,
                        )?;
                    }
                    targets.pop();
                }
                Stmt::Block(body) => {
                    self.validate_statements(
                        body,
                        control.clone(),
                        barrier_scope_allowed,
                        targets,
                    )?;
                }
                Stmt::Using {
                    body, finalizer, ..
                } => {
                    for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                        self.validate_statements(
                            body,
                            control.clone(),
                            barrier_scope_allowed,
                            targets,
                        )?;
                    }
                }
                Stmt::Try { body, handler, .. } => {
                    for statements in [body, handler] {
                        self.validate_statements(
                            statements,
                            control.clone(),
                            barrier_scope_allowed,
                            targets,
                        )?;
                    }
                }
                Stmt::Break(pos) => {
                    if matches!(
                        targets.last(),
                        Some(UniformityTarget::Loop { has_barrier: true })
                    ) {
                        if let Some(reason) = control.reason() {
                            return Err(diagnostic(
                                "K22",
                                format!(
                                    "`break` statement leaves a loop with a barrier under non-uniform {reason}"
                                ),
                                pos.clone(),
                            ));
                        }
                    }
                }
                Stmt::Continue(pos) => {
                    let loop_has_barrier = targets.iter().rev().find_map(|target| match target {
                        UniformityTarget::Loop { has_barrier } => Some(*has_barrier),
                        UniformityTarget::Switch => None,
                    });
                    if loop_has_barrier == Some(true) {
                        if let Some(reason) = control.reason() {
                            return Err(diagnostic(
                                "K22",
                                format!(
                                    "`continue` statement leaves a loop with a barrier under non-uniform {reason}"
                                ),
                                pos.clone(),
                            ));
                        }
                    }
                }
                Stmt::Let { .. } | Stmt::Throw { .. } => {}
            }
        }
        Ok(())
    }
}

/// Returns the root of an assignment target and the name of its first field, if present.
fn assignment_root(mut expr: &Expr) -> (&Expr, Option<&str>) {
    let mut field = None;
    loop {
        match &expr.kind {
            ExprKind::Field { obj, name } => {
                field = Some(name.as_str());
                expr = obj;
            }
            ExprKind::Index { obj, .. } => {
                field = None;
                expr = obj;
            }
            _ => return (expr, field),
        }
    }
}

/// Returns the local name at the root of an assignment target, and `None` for every other target.
fn assigned_local(expr: &Expr) -> Option<&str> {
    match &assignment_root(expr).0.kind {
        ExprKind::Local(name, _, _) => Some(name),
        _ => None,
    }
}

/// Adds the local that `expr` assigns to `out`, when `expr` is an assignment.
fn written_locals_expr(expr: &Expr, out: &mut BTreeSet<String>) {
    if let Some((_, assignment, _)) = logical_assignment(expr) {
        written_locals_expr(assignment, out);
        return;
    }
    if let ExprKind::Assign { target, .. } = &expr.kind {
        if let Some(name) = assigned_local(target) {
            out.insert(name.to_owned());
        }
    }
}

/// Collects every local that the statements assign, nested bodies included.
fn written_locals(statements: &[Stmt], out: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            Stmt::Expr(expr) => written_locals_expr(expr, out),
            Stmt::If { then, els, .. } => {
                written_locals(then, out);
                if let Some(els) = els {
                    written_locals(els, out);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::ForOf { body, .. }
            | Stmt::GeneratorForOf { body, .. } => {
                written_locals(body, out);
            }
            Stmt::For { step, body, .. } => {
                written_locals(body, out);
                written_locals(step, out);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    written_locals(&case.body, out);
                }
            }
            Stmt::Block(body) => written_locals(body, out),
            Stmt::Using {
                body, finalizer, ..
            } => {
                for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                    written_locals(body, out);
                }
            }
            Stmt::Try { body, handler, .. } => {
                written_locals(body, out);
                written_locals(handler, out);
            }
            _ => {}
        }
    }
}

/// Returns the taint that an assignment target contributes, apart from the assigned value (K22).
///
/// A plain write replaces the local's value, so the target's own place is uniform. An index
/// expression still contributes the index's taint, because it decides which element the write
/// reaches.
fn assignment_target_taint(
    validator: &UniformityValidator<'_, '_>,
    target: &Expr,
) -> UniformityTaint {
    match &target.kind {
        ExprKind::Local(_, _, _) => UniformityTaint::Uniform,
        ExprKind::Field { obj, .. } => assignment_target_taint(validator, obj),
        ExprKind::Index { obj, index, .. } => {
            assignment_target_taint(validator, obj).merge(validator.expression(index))
        }
        _ => UniformityTaint::Uniform,
    }
}

/// Reports whether the statements hold a barrier call at any depth (K22).
fn contains_barrier(module: &Module, statements: &[Stmt]) -> bool {
    statements.iter().any(|statement| match statement {
        Stmt::Expr(expr) => barrier_call(module, expr).is_some(),
        Stmt::If { then, els, .. } => {
            contains_barrier(module, then)
                || els
                    .as_ref()
                    .is_some_and(|statements| contains_barrier(module, statements))
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::For { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::GeneratorForOf { body, .. } => contains_barrier(module, body),
        Stmt::Switch { cases, .. } => cases
            .iter()
            .any(|case| contains_barrier(module, &case.body)),
        Stmt::Block(body) => contains_barrier(module, body),
        Stmt::Using {
            body, finalizer, ..
        } => {
            contains_barrier(module, body)
                || finalizer
                    .as_ref()
                    .is_some_and(|body| contains_barrier(module, body))
        }
        Stmt::Try { body, handler, .. } => {
            contains_barrier(module, body) || contains_barrier(module, handler)
        }
        _ => false,
    })
}

/// Returns the line and column of the last barrier in the statements, at any depth (K22).
///
/// A `return` before that position ends some invocations while others reach the barrier, which
/// the check rejects.
fn last_barrier_position(module: &Module, statements: &[Stmt]) -> Option<(u32, u32)> {
    let mut last = None;
    for statement in statements {
        let candidate = match statement {
            Stmt::Expr(expr) if barrier_call(module, expr).is_some() => {
                Some((expr.pos.line, expr.pos.col))
            }
            Stmt::If { then, els, .. } => last_barrier_position(module, then)
                .into_iter()
                .chain(
                    els.as_ref()
                        .and_then(|statements| last_barrier_position(module, statements)),
                )
                .max(),
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForOf { body, .. }
            | Stmt::GeneratorForOf { body, .. } => last_barrier_position(module, body),
            Stmt::Switch { cases, .. } => cases
                .iter()
                .filter_map(|case| last_barrier_position(module, &case.body))
                .max(),
            Stmt::Block(body) => last_barrier_position(module, body),
            Stmt::Using {
                body, finalizer, ..
            } => last_barrier_position(module, body)
                .into_iter()
                .chain(
                    finalizer
                        .as_ref()
                        .and_then(|body| last_barrier_position(module, body)),
                )
                .max(),
            Stmt::Try { body, handler, .. } => last_barrier_position(module, body)
                .into_iter()
                .chain(last_barrier_position(module, handler))
                .max(),
            _ => None,
        };
        last = last.into_iter().chain(candidate).max();
    }
    last
}

/// Returns the symbols of the functions that the body and its default arguments call.
fn called_functions(module: &Module, function: &Function) -> Result<BTreeSet<Symbol>, Diagnostic> {
    let mut calls = BTreeSet::new();
    for stmt in &function.body {
        visit_call_expressions(module, HirChild::Stmt(stmt), &mut Vec::new(), &mut |expr| {
            validate_call_defaults(module, expr)?;
            match &expr.kind {
                ExprKind::Call {
                    callee: Callee::Func(name),
                    args: _,
                    reference_writes: _,
                    box_fill: _,
                } => {
                    calls.insert(name.clone());
                }
                ExprKind::Call {
                    callee: Callee::Method { recv, .. },
                    args: _,
                    reference_writes: _,
                    box_fill: _,
                } => {
                    if let Type::Class(id) = recv.ty {
                        if let Some((method, _)) = declared_call(module, expr) {
                            if let Some(class) = module.classes.get(id.0) {
                                calls.insert(method_symbol(class, method));
                            }
                        }
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    Ok(calls)
}

/// Appends the declaration symbol of the schema class that `ty` names to `out`, once, in
/// first-use order (K14).
///
/// A library class carries its own WGSL spelling and declares no struct, so it never enters.
/// `seen` holds the symbols already appended.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn collect_schema_type(
    module: &Module,
    ty: &Type,
    seen: &mut BTreeSet<Symbol>,
    out: &mut Vec<Symbol>,
    pos: &Pos,
) -> Result<(), Diagnostic> {
    match ty {
        Type::Class(id) => {
            let class = crate::class(module, id.0, "kernel::collect_schema_type", pos)?;
            if class.is_value
                && registered_library(module, &class.pos.file) != Some("typegpu-types.ts")
                && registered_library(module, &class.pos.file) != Some("typegpu.ts")
                && seen.insert(class.symbol.clone())
            {
                out.push(class.symbol.clone());
            }
        }
        Type::FixedArray(item, _) => collect_schema_type(module, item, seen, out, pos)?,
        _ => {}
    }

    Ok(())
}

/// Appends the schema classes that `expr` and its sub-expressions carry, in first-use order.
///
/// Every expression carries its own type, so the walk reads the type first and then descends.
///
/// # Errors
///
/// Returns the internal diagnostics of `collect_schema_type`.
fn collect_schema_expr(
    module: &Module,
    expr: &Expr,
    seen: &mut BTreeSet<Symbol>,
    out: &mut Vec<Symbol>,
) -> Result<(), Diagnostic> {
    let expanded = expanded_call(module, expr);
    let expr = expanded.as_ref().unwrap_or(expr);
    collect_schema_type(module, &expr.ty, seen, out, &expr.pos)?;
    match &expr.kind {
        ExprKind::Seq { effects, value } => {
            for item in effects.iter().chain(std::iter::once(value.as_ref())) {
                collect_schema_expr(module, item, seen, out)?;
            }
        }
        ExprKind::AbsenceTest { value: operand, .. }
        | ExprKind::Unary { operand, .. }
        | ExprKind::Cast(operand)
        | ExprKind::Length(operand)
        | ExprKind::Field { obj: operand, .. } => {
            collect_schema_expr(module, operand, seen, out)?;
        }
        ExprKind::Binary { left, right, .. } => {
            collect_schema_expr(module, left, seen, out)?;
            collect_schema_expr(module, right, seen, out)?;
        }
        ExprKind::Assign { target, value, .. } => {
            collect_schema_expr(module, target, seen, out)?;
            collect_schema_expr(module, value, seen, out)?;
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            if let Callee::Value(value) = callee {
                collect_schema_expr(module, value, seen, out)?;
            }
            if let Callee::Method { recv, .. } = callee {
                collect_schema_expr(module, recv, seen, out)?;
            }
            for arg in args {
                collect_schema_expr(module, arg, seen, out)?;
            }
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => {
            for arg in args {
                collect_schema_expr(module, arg, seen, out)?;
            }
        }
        ExprKind::DescriptorLit { fields, .. } => {
            for field in fields.iter().flatten() {
                collect_schema_expr(module, field, seen, out)?;
            }
        }
        ExprKind::Index { obj, index, .. } => {
            collect_schema_expr(module, obj, seen, out)?;
            collect_schema_expr(module, index, seen, out)?;
        }
        ExprKind::Cond { cond, then, els } => {
            collect_schema_expr(module, cond, seen, out)?;
            collect_schema_expr(module, then, seen, out)?;
            collect_schema_expr(module, els, seen, out)?;
        }
        ExprKind::Template(parts) => {
            for part in parts {
                if let subscript_compiler::hir::TplPart::Expr(value) = part {
                    collect_schema_expr(module, value, seen, out)?;
                }
            }
        }
        ExprKind::Lambda { body, .. } => {
            for stmt in body {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        _ => {}
    }

    Ok(())
}

/// Appends the schema classes that one statement carries, its declared types included.
///
/// # Errors
///
/// Returns the internal diagnostics of `collect_schema_type`.
fn collect_schema_stmt(
    module: &Module,
    stmt: &Stmt,
    seen: &mut BTreeSet<Symbol>,
    out: &mut Vec<Symbol>,
) -> Result<(), Diagnostic> {
    match stmt {
        Stmt::Let { ty, init, .. } => {
            collect_schema_type(module, ty, seen, out, &init.pos)?;
            collect_schema_expr(module, init, seen, out)?;
        }
        Stmt::Expr(expr) => collect_schema_expr(module, expr, seen, out)?,
        Stmt::Return {
            value: Some(value), ..
        } => collect_schema_expr(module, value, seen, out)?,
        Stmt::Return { value: None, .. } => {}
        Stmt::If {
            cond, then, els, ..
        } => {
            collect_schema_expr(module, cond, seen, out)?;
            for stmt in then {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
            if let Some(els) = els {
                for stmt in els {
                    collect_schema_stmt(module, stmt, seen, out)?;
                }
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            collect_schema_expr(module, cond, seen, out)?;
            for stmt in body {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            if let Some(init) = init {
                collect_schema_stmt(module, init, seen, out)?;
            }
            if let Some(cond) = cond {
                collect_schema_expr(module, cond, seen, out)?;
            }
            for item in step {
                collect_schema_stmt(module, item, seen, out)?;
            }
            for stmt in body {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::ForOf {
            ty, subject, body, ..
        }
        | Stmt::GeneratorForOf {
            ty, subject, body, ..
        } => {
            collect_schema_type(module, ty, seen, out, &subject.pos)?;
            collect_schema_expr(module, subject, seen, out)?;
            for stmt in body {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::Switch { disc, cases, .. } => {
            collect_schema_expr(module, disc, seen, out)?;
            for stmt in cases.iter().flat_map(|case| &case.body) {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::Block(body) => {
            for stmt in body {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::Using {
            body, finalizer, ..
        } => {
            for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                for stmt in body {
                    collect_schema_stmt(module, stmt, seen, out)?;
                }
            }
        }
        Stmt::Try { body, handler, .. } => {
            for stmt in body.iter().chain(handler) {
                collect_schema_stmt(module, stmt, seen, out)?;
            }
        }
        Stmt::Throw { value, .. } => collect_schema_expr(module, value, seen, out)?,
        Stmt::Break(_) | Stmt::Continue(_) => {}
    }

    Ok(())
}

/// Returns the declaration symbols of the schema classes that one compute pipeline's WGSL module
/// declares.
///
/// The order is first use: the bindings, then the reached globals, then the helper signatures
/// and bodies. K14 fixes that order for the emitted structs.
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in the call graph. A reached global with no WGSL form
/// gives a K19 or K20 diagnostic.
pub(crate) fn referenced_schema_classes(
    module: &Module,
    pipeline: &Pipeline,
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<Symbol>, Diagnostic> {
    let kernel = function(module, &pipeline.entry).ok_or_else(|| {
        generator_diagnostic(
            "the kernel disappeared from typed HIR",
            pipeline.pos.clone(),
        )
    })?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for layout in &pipeline.layouts {
        for binding in &layout.bindings {
            collect_schema_type(module, &binding.item_ty, &mut seen, &mut out, &binding.pos)?;
        }
    }
    for global in kernel_globals(module, kernel, shells)? {
        collect_schema_type(module, &global.ty, &mut seen, &mut out, &global.pos)?;
    }
    for name in dependencies(module, kernel, shells)? {
        let helper = function(module, &name).ok_or_else(|| {
            generator_diagnostic("a helper disappeared from typed HIR", pipeline.pos.clone())
        })?;
        for param in &helper.params {
            collect_schema_type(module, &param.ty, &mut seen, &mut out, &param.pos)?;
        }
        collect_schema_type(module, &helper.ret, &mut seen, &mut out, &helper.pos)?;
        if !crate::shell::function_is_shell(shells, &name) {
            for stmt in &helper.body {
                collect_schema_stmt(module, stmt, &mut seen, &mut out)?;
            }
        }
    }
    for stmt in &kernel.body {
        collect_schema_stmt(module, stmt, &mut seen, &mut out)?;
    }
    Ok(out)
}

/// Orders callee symbols by source name, then by symbol.
///
/// The emitted helper order then follows the author's names and not the checker's module
/// identities (K14).
fn source_order(symbols: BTreeSet<Symbol>) -> Vec<Symbol> {
    let mut ordered = symbols
        .into_iter()
        .map(|symbol| (symbol.source_name(), symbol))
        .collect::<Vec<_>>();
    ordered.sort();
    ordered.into_iter().map(|(_, symbol)| symbol).collect()
}

/// Rejects two program declarations that one WGSL module would declare under one name (K14).
///
/// # Errors
///
/// Returns a K14 diagnostic that names the shared source name.
fn validate_unique_sources(
    module: &Module,
    names: &ModuleNames,
    globals: &[KernelGlobal],
    structs: &[&Schema],
    layouts: &[crate::pipeline::Layout],
    interface_names: &[(&str, &Symbol)],
    pos: &Pos,
) -> Result<(), Diagnostic> {
    let mut owners = BTreeMap::new();
    let declarations = globals
        .iter()
        .map(|global| (&global.name, &global.symbol, &global.pos));
    let helpers = names
        .functions
        .iter()
        .filter(|(symbol, _)| !names.specializations.contains_key(*symbol))
        .map(|(symbol, name)| {
            (
                name,
                symbol,
                function(module, symbol).map_or(pos, |helper| &helper.pos),
            )
        });
    let collision = |name: &str| {
        diagnostic(
            "K14",
            format!("two program declarations share the source name `{name}` in one WGSL module"),
            pos.clone(),
        )
    };
    for (name, symbol, origin) in helpers.chain(declarations) {
        let alias = names.functions.contains_key(symbol) && *name != helper_name(symbol);
        if let Some((previous, previous_pos, previous_alias)) =
            owners.insert(mapping::ident(name), (symbol, origin, alias))
        {
            if previous != symbol {
                if alias {
                    return Err(alias_collision(
                        &symbol.source_name(),
                        &subscript_compiler::module_key(&origin.file),
                        previous_pos,
                    ));
                }
                if previous_alias {
                    return Err(alias_collision(
                        &previous.source_name(),
                        &subscript_compiler::module_key(&previous_pos.file),
                        origin,
                    ));
                }
                return Err(collision(name));
            }
        }
    }
    let classes = structs
        .iter()
        .map(|s| (s.struct_name.as_str(), &s.symbol))
        .chain(interface_names.iter().copied())
        .filter_map(|(name, symbol)| {
            module
                .classes
                .iter()
                .find(|class| &class.symbol == symbol)
                .map(|class| (name, class))
        })
        .collect::<Vec<_>>();
    let class_aliases: BTreeMap<_, _> = classes
        .iter()
        .copied()
        .filter(|(name, class)| *name != class.name)
        .map(|(name, class)| (mapping::ident(name), class))
        .collect();
    let check_class_alias = |name: &str, origin: &Pos| {
        if let Some(class) = class_aliases.get(name) {
            if class.pos != *origin {
                return Err(crate::class_collision(
                    &class.name,
                    &class.pos,
                    origin,
                    "the struct alias collides in WGSL",
                ));
            }
        }
        Ok(())
    };
    for (name, (_, origin, _)) in &owners {
        check_class_alias(name, origin)?;
    }
    if let Some(raw) = names.raw_declarations {
        for name in &raw.names {
            check_class_alias(name, &raw.pos)?;
        }
    }
    let bindings = layouts
        .iter()
        .flat_map(|layout| {
            layout.bindings.iter().filter(|binding| {
                !names
                    .binding_aliases
                    .contains_key(&(layout.group, binding.index))
            })
        })
        .map(|binding| (binding.name.as_str(), &binding.pos));
    let classes = classes.iter().map(|&(name, class)| (name, &class.pos));
    for (name, origin) in classes.chain(bindings) {
        let emitted = mapping::ident(name);
        check_class_alias(&emitted, origin)?;
        if let Some((symbol, helper_pos, alias)) = owners.get(&emitted) {
            if *alias {
                return Err(alias_collision(
                    &symbol.source_name(),
                    &subscript_compiler::module_key(&helper_pos.file),
                    origin,
                ));
            }
            return Err(collision(name));
        }
    }
    Ok(())
}

/// Returns the functions that one kernel's call graph reaches, in dependency order (K2).
///
/// A callee precedes its caller, so the emitter writes each helper after the helpers it calls. A
/// shell is a leaf: the emitter never walks its subscript body (K29). A library function is not
/// GPU code and does not enter.
///
/// # Errors
///
/// Returns a K2 diagnostic that names the cycle when the graph is not acyclic.
fn dependencies(
    module: &Module,
    kernel: &Function,
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<Symbol>, Diagnostic> {
    /// Visits one function and appends it after the functions it calls. `stack` holds the current
    /// path, which detects a cycle, and `done` holds the functions already appended.
    fn visit(
        module: &Module,
        name: &Symbol,
        shells: &crate::shell::ShellProgram,
        stack: &mut Vec<Symbol>,
        done: &mut BTreeSet<Symbol>,
        order: &mut Vec<Symbol>,
        pos: &Pos,
    ) -> Result<(), Diagnostic> {
        if done.contains(name) {
            return Ok(());
        }
        if crate::shell::function_is_shell(shells, name) {
            done.insert(name.clone());
            order.push(name.clone());
            return Ok(());
        }
        if let Some(start) = stack.iter().position(|item| item == name) {
            let mut cycle = stack
                .iter()
                .skip(start)
                .map(|item| item.source_name())
                .collect::<Vec<_>>();
            cycle.push(name.source_name());
            return Err(diagnostic(
                "K2",
                format!("recursive helper cycle: {}", cycle.join(" -> ")),
                pos.clone(),
            ));
        }
        let Some(function) = function(module, name) else {
            return Ok(());
        };
        // Specialized derivatives can have a call-site position. Skip their host trap bodies.
        if matches!(
            registered_library(module, &function.pos.file),
            Some("typegpu-types.ts" | "typegpu.ts")
        ) || derivative_builtin(module, name).is_some()
        {
            return Ok(());
        }
        stack.push(name.clone());
        let calls = called_functions(module, function)?;
        for called in source_order(calls) {
            visit(module, &called, shells, stack, done, order, &function.pos)?;
        }
        stack.pop();
        done.insert(name.clone());
        order.push(name.clone());
        Ok(())
    }
    let calls = called_functions(module, kernel)?;
    let mut order = Vec::new();
    let mut done = BTreeSet::new();
    for called in source_order(calls) {
        visit(
            module,
            &called,
            shells,
            &mut Vec::new(),
            &mut done,
            &mut order,
            &kernel.pos,
        )?;
    }
    Ok(order)
}

/// Returns the `@builtin` parameter declaration of one invocation field (PI4, RN3).
///
/// An entry point declares the parameters its body reads and no other. A name outside the set
/// gives the empty string.
fn builtin_parameter(name: &str) -> &'static str {
    match name {
        "globalId" => "@builtin(global_invocation_id) globalId: vec3<u32>",
        "localId" => "@builtin(local_invocation_id) localId: vec3<u32>",
        "workgroupId" => "@builtin(workgroup_id) workgroupId: vec3<u32>",
        "numWorkgroups" => "@builtin(num_workgroups) numWorkgroups: vec3<u32>",
        "localIndex" => "@builtin(local_invocation_index) localIndex: u32",
        "vertexIndex" => "@builtin(vertex_index) vertexIndex: u32",
        "instanceIndex" => "@builtin(instance_index) instanceIndex: u32",
        "frontFacing" => "@builtin(front_facing) frontFacing: bool",
        _ => "",
    }
}

/// Returns every name the emitted module declares at module scope, in emitted spelling (K14).
///
/// The set is fixed before any body is emitted, so a local that collides with one of these names
/// gains a `_` and shadows nothing. The builtin parameter names join the set, because an entry
/// point declares them beside the module declarations.
fn module_scope_names<'a>(
    module: &Module,
    functions: BTreeMap<Symbol, String>,
    structs: &[&Schema],
    layouts: &[crate::pipeline::Layout],
    globals: &[KernelGlobal],
    interface_names: &[(&str, &Symbol)],
    raw_declarations: Option<&'a crate::shell::Declarations>,
) -> ModuleNames<'a> {
    let mut names = structs
        .iter()
        .map(|schema| mapping::ident(&schema.struct_name))
        .collect::<BTreeSet<_>>();
    let shared = crate::pipeline::shared_binding_fields(layouts);
    names.extend(interface_names.iter().map(|(name, _)| mapping::ident(name)));
    names.extend(
        layouts
            .iter()
            .flat_map(|layout| &layout.bindings)
            .filter(|binding| !shared.contains(binding.name.as_str()))
            .map(|binding| mapping::ident(&binding.name)),
    );
    names.extend(globals.iter().map(|global| mapping::ident(&global.name)));
    names.extend(functions.iter().filter_map(|(symbol, name)| {
        let specialized = function(module, symbol).is_some_and(|helper| {
            helper
                .params
                .iter()
                .any(|param| binding_parameter_kind(module, &param.ty).is_some())
        });
        (!specialized).then(|| mapping::ident(name))
    }));
    names.extend(
        raw_declarations
            .into_iter()
            .flat_map(|raw| raw.names.iter().cloned()),
    );
    names.extend(
        [
            "globalId",
            "localId",
            "workgroupId",
            "numWorkgroups",
            "localIndex",
            "vertexIndex",
            "instanceIndex",
            "frontFacing",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    let mut binding_aliases = BTreeMap::new();
    for layout in layouts {
        for binding in &layout.bindings {
            if shared.contains(binding.name.as_str()) {
                let mut name = mapping::ident(&format!("{}_{}", binding.name, layout.group));
                while !names.insert(name.clone()) {
                    name.push('_');
                }
                binding_aliases.insert((layout.group, binding.index), name);
            }
        }
    }
    ModuleNames {
        binding_aliases,
        raw_declarations,
        reserved: names,
        functions,
        specializations: BTreeMap::new(),
    }
}

fn validate_helper_signature(
    module: &Module,
    helper: &Function,
    symbol: &Symbol,
    layouts: &[crate::pipeline::Layout],
) -> Result<(), Diagnostic> {
    if helper.is_async || helper.is_generator {
        return Err(diagnostic(
            "K2",
            format!("helper `{}` is async or a generator", symbol.source_name()),
            helper.pos.clone(),
        ));
    }
    for param in &helper.params {
        if let Some(kind) = binding_parameter_kind(module, &param.ty) {
            if kind == BindingKind::MutStorage {
                return Err(diagnostic(
                    "K37",
                    format!(
                        "binding parameter `{}` of `{}` cannot have type MutStorage",
                        param.name, helper.name
                    ),
                    param.pos.clone(),
                ));
            }
            if receiver_class(module, helper).is_some()
                || symbol.full_text().starts_with("[[identity:class:")
                || local_function_identity(symbol).is_some()
            {
                return Err(diagnostic(
                    "K37",
                    format!(
                        "binding parameter `{}` of `{}` requires a module-level helper function",
                        param.name, helper.name
                    ),
                    param.pos.clone(),
                ));
            }
            continue;
        }
        let takes_layout = crate::pipeline::class_symbol(module, &param.ty)
            .is_some_and(|symbol| layouts.iter().any(|layout| layout.symbol == *symbol));
        if takes_layout
            || matches!(
                class_name(module, &param.ty),
                Some("ComputeInvocation" | "VertexInvocation" | "FragmentInvocation")
            )
        {
            return Err(diagnostic(
                "K2",
                format!(
                    "helper `{}` takes a layout class or invocation class",
                    symbol.source_name()
                ),
                param.pos.clone(),
            ));
        }
        wgsl_type(module, &param.ty, &param.pos)?;
    }
    Ok(())
}

type HelperSpecializations = BTreeMap<Symbol, BTreeMap<String, Vec<BindingRef>>>;

fn prepare_helpers<'a>(
    module: &'a Module,
    dependencies: &'a [Symbol],
    layouts: &[crate::pipeline::Layout],
    shells: &crate::shell::ShellProgram,
    pos: &Pos,
) -> Result<Vec<(&'a Symbol, &'a Function)>, Diagnostic> {
    let mut helpers = Vec::new();
    for symbol in dependencies {
        if crate::shell::function_is_shell(shells, symbol) {
            continue;
        }
        let helper = function(module, symbol).ok_or_else(|| {
            generator_diagnostic(
                format!(
                    "helper `{}` disappeared from typed HIR",
                    symbol.source_name()
                ),
                pos.clone(),
            )
        })?;
        validate_statement_subset(&helper.body)?;
        validate_helper_signature(module, helper, symbol, layouts)?;
        helpers.push((symbol, helper));
    }
    Ok(helpers)
}

/// Records the binding arguments at calls and checks each use of a binding parameter.
fn collect_binding_calls(
    module: &Module,
    caller: &Function,
    scope: &BindingScope,
    names: &ModuleNames,
    calls: &mut HelperSpecializations,
) -> Result<(), Diagnostic> {
    let mut allowed = BTreeSet::new();
    for stmt in &caller.body {
        visit_call_expressions(module, HirChild::Stmt(stmt), &mut Vec::new(), &mut |expr| {
            match &expr.kind {
                ExprKind::Call {
                    callee: Callee::Func(symbol),
                    args,
                    ..
                } => {
                    if let Some((helper, _)) = declared_call(module, expr) {
                        let bindings = scope.call_bindings(module, helper, args)?;
                        if !bindings.is_empty() {
                            let name = names.specialized_name(
                                symbol,
                                bindings.iter().map(|(_, binding)| binding),
                            );
                            let instances = calls.entry(symbol.clone()).or_default();
                            if let Some(prior) = instances.get(&name) {
                                if prior
                                    .iter()
                                    .map(|binding| &binding.name)
                                    .ne(bindings.iter().map(|(_, binding)| &binding.name))
                                {
                                    return Err(diagnostic(
                                        "K14",
                                        format!("specialized helper `{name}` collides with another WGSL declaration"),
                                        expr.pos.clone(),
                                    ));
                                }
                            } else {
                                instances.insert(
                                    name,
                                    bindings
                                        .iter()
                                        .map(|(_, binding)| binding.clone())
                                        .collect(),
                                );
                            }
                            allowed.extend(
                                bindings.into_iter().map(|(arg, _)| std::ptr::from_ref(arg)),
                            );
                        }
                    }
                }
                ExprKind::Call {
                    callee: Callee::Method { recv, name },
                    args,
                    ..
                } => {
                    let receiver = scope.resolve(recv).map(|binding| binding.kind);
                    let method = name.source_name();
                    let call = (receiver, method.as_str(), args.as_slice());
                    if matches!(
                        call,
                        (Some(BindingKind::Texture(_, _)), _, _)
                            | (Some(BindingKind::Uniform), "$", [])
                            | (Some(BindingKind::Storage), "length", [])
                            | (Some(BindingKind::Storage), "get", [_])
                    ) {
                        allowed.insert(std::ptr::from_ref(recv.as_ref()));
                    }
                    if let (
                        Some(BindingKind::Texture(_, _)),
                        "sample" | "sampleLevel" | "sampleGrad" | "sampleCompare"
                        | "sampleCompareLevel",
                        [sampler, ..],
                    ) = call
                    {
                        if scope.resolve(sampler).is_some_and(|binding| {
                            matches!(
                                binding.kind,
                                BindingKind::Sampler | BindingKind::ComparisonSampler
                            )
                        }) {
                            allowed.insert(std::ptr::from_ref(sampler));
                        }
                    }
                }
                ExprKind::Index { obj, .. }
                    if scope
                        .resolve(obj)
                        .is_some_and(|binding| binding.kind == BindingKind::Storage) =>
                {
                    allowed.insert(std::ptr::from_ref(obj.as_ref()));
                }
                ExprKind::Local(name, ..)
                    if scope.resolve(expr).is_some()
                        && !allowed.contains(&std::ptr::from_ref(expr)) =>
                {
                    return Err(diagnostic(
                        "K37",
                        format!("binding parameter `{name}` of `{}` must be read through its binding wrapper or passed to a helper", caller.name),
                        expr.pos.clone(),
                    ));
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Resolves each helper instance before the emitter selects names for parameters and locals.
fn specialize_helpers(
    module: &Module,
    kernels: &[&Function],
    helpers: &[(&Symbol, &Function)],
    layouts: &[crate::pipeline::Layout],
    names: &mut ModuleNames,
) -> Result<(), Diagnostic> {
    if !helpers.iter().any(|(_, helper)| {
        helper
            .params
            .iter()
            .any(|param| binding_parameter_kind(module, &param.ty).is_some())
    }) {
        return Ok(());
    }
    let mut calls = HelperSpecializations::new();
    for kernel in kernels {
        let scope = BindingScope::entry(layouts, kernel, names);
        collect_binding_calls(module, kernel, &scope, names, &mut calls)?;
    }
    for &(symbol, helper) in helpers.iter().rev() {
        if let Some(instances) = calls.remove(symbol) {
            for (name, bindings) in &instances {
                if !names.reserved.insert(name.clone()) {
                    return Err(diagnostic(
                        "K14",
                        format!(
                            "specialized helper `{name}` collides with another WGSL declaration"
                        ),
                        helper.pos.clone(),
                    ));
                }
                let scope = BindingScope::helper(module, helper, bindings);
                collect_binding_calls(module, helper, &scope, names, &mut calls)?;
            }
            names.specializations.insert(symbol.clone(), instances);
        } else {
            collect_binding_calls(module, helper, &BindingScope::default(), names, &mut calls)?;
        }
    }
    Ok(())
}

fn emit_helpers(
    module: &Module,
    helpers: &[(&Symbol, &Function)],
    globals: &[KernelGlobal],
    names: &ModuleNames,
    fragment_only: impl Fn(&Symbol) -> bool,
) -> Result<String, Diagnostic> {
    let mut out = String::new();
    for &(symbol, helper) in helpers {
        let mut emit = |name: &str, bindings: &[BindingRef]| {
            let mut emitter = Emitter::helper(module, helper, globals, names, bindings);
            if fragment_only(symbol) {
                emitter.invocation_kind = InvocationKind::Fragment;
            }
            emitter.emit_helper(helper, name, &mut out)
        };
        if let Some(instances) = names.specializations.get(symbol) {
            for (name, bindings) in instances {
                emit(name, bindings)?;
            }
        } else {
            emit(&mapping::ident(&names.function_name(symbol)), &[])?;
        }
    }
    Ok(out)
}

/// Returns the one-based line number that the next appended character starts on.
fn next_line(out: &str) -> u32 {
    out.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1
}

/// Appends author WGSL and records its line range under `label` (K31).
///
/// The harness reads the ranges to attribute a `naga` error to the shell or to the declarations.
/// A line outside every range stays a generator defect (K15).
fn append_recorded_text(out: &mut String, text: &str, label: String, spans: &mut Vec<WgslSpan>) {
    let start_line = next_line(out);
    out.push_str(text);
    if !text.ends_with('\n') {
        out.push('\n');
    }
    let end_line = next_line(out).saturating_sub(1).max(start_line);
    spans.push(WgslSpan {
        label,
        start_line,
        end_line,
    });
}

/// Emits one WGSL shell: the `fn` line from the typed signature and the author body (K29).
///
/// The body keeps its own relative indentation. The generator removes the common leading
/// blankspace of the non-empty lines and adds one level. A body inside a template literal then
/// lands at the function's indent.
///
/// # Errors
///
/// Returns the K29 diagnostics of `validate_signature`, and the diagnostics of `wgsl_type` for a
/// parameter or a return type outside the kernel value set.
fn emit_shell(
    module: &Module,
    shell: &crate::shell::Shell,
    layouts: &[crate::pipeline::Layout],
    out: &mut String,
    spans: &mut Vec<WgslSpan>,
) -> Result<(), Diagnostic> {
    let function = crate::shell::validate_signature(module, shell, layouts)?;
    let params = function
        .params
        .iter()
        .map(|param| {
            Ok(format!(
                "{}: {}",
                mapping::ident(&param.name),
                wgsl_type(module, &param.ty, &param.pos)?
            ))
        })
        .collect::<Result<Vec<_>, Diagnostic>>()?;
    let result = if function.ret == Type::Void {
        String::new()
    } else {
        format!(" -> {}", wgsl_type(module, &function.ret, &function.pos)?)
    };
    out.push_str(&format!(
        "fn {}({}){result} {{\n",
        mapping::ident(&shell.name),
        params.join(", ")
    ));
    let lines = shell.body.split('\n').collect::<Vec<_>>();
    let common_indent = lines
        .iter()
        .filter_map(|line| {
            let line = line.trim_end_matches(crate::shell::is_wgsl_blankspace);
            (!line.is_empty()).then(|| {
                line.chars()
                    .take_while(|ch| crate::shell::is_wgsl_blankspace(*ch))
                    .count()
            })
        })
        .min()
        .unwrap_or(0);
    let mut body = String::new();
    for line in lines {
        let line = line.trim_end_matches(crate::shell::is_wgsl_blankspace);
        let start = line
            .char_indices()
            .nth(common_indent)
            .map_or(line.len(), |(index, _)| index);
        let line = line.get(start..).ok_or_else(|| {
            crate::internal("kernel::emit_shell", "invalid indent boundary", &shell.pos)
        })?;
        if line.is_empty() {
            body.push('\n');
            continue;
        }
        body.push_str("  ");
        body.push_str(line);
        body.push('\n');
    }
    append_recorded_text(out, &body, format!("shell {}", shell.name), spans);
    out.push_str("}\n\n");
    Ok(())
}

/// Rejects fragment-only calls reached by a compute or vertex entry (K38, K40).
fn reject_fragment_only_reach(
    module: &Module,
    entry: &Function,
    stage: &str,
    dependencies: &[Symbol],
    shells: &crate::shell::ShellProgram,
) -> Result<(), Diagnostic> {
    let helpers = dependencies
        .iter()
        .filter(|symbol| !crate::shell::function_is_shell(shells, symbol))
        .filter_map(|symbol| function(module, symbol));
    for caller in std::iter::once(entry).chain(helpers) {
        for stmt in &caller.body {
            visit_call_expressions(module, HirChild::Stmt(stmt), &mut Vec::new(), &mut |expr| {
                if discard_call(module, expr) {
                    return Err(diagnostic(
                        "K38",
                        format!("{stage} entry `{}` reaches `discard()`", entry.name),
                        expr.pos.clone(),
                    ));
                }
                if let Some(builtin) = derivative_call(module, expr) {
                    return Err(diagnostic(
                        "K40",
                        format!("{stage} entry `{}` reaches `{builtin}()`", entry.name),
                        expr.pos.clone(),
                    ));
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// The name and source position of a derivative call.
type DerivativeSite<'a> = (&'static str, &'a Pos);

/// One reachable derivative call for each helper that reaches a derivative.
type DerivativeHelpers<'a> = BTreeMap<Symbol, DerivativeSite<'a>>;

/// Returns the helper name and a reachable derivative site for a free function or method call.
fn derivative_helper_call<'a>(
    module: &Module,
    expr: &Expr,
    helpers: &DerivativeHelpers<'a>,
) -> Option<(String, DerivativeSite<'a>)> {
    match &expr.kind {
        ExprKind::Call {
            callee: Callee::Func(symbol),
            ..
        } => Some((crate::base_name(symbol), *helpers.get(symbol)?)),
        ExprKind::Call {
            callee: Callee::Method { recv, .. },
            ..
        } => {
            let Type::Class(id) = recv.ty else {
                return None;
            };
            let (method, _) = declared_call(module, expr)?;
            let symbol = method_symbol(module.classes.get(id.0)?, method);
            Some((method.name.clone(), *helpers.get(&symbol)?))
        }
        _ => None,
    }
}

/// Records a reachable derivative for each helper in dependency order (K40).
fn derivative_helpers<'a>(
    module: &'a Module,
    helpers: &[(&Symbol, &'a Function)],
) -> Result<DerivativeHelpers<'a>, Diagnostic> {
    let mut sites = BTreeMap::new();
    for &(symbol, helper) in helpers {
        let mut site = None;
        for stmt in &helper.body {
            visit_call_expressions(module, HirChild::Stmt(stmt), &mut Vec::new(), &mut |expr| {
                if site.is_none() {
                    site = derivative_call(module, expr)
                        .map(|name| (name, &expr.pos))
                        .or_else(|| {
                            derivative_helper_call(module, expr, &sites).map(|(_, site)| site)
                        });
                }
                Ok(())
            })?;
            if site.is_some() {
                break;
            }
        }
        if let Some(site) = site {
            sites.insert(symbol.clone(), site);
        }
    }
    Ok(sites)
}

/// Emits the complete WGSL module of one compute pipeline (K14).
///
/// `structs` holds the schema struct texts in first-use order, and `uses_f16` adds the `enable`
/// directive. The result is the text that the committed `.wgsl` golden holds (K16).
///
/// # Errors
///
/// Returns one diagnostic. The cases include a statement outside K7, an expression outside K9,
/// and a type outside K4. A method outside K10, a non-uniform barrier (K22), and an atomic
/// outside read-write storage (K21) also give one. A compute entry that reaches `discard()`
/// is rejected under K38.
pub(crate) fn emit(
    module: &Module,
    pipeline: &Pipeline,
    structs: &[&Schema],
    uses_f16: bool,
    shells: &crate::shell::ShellProgram,
    kernel_symbols: &BTreeSet<&Symbol>,
) -> Result<EmittedWgsl, Diagnostic> {
    let kernel = function(module, &pipeline.entry)
        .ok_or_else(|| generator_diagnostic("kernel disappeared from HIR", pipeline.pos.clone()))?;
    let dependencies = dependencies(module, kernel, shells)?;
    reject_fragment_only_reach(module, kernel, "compute", &dependencies, shells)?;
    let reached_shells = dependencies
        .iter()
        .filter_map(|name| crate::shell::shell_for_function(shells, name))
        .collect::<Vec<_>>();
    let globals = kernel_globals(module, kernel, shells)?;
    let mut module_names = module_scope_names(
        module,
        module_function_names(
            module,
            &dependencies,
            &[&pipeline.entry],
            shells,
            kernel_symbols,
            &globals,
        )?,
        structs,
        &pipeline.layouts,
        &globals,
        &[],
        shells.declarations.as_ref(),
    );
    validate_statement_subset(&kernel.body)?;
    for binding in pipeline.layouts.iter().flat_map(|layout| &layout.bindings) {
        if binding.kind.is_buffer()
            && binding.kind != BindingKind::MutStorage
            && type_contains_atomic(module, &binding.item_ty, &binding.pos)?
        {
            return Err(diagnostic(
                "K21",
                format!(
                    "binding `{}` places an atomic schema in uniform or read-only storage",
                    binding.name
                ),
                binding.pos.clone(),
            ));
        }
    }
    let helpers = prepare_helpers(
        module,
        &dependencies,
        &pipeline.layouts,
        shells,
        &pipeline.pos,
    )?;
    specialize_helpers(
        module,
        &[kernel],
        &helpers,
        &pipeline.layouts,
        &mut module_names,
    )?;
    let helper_text = emit_helpers(module, &helpers, &globals, &module_names, |_| false)?;
    let mut emitter = Emitter::entry(
        module,
        &pipeline.layouts,
        kernel,
        pipeline.layouts.len(),
        InvocationKind::Compute,
        &globals,
        &module_names,
    );
    // The body is emitted before the module text, because the walk records which builtins the
    // entry point declares and which locals took a mangled name (K14).
    let mut entry_body = String::new();
    if pipeline.guarded {
        // The guard reads the global invocation id whether the author's body does or not (PI15).
        emitter.used_builtins.insert("globalId".to_owned());
        let guard = pipeline
            .layouts
            .last()
            .and_then(|layout| {
                layout
                    .bindings
                    .iter()
                    .find(|binding| binding.kind == BindingKind::Guard)
                    .map(|binding| module_names.binding_name(layout.group, binding))
            })
            .ok_or_else(|| {
                generator_diagnostic(
                    "guarded pipeline lost its guard binding",
                    pipeline.pos.clone(),
                )
            })?;
        entry_body.push_str(&format!(
            "  if (globalId.x < {guard}.x && globalId.y < {guard}.y && globalId.z < {guard}.z) {{\n",
        ));
        emitter.statements(&kernel.body, 2, &mut entry_body)?;
        entry_body.push_str("  }\n");
    } else {
        emitter.statements(&kernel.body, 1, &mut entry_body)?;
    }
    // The check resolves bindings and globals through the emitter, so it reads the same maps the
    // emitted text did (K22).
    UniformityValidator::new(&emitter).validate_barriers(kernel)?;
    validate_unique_sources(
        module,
        &module_names,
        &globals,
        structs,
        &pipeline.layouts,
        &[],
        &pipeline.pos,
    )?;

    // The order below is K14's, the same for every module. It runs from the `enable` directives
    // to the raw declarations, the schema structs, the shells, the bindings, the module variables,
    // the helpers, and the entry point.
    let mut out = String::new();
    let mut spans = Vec::new();
    if uses_f16
        || pipeline
            .layouts
            .iter()
            .flat_map(|layout| &layout.bindings)
            .any(|binding| {
                class_name(module, &binding.item_ty)
                    .is_some_and(|name| matches!(name, "Vec2h" | "Vec3h" | "Vec4h"))
            })
    {
        out.push_str("enable f16;\n\n");
    }
    if let Some(declarations) = &shells.declarations {
        append_recorded_text(
            &mut out,
            &declarations.text,
            "declarations".to_owned(),
            &mut spans,
        );
        out.push('\n');
    }
    for schema in structs {
        out.push_str(&crate::emit::wgsl_struct(schema));
        out.push('\n');
    }
    for shell in reached_shells {
        emit_shell(module, shell, &pipeline.layouts, &mut out, &mut spans)?;
    }
    for layout in &pipeline.layouts {
        for binding in &layout.bindings {
            out.push_str(&binding_declaration(
                module,
                layout.group,
                binding,
                &module_names,
            )?);
        }
    }
    out.push('\n');
    out.push_str(&emit_kernel_globals(module, &globals)?);
    out.push_str(&helper_text);
    // The entry point declares the builtins the body reads and no other (PI4). The order is this
    // list's, not the order the body reads them in, so the emitted signature is deterministic.
    let parameters = [
        "globalId",
        "localId",
        "workgroupId",
        "numWorkgroups",
        "localIndex",
    ]
    .into_iter()
    .filter(|name| emitter.used_builtins.contains(*name))
    .map(builtin_parameter)
    .collect::<Vec<_>>();
    out.push_str(&format!(
        "@compute @workgroup_size({}, {}, {})\n",
        crate::wgsl_u32_literal(pipeline.workgroup[0]),
        crate::wgsl_u32_literal(pipeline.workgroup[1]),
        crate::wgsl_u32_literal(pipeline.workgroup[2])
    ));
    out.push_str(&format!(
        "fn {}({}) {{\n",
        mapping::ident(&crate::base_name(&pipeline.entry)),
        parameters.join(", ")
    ));
    out.push_str(&entry_body);
    out.push_str("}\n");
    Ok(EmittedWgsl { text: out, spans })
}

/// Returns the declaration symbols of the schema classes that one render pipeline's WGSL module
/// declares.
///
/// The order is first use: the bindings, then the vertex call graph, then the fragment call
/// graph. K14 fixes that order for the emitted structs.
///
/// # Errors
///
/// Returns a K2 diagnostic for a cycle in a call graph. An entry point or a helper that the
/// module does not declare gives a generator diagnostic.
pub(crate) fn referenced_render_schema_classes(
    module: &Module,
    pipeline: &RenderPipeline,
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<Symbol>, Diagnostic> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for layout in &pipeline.layouts {
        for binding in &layout.bindings {
            collect_schema_type(module, &binding.item_ty, &mut seen, &mut out, &binding.pos)?;
        }
    }
    let kernels = render_kernels(module, pipeline)?;
    for &kernel in &kernels {
        for name in dependencies(module, kernel, shells)? {
            let helper = function(module, &name).ok_or_else(|| {
                generator_diagnostic(
                    "a render helper disappeared from typed HIR",
                    pipeline.pos.clone(),
                )
            })?;
            for param in &helper.params {
                collect_schema_type(module, &param.ty, &mut seen, &mut out, &param.pos)?;
            }
            collect_schema_type(module, &helper.ret, &mut seen, &mut out, &helper.pos)?;
            if !crate::shell::function_is_shell(shells, &name) {
                for stmt in &helper.body {
                    collect_schema_stmt(module, stmt, &mut seen, &mut out)?;
                }
            }
        }
        for stmt in &kernel.body {
            collect_schema_stmt(module, stmt, &mut seen, &mut out)?;
        }
    }
    for global in render_kernel_globals(module, &kernels, shells)? {
        collect_schema_type(module, &global.ty, &mut seen, &mut out, &global.pos)?;
    }
    // A vertex schema and the varyings class reach the module as attributed structs, which
    // `render_interface_structs` writes (RN4, RN7). A plain struct for either repeats the
    // name.
    let interface_classes = pipeline
        .vertex_buffers
        .iter()
        .map(|buffer| &buffer.symbol)
        .chain(std::iter::once(&pipeline.varyings_symbol))
        .chain(pipeline.fragment_output.iter().map(|output| &output.symbol))
        .collect::<BTreeSet<_>>();
    out.retain(|symbol| !interface_classes.contains(symbol));
    Ok(out)
}

// One source class can serve two stage interfaces with different attributes.
const COLOR_RESULT: &str = "_g_ColorResult";

fn color_result_name(pipeline: &RenderPipeline, output: &crate::render::FragmentOutput) -> String {
    if pipeline.varyings_symbol == output.symbol
        || pipeline
            .vertex_buffers
            .iter()
            .any(|buffer| buffer.symbol == output.symbol)
    {
        COLOR_RESULT.to_owned()
    } else {
        mapping::ident(&output.name)
    }
}

/// Emits the vertex input structs and the varyings struct of one render pipeline (RN4, RN7).
///
/// A vertex field takes `@location(n)` from the buffer's attribute list. The varyings `position`
/// field takes `@builtin(position)`, and an integer varying takes `@interpolate(flat)`.
///
/// # Errors
///
/// If a vertex schema is absent from the module, returns a generator diagnostic. A field type
/// outside the kernel value set gives the diagnostics of `wgsl_type`.
fn render_interface_structs(
    module: &Module,
    pipeline: &RenderPipeline,
) -> Result<String, Diagnostic> {
    let mut out = String::new();
    for buffer in &pipeline.vertex_buffers {
        let class = module
            .classes
            .iter()
            .find(|class| class.symbol == buffer.symbol)
            .ok_or_else(|| {
                generator_diagnostic(
                    format!(
                        "vertex schema `{}` disappeared from typed HIR",
                        buffer.symbol
                    ),
                    pipeline.pos.clone(),
                )
            })?;
        out.push_str(&format!("struct {} {{\n", mapping::ident(&buffer.schema)));
        for (field, attribute) in class.fields.iter().zip(&buffer.attributes) {
            out.push_str(&format!(
                "  @location({}) {}: {},\n",
                crate::wgsl_u32_literal(attribute.location),
                mapping::ident(&field.name),
                wgsl_type(module, &field.ty, &field.pos)?
            ));
        }
        out.push_str("}\n\n");
    }
    out.push_str(&format!(
        "struct {} {{\n",
        mapping::ident(&pipeline.varyings_name)
    ));
    for varying in &pipeline.varyings {
        let attribute = if varying.builtin_position {
            "@builtin(position)".to_owned()
        } else if varying.flat {
            format!(
                "@location({}) @interpolate(flat)",
                crate::wgsl_u32_literal(varying.location.unwrap_or(0))
            )
        } else {
            format!(
                "@location({})",
                crate::wgsl_u32_literal(varying.location.unwrap_or(0))
            )
        };
        out.push_str(&format!(
            "  {attribute} {}: {},\n",
            mapping::ident(&varying.name),
            wgsl_type(module, &varying.ty, &pipeline.pos)?
        ));
    }
    out.push_str("}\n\n");
    if let Some(output) = &pipeline.fragment_output {
        out.push_str(&format!(
            "struct {} {{\n",
            color_result_name(pipeline, output)
        ));
        for (location, field) in output.fields.iter().enumerate() {
            out.push_str(&format!(
                "  @location({}) {}: vec4<f32>,\n",
                crate::wgsl_u32_literal(u64::from(pipeline.location) + location as u64),
                mapping::ident(field)
            ));
        }
        out.push_str("}\n\n");
    }
    Ok(out)
}

fn emit_fragment_entry(
    module: &Module,
    pipeline: &RenderPipeline,
    fragment: &Function,
    globals: &[KernelGlobal],
    module_names: &ModuleNames,
    derivative_helpers: &DerivativeHelpers<'_>,
) -> Result<String, Diagnostic> {
    let layout_count = pipeline.layouts.len();
    let mut emitter = Emitter::entry(
        module,
        &pipeline.layouts,
        fragment,
        layout_count + 1,
        InvocationKind::Fragment,
        globals,
        module_names,
    );
    let result = if fragment.ret == Type::Void {
        String::new()
    } else if let Some(output) = &pipeline.fragment_output {
        let name = color_result_name(pipeline, output);
        if name == COLOR_RESULT {
            emitter.color_result_fields = Some(&output.fields);
        }
        format!(" -> {name}")
    } else {
        format!(
            " -> @location({}) vec4<f32>",
            crate::wgsl_u32_literal(pipeline.location)
        )
    };
    let (mut parameters, body) =
        emitter.parameters_and_body(fragment, fragment.params.get(layout_count).into_iter())?;
    UniformityValidator::new(&emitter).validate_derivatives(fragment, derivative_helpers)?;
    if emitter.used_builtins.contains("frontFacing") {
        parameters.push(builtin_parameter("frontFacing").to_owned());
    }
    Ok(format!(
        "\n@fragment\nfn {}({}){result} {{\n{body}}}\n",
        mapping::ident(&crate::base_name(&fragment.symbol)),
        parameters.join(", "),
    ))
}

/// Emits the complete WGSL module of one render pipeline (RN9, RN27, RN29).
///
/// `structs` determines the schema contribution to `enable f16;` and lists the schemas in
/// first-use order. K14 puts the vertex entry first.
///
/// # Errors
///
/// Returns one diagnostic. The cases include a vertex kernel that writes a storage binding (RN9),
/// a vertex entry that reaches `discard()` (K38), and compute-side kernel rejections.
pub(crate) fn emit_render(
    module: &Module,
    pipeline: &RenderPipeline,
    structs: &[&Schema],
    shells: &crate::shell::ShellProgram,
    kernel_symbols: &BTreeSet<&Symbol>,
) -> Result<EmittedWgsl, Diagnostic> {
    crate::render::reject_vertex_storage_writes(module, pipeline)?;
    let kernels = render_kernels(module, pipeline)?;
    let Some((&vertex, fragments)) = kernels.split_first() else {
        return Err(generator_diagnostic(
            "vertex kernel disappeared from HIR",
            pipeline.pos.clone(),
        ));
    };
    let globals = render_kernel_globals(module, &kernels, shells)?;
    let mut helper_names = dependencies(module, vertex, shells)?;
    reject_fragment_only_reach(module, vertex, "vertex", &helper_names, shells)?;
    let vertex_helpers = helper_names.iter().cloned().collect::<BTreeSet<_>>();
    let mut seen_helpers = vertex_helpers.clone();
    for &fragment in fragments {
        for name in dependencies(module, fragment, shells)? {
            if seen_helpers.insert(name.clone()) {
                helper_names.push(name);
            }
        }
    }
    let interface_names = pipeline.interface_classes().collect::<Vec<_>>();
    let mut module_names = module_scope_names(
        module,
        module_function_names(
            module,
            &helper_names,
            &pipeline.entries().collect::<Vec<_>>(),
            shells,
            kernel_symbols,
            &globals,
        )?,
        structs,
        &pipeline.layouts,
        &globals,
        &interface_names,
        shells.declarations.as_ref(),
    );
    let helpers = prepare_helpers(
        module,
        &helper_names,
        &pipeline.layouts,
        shells,
        &pipeline.pos,
    )?;
    specialize_helpers(
        module,
        &kernels,
        &helpers,
        &pipeline.layouts,
        &mut module_names,
    )?;
    let derivative_helpers = derivative_helpers(module, &helpers)?;
    for &(symbol, helper) in &helpers {
        if derivative_helpers.contains_key(symbol) {
            let emitter = Emitter::helper(module, helper, &globals, &module_names, &[]);
            UniformityValidator::new(&emitter).validate_derivatives(helper, &derivative_helpers)?;
        }
    }
    let layout_count = pipeline.layouts.len();
    let vertex_value_count = pipeline.vertex_buffers.len();
    let mut vertex_emitter = Emitter::entry(
        module,
        &pipeline.layouts,
        vertex,
        layout_count + vertex_value_count,
        InvocationKind::Vertex,
        &globals,
        &module_names,
    );
    // Walking the bodies records the builtins each entry point declares (RN3).
    let (mut vertex_parameters, vertex_body) = vertex_emitter.parameters_and_body(
        vertex,
        vertex
            .params
            .iter()
            .skip(layout_count)
            .take(vertex_value_count),
    )?;
    let fragment_source = fragments
        .first()
        .map(|fragment| {
            emit_fragment_entry(
                module,
                pipeline,
                fragment,
                &globals,
                &module_names,
                &derivative_helpers,
            )
        })
        .transpose()?;

    // `enable f16;` depends on every type this module names: a schema struct, a binding item, a
    // vertex attribute, and a varying (RN9, LY15).
    let uses_f16 = structs
        .iter()
        .any(|schema| crate::emit::uses_f16(&schema.tree))
        || pipeline
            .layouts
            .iter()
            .flat_map(|layout| &layout.bindings)
            .try_any(|binding| {
                crate::render::type_uses_f16(module, &binding.item_ty, &binding.pos)
            })?
        || pipeline
            .vertex_buffers
            .iter()
            .flat_map(|buffer| &buffer.attributes)
            .any(|attribute| attribute.format.starts_with("float16"))
        || pipeline
            .varyings
            .iter()
            .try_any(|varying| crate::render::type_uses_f16(module, &varying.ty, &pipeline.pos))?;
    let mut out = String::new();
    let mut spans = Vec::new();
    if pipeline
        .layouts
        .iter()
        .flat_map(|layout| &layout.bindings)
        .any(|binding| matches!(binding.kind, BindingKind::InputAttachment(_)))
    {
        out.push_str("enable chromium_internal_input_attachments;\n\n");
    }
    if uses_f16 {
        out.push_str("enable f16;\n\n");
    }
    if let Some(declarations) = &shells.declarations {
        append_recorded_text(
            &mut out,
            &declarations.text,
            "declarations".to_owned(),
            &mut spans,
        );
        out.push('\n');
    }
    for schema in structs {
        out.push_str(&crate::emit::wgsl_struct(schema));
        out.push('\n');
    }
    out.push_str(&render_interface_structs(module, pipeline)?);
    for name in &helper_names {
        if let Some(shell) = crate::shell::shell_for_function(shells, name) {
            emit_shell(module, shell, &pipeline.layouts, &mut out, &mut spans)?;
        }
    }
    for layout in &pipeline.layouts {
        for binding in &layout.bindings {
            out.push_str(&binding_declaration(
                module,
                layout.group,
                binding,
                &module_names,
            )?);
        }
    }
    if !pipeline.layouts.is_empty() {
        out.push('\n');
    }
    out.push_str(&emit_kernel_globals(module, &globals)?);
    out.push_str(&emit_helpers(
        module,
        &helpers,
        &globals,
        &module_names,
        |symbol| !vertex_helpers.contains(symbol),
    )?);
    validate_unique_sources(
        module,
        &module_names,
        &globals,
        structs,
        &pipeline.layouts,
        &interface_names,
        &pipeline.pos,
    )?;

    vertex_parameters.extend(
        ["vertexIndex", "instanceIndex"]
            .into_iter()
            .filter(|name| vertex_emitter.used_builtins.contains(*name))
            .map(builtin_parameter)
            .map(str::to_owned),
    );
    // The vertex entry precedes the fragment entry, which K14 fixes for every render module.
    out.push_str("@vertex\n");
    out.push_str(&format!(
        "fn {}({}) -> {} {{\n",
        mapping::ident(&crate::base_name(&pipeline.vertex_entry)),
        vertex_parameters.join(", "),
        mapping::ident(&pipeline.varyings_name)
    ));
    out.push_str(&vertex_body);
    out.push_str("}\n");
    if let Some(fragment_source) = fragment_source {
        out.push_str(&fragment_source);
    }
    Ok(EmittedWgsl { text: out, spans })
}
