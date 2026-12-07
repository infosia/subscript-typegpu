//! PI14 validation-scope gates over checked program HIR.

use std::path::{Path, PathBuf};

use subscript_compiler::hir::{AsyncCallee, Callee, Expr, ExprKind, Module, Stmt, Symbol, TplPart};
use subscript_compiler::CheckOptions;
use subscript_compiler::Type;
use subscript_typegpu_gen::registered_library;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProgramCall {
    Creation,
    BufferWrite,
    Push,
    Pop,
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("harness crate is under the repository root")
        .to_path_buf()
}

fn is_program(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let Some(stem) = name.strip_suffix(".ts") else {
        return false;
    };
    let bytes = stem.as_bytes();
    bytes.len() >= 5
        && matches!(bytes[0], b'a' | b'b' | b'x')
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
        && bytes[3] == b'-'
}

fn programs() -> Vec<PathBuf> {
    let directory = repository_root().join("programs");
    let mut programs = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()))
        .map(|entry| entry.expect("program entry").path())
        .filter(|path| is_program(path))
        .collect::<Vec<_>>();
    programs.sort();
    assert!(!programs.is_empty(), "scope program list is empty");
    programs
}

fn is_validation_filter(module: &Module, expression: &Expr) -> bool {
    if matches!(&expression.kind, ExprKind::Str(filter) if filter == "validation") {
        return true;
    }
    let (ExprKind::Int(value), Type::StringAlias(alias)) = (&expression.kind, &expression.ty)
    else {
        return false;
    };
    let Some(definition) = module.string_aliases.get(alias.0) else {
        return false;
    };
    definition
        .members
        .iter()
        .position(|member| member == "validation")
        .and_then(|index| definition.member_discriminant(index))
        == Some(*value)
}

fn is_library_creation(module: &Module, symbol: &Symbol) -> bool {
    let source_name = symbol.source_name();
    let name = source_name.split('<').next().unwrap_or(&source_name);
    let file = match name {
        "createComputePipeline" | "createRenderPipeline" | "createSubpassRenderPipeline" => {
            "typegpu.ts"
        }
        "UiRenderer.create" => "typegpu-ui.ts",
        _ => return false,
    };
    // Generic instances carry the call position. Their parameters retain declaration positions.
    module.functions.iter().any(|function| {
        function.symbol == *symbol
            && (registered_library(module, &function.pos.file) == Some(file)
                || function
                    .params
                    .iter()
                    .any(|parameter| registered_library(module, &parameter.pos.file) == Some(file)))
    })
}

/// A material factory can return the library's creation call directly (LB6).
fn is_module_factory(module: &Module, symbol: &Symbol) -> bool {
    let Some(function) = module
        .functions
        .iter()
        .find(|function| function.symbol == *symbol)
    else {
        return false;
    };
    if registered_library(module, &function.pos.file).is_some() {
        return false;
    }
    matches!(function.body.as_slice(), [Stmt::Return { value: Some(Expr {
        kind: ExprKind::Call { callee: Callee::Func(factory), box_fill: _, .. }, ..
    }), .. }] if is_library_creation(module, factory))
}

fn is_gpu_device(module: &Module, receiver: &Expr) -> bool {
    matches!(&receiver.ty, Type::Class(id)
        if module.classes[id.0].name == "GPUDevice"
            && registered_library(module, &module.classes[id.0].pos.file) == Some("webgpu.ts"))
}

fn is_device_creation(module: &Module, receiver: &Expr, name: &str) -> bool {
    matches!(
        name,
        "createShaderModule"
            | "createComputePipeline"
            | "createComputePipelineAsync"
            | "createRenderPipeline"
            | "createSubpassRenderPipeline"
            | "createRenderPipelineAsync"
    ) && is_gpu_device(module, receiver)
}

fn visit_expr(
    module: &Module,
    expression: &Expr,
    program_name: &str,
    calls: &mut Vec<ProgramCall>,
) {
    if expression.pos.file == program_name {
        match &expression.kind {
            ExprKind::Call {
                callee: Callee::Method { name, .. },
                args,
                reference_writes: _,
                box_fill: _,
            } if name.source_name() == "pushErrorScope"
                && matches!(args.as_slice(), [filter] if is_validation_filter(module, filter)) =>
            {
                calls.push(ProgramCall::Push);
            }
            ExprKind::Call {
                callee: Callee::Method { name, recv },
                box_fill: _,
                ..
            } if name.source_name() == "writeBuffer"
                && matches!(&recv.ty, Type::Class(id) if module.classes[id.0].name == "GPUQueue"
                    && registered_library(module, &module.classes[id.0].pos.file) == Some("webgpu.ts"))
                && matches!(
                    calls.last(),
                    Some(ProgramCall::Push | ProgramCall::BufferWrite)
                ) =>
            {
                calls.push(ProgramCall::BufferWrite);
            }
            ExprKind::AsyncCall {
                callee: AsyncCallee::Method { name, .. },
                ..
            } if name.source_name() == "popErrorScope" => calls.push(ProgramCall::Pop),
            ExprKind::Call {
                callee: Callee::Method { name, recv },
                box_fill: _,
                ..
            } if name.source_name() == "popErrorScopeSync" && is_gpu_device(module, recv) => {
                calls.push(ProgramCall::Pop);
            }
            ExprKind::Call {
                callee: Callee::Func(name),
                args: _,
                reference_writes: _,
                box_fill: _,
            } if is_library_creation(module, name) || is_module_factory(module, name) => {
                calls.push(ProgramCall::Creation)
            }
            ExprKind::Call {
                callee: Callee::Method { recv, name },
                args: _,
                reference_writes: _,
                box_fill: _,
            } if is_device_creation(module, recv, &name.source_name()) => {
                calls.push(ProgramCall::Creation)
            }
            ExprKind::AsyncCall {
                callee: AsyncCallee::Method { receiver, name, .. },
                ..
            } if is_device_creation(module, receiver, &name.source_name()) => {
                calls.push(ProgramCall::Creation)
            }
            _ => {}
        }
    }

    macro_rules! visit {
        ($child:expr) => {
            visit_expr(module, $child, program_name, calls)
        };
    }
    match &expression.kind {
        ExprKind::Seq { effects, value } => {
            for effect in effects {
                visit!(effect);
            }
            visit!(value);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Cast(operand)
        | ExprKind::Length(operand)
        | ExprKind::Field { obj: operand, .. } => visit!(operand),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Assign {
            target: left,
            value: right,
            ..
        } => {
            visit!(left);
            visit!(right);
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            match callee {
                Callee::Value(value) => visit!(value),
                Callee::Method { recv, .. } => visit!(recv),
                _ => {}
            }
            for arg in args {
                visit!(arg);
            }
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => {
            for arg in args {
                visit!(arg);
            }
        }
        ExprKind::DescriptorLit { fields, .. } => {
            for value in fields.iter().flatten() {
                visit!(value);
            }
        }
        ExprKind::Index { obj, index, .. } => {
            visit!(obj);
            visit!(index);
        }
        ExprKind::ArraySpreadLit(items) => {
            for item in items {
                visit!(&item.expr);
            }
        }
        ExprKind::Template(parts) => {
            for part in parts {
                if let TplPart::Expr(value) = part {
                    visit!(value);
                }
            }
        }
        ExprKind::Lambda { body, .. } => visit_statements(module, body, program_name, calls),
        ExprKind::Yield(Some(value)) => visit!(value),
        ExprKind::AsyncCall { callee, args } => {
            if let AsyncCallee::Method { receiver, .. } = callee {
                visit!(receiver);
            }
            for arg in args {
                visit!(arg);
            }
        }
        ExprKind::Cond { cond, then, els } => {
            visit!(cond);
            visit!(then);
            visit!(els);
        }
        _ => {}
    }
}

fn visit_statements(
    module: &Module,
    statements: &[Stmt],
    program_name: &str,
    calls: &mut Vec<ProgramCall>,
) {
    for statement in statements {
        match statement {
            Stmt::Let { init, .. } | Stmt::Expr(init) => {
                visit_expr(module, init, program_name, calls)
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    visit_expr(module, value, program_name, calls);
                }
            }
            Stmt::If {
                cond, then, els, ..
            } => {
                visit_expr(module, cond, program_name, calls);
                visit_statements(module, then, program_name, calls);
                if let Some(els) = els {
                    visit_statements(module, els, program_name, calls);
                }
            }
            Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
                visit_expr(module, cond, program_name, calls);
                visit_statements(module, body, program_name, calls);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
                ..
            } => {
                if let Some(init) = init {
                    visit_statements(
                        module,
                        std::slice::from_ref(init.as_ref()),
                        program_name,
                        calls,
                    );
                }
                if let Some(cond) = cond {
                    visit_expr(module, cond, program_name, calls);
                }
                visit_statements(module, step, program_name, calls);
                visit_statements(module, body, program_name, calls);
            }
            Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
                visit_expr(module, subject, program_name, calls);
                visit_statements(module, body, program_name, calls);
            }
            Stmt::Switch { disc, cases, .. } => {
                visit_expr(module, disc, program_name, calls);
                for case in cases {
                    if let Some(test) = &case.test {
                        visit_expr(module, test, program_name, calls);
                    }
                    visit_statements(module, &case.body, program_name, calls);
                }
            }
            Stmt::Block(body) => visit_statements(module, body, program_name, calls),
            Stmt::Using {
                body, finalizer, ..
            } => {
                for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                    visit_statements(module, body, program_name, calls)
                }
            }
            Stmt::Try { body, handler, .. } => {
                visit_statements(module, body, program_name, calls);
                visit_statements(module, handler, program_name, calls);
            }
            Stmt::Throw { value, .. } => visit_expr(module, value, program_name, calls),
            Stmt::Break(_) | Stmt::Continue(_) => {}
        }
    }
}

fn scope_failure(program: &Path) -> Option<String> {
    let files = subscript_typegpu_harness::program_files(program)
        .unwrap_or_else(|error| panic!("load {}: {error}", program.display()));
    let module = subscript_compiler::check_program_with(&files, &CheckOptions::default())
        .unwrap_or_else(|diagnostics| panic!("check {}: {diagnostics:?}", program.display()));
    let program_name = module.entry_pos.file.as_str();
    let mut program_calls = Vec::new();
    for function in &module.functions {
        visit_statements(&module, &function.body, program_name, &mut program_calls);
    }
    let Some(main) = module
        .functions
        .iter()
        .find(|function| function.name == "main" && function.pos.file == program_name)
    else {
        return Some(format!("{program_name}: no program main in checked HIR"));
    };
    let mut calls = Vec::new();
    visit_statements(&module, &main.body, program_name, &mut calls);
    let creations = calls
        .iter()
        .filter(|call| **call == ProgramCall::Creation)
        .count();
    if creations == 0 {
        let valid = matches!(
            calls.as_slice(),
            [] | [
                ProgramCall::Push,
                ProgramCall::BufferWrite,
                ProgramCall::Pop
            ]
        );
        return (!valid).then(|| {
            format!("{program_name}: expected no scope or one scoped buffer write, found {calls:?}")
        });
    }
    let valid = calls.first() == Some(&ProgramCall::Push)
        && calls.last() == Some(&ProgramCall::Pop)
        && calls
            .iter()
            .filter(|call| **call == ProgramCall::Push)
            .count()
            == 1
        && calls
            .iter()
            .filter(|call| **call == ProgramCall::Pop)
            .count()
            == 1
        && calls[1..calls.len() - 1]
            .iter()
            .all(|call| *call == ProgramCall::Creation);
    (!valid).then(|| {
        format!(
            "{program_name}: expected one validation scope around {creations} creation call(s), found {calls:?}"
        )
    })
}

#[test]
fn every_program_scopes_exactly_its_shader_and_pipeline_creation_calls() {
    let failures = programs()
        .iter()
        .filter_map(|program| scope_failure(program))
        .collect::<Vec<_>>();
    assert!(
        failures.is_empty(),
        "PI14 scope failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn direct_renderer_construction_is_a_private_constructor_error() {
    let program = repository_root().join("crates/harness/tests/fixtures/scopes/ui-constructor.ts");
    let error = subscript_typegpu_harness::program_files(&program)
        .expect_err("direct construction must fail");
    assert!(
        error.contains("constructor is private in class `UiRenderer`"),
        "{error}"
    );
}

#[test]
fn an_unscoped_generic_creation_call_fails_the_scope_gate() {
    let program =
        repository_root().join("crates/harness/tests/fixtures/scopes/generic-unscoped.ts");
    let failure = scope_failure(&program).expect("unscoped generic creation must fail");
    assert_eq!(failure, "generic-unscoped.ts: expected one validation scope around 1 creation call(s), found [Creation]");
}
