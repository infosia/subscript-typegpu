//! WGSL shell and raw-declaration discovery.

use std::collections::BTreeSet;

use crate::registered_library;

use subscript_compiler::hir::{Callee, Expr, ExprKind, Function, Module, Stmt, Symbol};
use subscript_compiler::{Diagnostic, Pos, RuleCode};

/// One WGSL shell: a source function whose GPU body is author WGSL (K29).
#[derive(Debug, Clone)]
pub(crate) struct Shell {
    /// The shell name, which is the shelled function's name without generic arguments.
    pub(crate) name: String,
    /// The declaration symbol of the module-level function that carries the host body.
    pub(crate) function: Symbol,
    /// The WGSL statements that become the emitted function body.
    pub(crate) body: String,
    /// The declaration position.
    pub(crate) pos: Pos,
}

/// The program's one `wgslDeclarations` call (K30).
#[derive(Debug, Clone)]
pub(crate) struct Declarations {
    /// The raw WGSL text, which precedes every generated declaration of every module.
    pub(crate) text: String,
    /// The `const`, `fn`, `struct`, and `alias` names that the text declares.
    pub(crate) names: BTreeSet<String>,
    /// The call position.
    pub(crate) pos: Pos,
}

/// The author WGSL of one program.
#[derive(Debug, Clone, Default)]
pub(crate) struct ShellProgram {
    /// The shells, in declaration order.
    pub(crate) shells: Vec<Shell>,
    /// The raw declarations, when the program calls `wgslDeclarations`.
    pub(crate) declarations: Option<Declarations>,
}

/// Builds one author-facing diagnostic that names `rule`, the single rule it enforces (K28).
fn diagnostic(rule: &str, message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("{rule}: {} (author)", message.into()),
        pos,
    )
}

/// Builds a diagnostic that names the generator as its source (K15).
fn generator_diagnostic(message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("K15: {} (generator)", message.into()),
        pos,
    )
}

/// Reports whether `name` calls the library function `expected` that `typegpu.ts` declares.
///
/// The generator recognizes a declaration function by declaring file and name, never by name alone
/// (RN1). `name` is the callee's declaration symbol, which carries the generic arguments, so the
/// comparison drops them first. The declaring file is the function's own position, or the position
/// of its first parameter.
fn library_call(module: &Module, name: &Symbol, expected: &str) -> bool {
    crate::base_name(name) == expected
        && crate::pipeline::function(module, name).is_some_and(|function| {
            registered_library(module, &function.pos.file) == Some("typegpu.ts")
                || function.params.first().is_some_and(|param| {
                    registered_library(module, &param.pos.file) == Some("typegpu.ts")
                })
        })
}

/// Reads the `body` member of a `WgslShellSpec` descriptor literal (K29).
///
/// # Errors
///
/// Returns a K29 diagnostic for nonliteral options or body text.
/// Returns a K15 diagnostic for an absent library body field or value.
fn descriptor_body(module: &Module, expr: &Expr) -> Result<String, Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "K29",
            "WGSL shell options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, "body")? else {
        return Err(generator_diagnostic(
            "library WgslShellSpec lost its body field",
            expr.pos.clone(),
        ));
    };
    match field {
        Some(Expr {
            kind: ExprKind::Str(body),
            ..
        }) => Ok(body.clone()),
        Some(value) => Err(diagnostic(
            "K29",
            "WGSL shell body must be a string literal",
            value.pos.clone(),
        )),
        None => Err(generator_diagnostic(
            "library WgslShellSpec has no body value",
            expr.pos.clone(),
        )),
    }
}

/// Reports whether the character is in WGSL's blankspace set, which the fence tokenizer skips.
pub(crate) fn is_wgsl_blankspace(ch: char) -> bool {
    matches!(
        ch,
        '\u{0020}' | '\u{0009}' | '\u{000A}'
            ..='\u{000D}' | '\u{0085}' | '\u{200E}' | '\u{200F}' | '\u{2028}' | '\u{2029}'
    )
}

/// Runs the lexical fence over one author-WGSL text and returns its tokens (K30).
///
/// An identifier token is one token. Every other character is its own token, which lets the caller
/// read the `@group` and `var<` pairs. The fence is lexical and nothing more: `naga` validates the
/// composed module (K15).
///
/// # Errors
///
/// Returns a K30 diagnostic for an unclosed comment, unbalanced braces, a forbidden identifier,
/// and a forbidden pair. A `var<` declaration or a `@group` attribute places a binding that the
/// generated declarations already own.
fn tokens(text: &str, pos: &Pos) -> Result<Vec<String>, Diagnostic> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    let mut braces = 0_i32;
    // Tokens end at character boundaries. Comments end at ASCII delimiters or the end of text.
    while let Some(&byte) = bytes.get(index) {
        let ch = text
            .get(index..)
            .ok_or_else(|| crate::internal("shell::tokens", "invalid character boundary", pos))?
            .chars()
            .next()
            .ok_or_else(|| crate::internal("shell::tokens", "missing character", pos))?;
        if is_wgsl_blankspace(ch) {
            index += ch.len_utf8();
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            index += 2;
            while bytes.get(index).is_some_and(|byte| *byte != b'\n') {
                index += 1;
            }
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            index += 2;
            let mut depth = 1_u32;
            while index < bytes.len() && depth > 0 {
                if bytes.get(index) == Some(&b'/') && bytes.get(index + 1) == Some(&b'*') {
                    depth += 1;
                    index += 2;
                } else if bytes.get(index) == Some(&b'*') && bytes.get(index + 1) == Some(&b'/') {
                    depth -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            if depth != 0 {
                return Err(diagnostic(
                    "K30",
                    "WGSL text has an unclosed comment",
                    pos.clone(),
                ));
            }
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            index += 1;
            while bytes
                .get(index)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                index += 1;
            }
            out.push(
                text.get(start..index)
                    .ok_or_else(|| crate::internal("shell::tokens", "invalid token range", pos))?
                    .to_owned(),
            );
            continue;
        }
        let token = ch.to_string();
        if byte == b'{' {
            braces += 1;
        } else if byte == b'}' {
            braces -= 1;
            if braces < 0 {
                return Err(diagnostic(
                    "K30",
                    "WGSL text has unbalanced braces",
                    pos.clone(),
                ));
            }
        }
        out.push(token);
        index += ch.len_utf8();
    }
    if braces != 0 {
        return Err(diagnostic(
            "K30",
            "WGSL text has unbalanced braces",
            pos.clone(),
        ));
    }
    // A shell is a helper, and a barrier is legal in the kernel body alone (K22). A barrier token
    // inside author WGSL reaches the emitted module without that analysis.
    for token in &out {
        if matches!(
            token.as_str(),
            "override" | "workgroupBarrier" | "storageBarrier" | "textureBarrier"
        ) {
            return Err(diagnostic(
                "K30",
                format!("WGSL text contains forbidden token `{token}`"),
                pos.clone(),
            ));
        }
    }
    // The bindings belong to the layout classes, and the emitter numbers them (PI3). Author WGSL
    // that declares a module variable or an explicit group collides with that numbering.
    for (first, second) in out.iter().zip(out.iter().skip(1)) {
        if (*first == "@" && matches!(second.as_str(), "group" | "binding"))
            || (*first == "var" && *second == "<")
        {
            return Err(diagnostic(
                "K30",
                format!(
                    "WGSL text contains forbidden token sequence `{}{}`",
                    *first, *second
                ),
                pos.clone(),
            ));
        }
    }
    Ok(out)
}

/// Returns the names that a raw declaration text declares (K30).
///
/// A name is the token after `const`, `fn`, `struct`, or `alias`. The caller rejects a name that
/// repeats a generated declaration.
fn declaration_names(tokens: &[String]) -> BTreeSet<String> {
    tokens
        .iter()
        .zip(tokens.iter().skip(1))
        .filter(|(first, _)| matches!(first.as_str(), "const" | "fn" | "struct" | "alias"))
        .map(|(_, second)| second.clone())
        .collect()
}

/// Finds a `wgslShell` or `wgslDeclarations` call inside `expr` and records a diagnostic for it.
///
/// `location` names the forbidden place in the message. Both calls are module-level declarations,
/// so a call anywhere else is a K29 or a K30 violation. The walk descends every sub-expression.
fn visit_expr(module: &Module, expr: &Expr, diagnostics: &mut Vec<Diagnostic>, location: &str) {
    match &expr.kind {
        ExprKind::Seq { effects, value } => {
            for item in effects.iter().chain(std::iter::once(value.as_ref())) {
                visit_expr(module, item, diagnostics, location);
            }
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            if let Callee::Func(name) = callee {
                if library_call(module, name, "wgslShell") {
                    diagnostics.push(diagnostic(
                        "K29",
                        format!("a WGSL shell declaration appears {location}"),
                        expr.pos.clone(),
                    ));
                } else if library_call(module, name, "wgslDeclarations") {
                    diagnostics.push(diagnostic(
                        "K30",
                        format!("wgslDeclarations appears {location}"),
                        expr.pos.clone(),
                    ));
                }
            }
            if let Callee::Value(value) = callee {
                visit_expr(module, value, diagnostics, location);
            }
            if let Callee::Method { recv, .. } = callee {
                visit_expr(module, recv, diagnostics, location);
            }
            for arg in args {
                visit_expr(module, arg, diagnostics, location);
            }
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Cast(operand)
        | ExprKind::Length(operand)
        | ExprKind::Field { obj: operand, .. } => {
            visit_expr(module, operand, diagnostics, location)
        }
        ExprKind::Binary { left, right, .. }
        | ExprKind::Assign {
            target: left,
            value: right,
            ..
        } => {
            visit_expr(module, left, diagnostics, location);
            visit_expr(module, right, diagnostics, location);
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => {
            for arg in args {
                visit_expr(module, arg, diagnostics, location);
            }
        }
        ExprKind::DescriptorLit { fields, .. } => {
            for field in fields.iter().flatten() {
                visit_expr(module, field, diagnostics, location);
            }
        }
        ExprKind::Index { obj, index, .. } => {
            visit_expr(module, obj, diagnostics, location);
            visit_expr(module, index, diagnostics, location);
        }
        ExprKind::Cond { cond, then, els } => {
            visit_expr(module, cond, diagnostics, location);
            visit_expr(module, then, diagnostics, location);
            visit_expr(module, els, diagnostics, location);
        }
        _ => {}
    }
}

/// Runs `visit_expr` over every expression the statements hold, nested bodies included.
fn visit_statements(
    module: &Module,
    statements: &[Stmt],
    diagnostics: &mut Vec<Diagnostic>,
    location: &str,
) {
    for statement in statements {
        match statement {
            Stmt::Let { init, .. } | Stmt::Expr(init) => {
                visit_expr(module, init, diagnostics, location)
            }
            Stmt::Return {
                value: Some(value), ..
            } => visit_expr(module, value, diagnostics, location),
            Stmt::Return { value: None, .. } => {}
            Stmt::If {
                cond, then, els, ..
            } => {
                visit_expr(module, cond, diagnostics, location);
                visit_statements(module, then, diagnostics, location);
                if let Some(els) = els {
                    visit_statements(module, els, diagnostics, location);
                }
            }
            Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                visit_expr(module, cond, diagnostics, location);
                visit_statements(module, body, diagnostics, location);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
                ..
            } => {
                if let Some(init) = init {
                    visit_statements(module, std::slice::from_ref(init), diagnostics, location);
                }
                if let Some(cond) = cond {
                    visit_expr(module, cond, diagnostics, location);
                }
                visit_statements(module, step, diagnostics, location);
                visit_statements(module, body, diagnostics, location);
            }
            Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
                visit_expr(module, subject, diagnostics, location);
                visit_statements(module, body, diagnostics, location);
            }
            Stmt::Switch { disc, cases, .. } => {
                visit_expr(module, disc, diagnostics, location);
                for case in cases {
                    visit_statements(module, &case.body, diagnostics, location);
                }
            }
            Stmt::Block(body) => {
                visit_statements(module, body, diagnostics, location);
            }
            Stmt::Using {
                body, finalizer, ..
            } => {
                for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                    visit_statements(module, body, diagnostics, location);
                }
            }
            Stmt::Try { body, handler, .. } => {
                visit_statements(module, body, diagnostics, location);
                visit_statements(module, handler, diagnostics, location);
            }
            Stmt::Throw { value, .. } => visit_expr(module, value, diagnostics, location),
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

/// Collects the shells and the raw declarations of one program (K29, K30).
///
/// Every shell body and the declaration text pass the lexical fence before this returns, so a
/// later caller reads checked text.
///
/// # Errors
///
/// Returns every K29 and K30 violation. The cases include a declaration inside a function and a
/// body that is not a string literal. A forbidden token, unbalanced braces, and a second
/// `wgslDeclarations` call also give one.
pub(crate) fn discover(module: &Module) -> Result<ShellProgram, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    // First pass: reject a call in a place the rules forbid. The library's own file declares the
    // two functions, so its bodies stay unvisited.
    for function in &module.functions {
        if registered_library(module, &function.pos.file) != Some("typegpu.ts") {
            visit_statements(
                module,
                &function.body,
                &mut diagnostics,
                "inside a function",
            );
        }
    }
    // A global whose initializer is the call itself is the legal form, so the walk skips it. Any
    // deeper call, such as one inside an argument, reaches the walk and gets its diagnostic.
    for global in &module.globals {
        let direct_shell = matches!(
            &global.init.kind,
            ExprKind::Call {
                callee: Callee::Func(callee),
                args: _,
                reference_writes: _,
                box_fill: _,
            } if library_call(module, callee, "wgslShell")
        );
        if !direct_shell {
            visit_expr(
                module,
                &global.init,
                &mut diagnostics,
                "inside a top-level statement",
            );
        }
    }
    for statement in &module.top_level {
        let direct_declarations = matches!(
            statement,
            Stmt::Expr(Expr {
                kind: ExprKind::Call {
                    callee: Callee::Func(callee),
                    args: _,
                    reference_writes: _,
                    box_fill: _,
                },
                ..
            }) if library_call(module, callee, "wgslDeclarations")
        );
        if !direct_declarations {
            visit_statements(
                module,
                std::slice::from_ref(statement),
                &mut diagnostics,
                "inside a top-level statement",
            );
        }
    }
    // Second pass: read the legal declarations. The shells keep declaration order, which the
    // emitter writes them in (K14).
    let mut shells = Vec::new();
    for global in &module.globals {
        let ExprKind::Call {
            callee: Callee::Func(callee),
            args,
            reference_writes: _,
            box_fill: _,
        } = &global.init.kind
        else {
            continue;
        };
        if !library_call(module, callee, "wgslShell") {
            continue;
        }
        let Some(Expr {
            kind: ExprKind::FuncRef(function),
            ..
        }) = args.first()
        else {
            diagnostics.push(diagnostic(
                "K29",
                "WGSL shell function must be a named function",
                global.init.pos.clone(),
            ));
            continue;
        };
        let Some(options) = args.get(1) else {
            diagnostics.push(generator_diagnostic(
                "WGSL shell declaration lost its options argument",
                global.init.pos.clone(),
            ));
            continue;
        };
        match descriptor_body(module, options) {
            Ok(body) => match tokens(&body, &options.pos) {
                Ok(_) => shells.push(Shell {
                    name: crate::base_name(function),
                    function: function.clone(),
                    body,
                    pos: global.pos.clone(),
                }),
                Err(error) => diagnostics.push(error),
            },
            Err(error) => diagnostics.push(error),
        }
    }

    let mut declarations = None;
    for statement in &module.top_level {
        let Stmt::Expr(Expr {
            kind:
                ExprKind::Call {
                    callee: Callee::Func(callee),
                    args,
                    reference_writes: _,
                    box_fill: _,
                },
            pos,
            ..
        }) = statement
        else {
            continue;
        };
        if !library_call(module, callee, "wgslDeclarations") {
            continue;
        }
        // The text precedes the generated declarations of every module of the program, so a second
        // call has no defined place (K30).
        if declarations.is_some() {
            diagnostics.push(diagnostic(
                "K30",
                "a program has a second wgslDeclarations call",
                pos.clone(),
            ));
            continue;
        }
        let Some(Expr {
            kind: ExprKind::Str(text),
            ..
        }) = args.first()
        else {
            diagnostics.push(diagnostic(
                "K30",
                "wgslDeclarations text must be a string literal",
                pos.clone(),
            ));
            continue;
        };
        match tokens(text, pos) {
            Ok(raw_tokens) => {
                declarations = Some(Declarations {
                    text: text.clone(),
                    names: declaration_names(&raw_tokens),
                    pos: pos.clone(),
                });
            }
            Err(error) => diagnostics.push(error),
        }
    }
    if diagnostics.is_empty() {
        Ok(ShellProgram {
            shells,
            declarations,
        })
    } else {
        Err(diagnostics)
    }
}

/// Rejects a shell or declaration name that collides with a generated declaration (K30).
///
/// `generated_names` holds author spellings. The comparison mangles them first, so a collision
/// cannot hide behind a name that the emitter rewrites.
///
/// # Errors
///
/// Returns one K30 diagnostic for each name that collides.
pub(crate) fn validate_collisions(
    program: &ShellProgram,
    generated_names: &BTreeSet<String>,
) -> Result<(), Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let emitted_names = generated_names
        .iter()
        .map(|name| crate::mapping::ident(name))
        .collect::<BTreeSet<_>>();
    for shell in &program.shells {
        if emitted_names.contains(&shell.name) {
            diagnostics.push(diagnostic(
                "K30",
                format!(
                    "WGSL shell name `{}` collides with a generated declaration",
                    shell.name
                ),
                shell.pos.clone(),
            ));
        }
    }
    if let Some(declarations) = &program.declarations {
        for name in declarations.names.intersection(&emitted_names) {
            diagnostics.push(diagnostic(
                "K30",
                format!("WGSL declaration name `{name}` collides with a generated declaration"),
                declarations.pos.clone(),
            ));
        }
    }
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

/// Reports whether the function of this declaration symbol is a shell, whose subscript body the
/// emitter never walks.
pub(crate) fn function_is_shell(program: &ShellProgram, name: &Symbol) -> bool {
    program.shells.iter().any(|shell| shell.function == *name)
}

/// Returns the shell of the function of this declaration symbol, or `None` when the function is
/// not a shell.
pub(crate) fn shell_for_function<'a>(
    program: &'a ShellProgram,
    name: &Symbol,
) -> Option<&'a Shell> {
    program.shells.iter().find(|shell| shell.function == *name)
}

/// Checks one shell's signature against the K2 helper rules and returns the function.
///
/// The emitter writes the WGSL `fn` line from this signature, so the parameter and return types
/// must map to WGSL.
///
/// # Errors
///
/// Returns a K29 diagnostic when the function is absent, `async`, a generator, or takes a layout
/// class or a `ComputeInvocation`. A parameter or return type outside K4 returns its own
/// diagnostic.
pub(crate) fn validate_signature<'a>(
    module: &'a Module,
    shell: &Shell,
    layouts: &[crate::pipeline::Layout],
) -> Result<&'a Function, Diagnostic> {
    let function = crate::pipeline::function(module, &shell.function)
        .ok_or_else(|| diagnostic("K29", "WGSL shell function is absent", shell.pos.clone()))?;
    if function.is_async || function.is_generator {
        return Err(diagnostic(
            "K29",
            format!("WGSL shell `{}` is async or a generator", shell.name),
            function.pos.clone(),
        ));
    }
    for param in &function.params {
        let takes_layout = crate::pipeline::class_symbol(module, &param.ty)
            .is_some_and(|symbol| layouts.iter().any(|layout| layout.symbol == *symbol));
        if takes_layout
            || crate::pipeline::class_name(module, &param.ty) == Some("ComputeInvocation")
        {
            return Err(diagnostic(
                "K29",
                format!(
                    "WGSL shell `{}` takes a layout or ComputeInvocation",
                    shell.name
                ),
                param.pos.clone(),
            ));
        }
        let _ = crate::kernel::wgsl_type(module, &param.ty, &param.pos)?;
    }
    if function.ret != subscript_compiler::Type::Void {
        let _ = crate::kernel::wgsl_type(module, &function.ret, &function.pos)?;
    }
    Ok(function)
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
    use super::tokens;
    use subscript_compiler::Pos;

    #[test]
    fn fence_uses_the_wgsl_blankspace_set() {
        let pos = Pos::new("blankspace.ts", 1, 1);
        for blank in [
            '\u{0020}', '\u{0009}', '\u{000A}', '\u{000B}', '\u{000C}', '\u{000D}', '\u{0085}',
            '\u{200E}', '\u{200F}', '\u{2028}', '\u{2029}',
        ] {
            assert_eq!(
                tokens(&format!("left{blank}right"), &pos).expect("WGSL blankspace"),
                ["left", "right"],
                "U+{:04X}",
                blank as u32,
            );
        }
        assert_eq!(
            tokens("left\u{0008}right", &pos).expect("non-blank token"),
            ["left", "\u{0008}", "right"],
        );
    }
}
