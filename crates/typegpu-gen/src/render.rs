//! Render-pipeline declaration and interface discovery.

use std::collections::{BTreeMap, BTreeSet};

use subscript_compiler::hir::{Callee, Expr, ExprKind, Module, Stmt, Symbol};
use subscript_compiler::{Diagnostic, Pos, RuleCode, Type};

use crate::pipeline::{self, BindingKind, Layout};
use crate::registered_library;

/// One attribute of a vertex buffer layout (RN6).
#[derive(Debug, Clone)]
pub(crate) struct VertexAttribute {
    /// The `GPUVertexFormat` of the schema field's type (RN5).
    pub(crate) format: &'static str,
    /// The shader location, which counts from 0 across the vertex schema and the instance schema.
    pub(crate) location: u32,
}

/// One vertex buffer slot of a render pipeline (RN4).
#[derive(Debug, Clone)]
pub(crate) struct VertexBuffer {
    /// The vertex or instance schema name, whose layout gives the stride and the offsets.
    pub(crate) schema: String,
    /// The schema class's declaration symbol, which identifies the class.
    pub(crate) symbol: Symbol,
    /// The slot: 0 for the vertex schema and 1 for the instance schema.
    pub(crate) slot: u32,
    /// The step mode, `vertex` or `instance`.
    pub(crate) step_mode: &'static str,
    /// The attributes, in schema field declaration order.
    pub(crate) attributes: Vec<VertexAttribute>,
}

/// One field of the varyings class (RN7).
#[derive(Debug, Clone)]
pub(crate) struct Varying {
    /// The field name, which both entry points use.
    pub(crate) name: String,
    /// The field type.
    pub(crate) ty: Type,
    /// Whether the field is the `position` field, which emits `@builtin(position)`.
    pub(crate) builtin_position: bool,
    /// The `@location(n)` index. The `position` field carries none.
    pub(crate) location: Option<u32>,
    /// Whether the field emits `@interpolate(flat)`, which every integer type does.
    pub(crate) flat: bool,
}

/// The color outputs of a class fragment result, in field order (RN23).
#[derive(Debug, Clone)]
pub(crate) struct FragmentOutput {
    pub(crate) symbol: Symbol,
    pub(crate) name: String,
    pub(crate) fields: Vec<String>,
}

/// One render pipeline declaration (RN1).
#[derive(Debug, Clone)]
pub(crate) struct RenderPipeline {
    /// The module-level `const` name that carries the declaration.
    pub(crate) declaration: String,
    /// The vertex kernel's declaration symbol. Its source name is the `@vertex` entry point.
    pub(crate) vertex_entry: Symbol,
    /// The fragment kernel's declaration symbol, when the pipeline has a fragment stage.
    pub(crate) fragment_entry: Option<Symbol>,
    /// The layout classes, in group order from 0.
    pub(crate) layouts: Vec<Layout>,
    /// The vertex buffer slots, in slot order.
    pub(crate) vertex_buffers: Vec<VertexBuffer>,
    /// The varyings class name. The class is not a schema and carries no layout constants (RN7).
    pub(crate) varyings_name: String,
    /// The varyings class's declaration symbol, which identifies the class.
    pub(crate) varyings_symbol: Symbol,
    /// The varyings fields, in declaration order.
    pub(crate) varyings: Vec<Varying>,
    /// A Vec4f result uses the RN8 return attribute directly.
    pub(crate) fragment_output: Option<FragmentOutput>,
    /// The effective color formats, in attachment order (RN23).
    pub(crate) target_formats: Vec<String>,
    /// The first global color slot of the fragment result (RN24).
    pub(crate) location: u32,
    /// The `GPUIndexFormat` of an indexed draw, when the spec names one (RN18).
    pub(crate) index_format: Option<String>,
    /// The declaration position.
    pub(crate) pos: Pos,
}

impl RenderPipeline {
    pub(crate) fn entries(&self) -> impl Iterator<Item = &Symbol> {
        std::iter::once(&self.vertex_entry).chain(self.fragment_entry.iter())
    }

    pub(crate) fn interface_classes(&self) -> impl Iterator<Item = (&str, &Symbol)> {
        self.vertex_buffers
            .iter()
            .map(|buffer| (buffer.schema.as_str(), &buffer.symbol))
            .chain(std::iter::once((
                self.varyings_name.as_str(),
                &self.varyings_symbol,
            )))
            .chain(
                self.fragment_output
                    .iter()
                    .map(|output| (output.name.as_str(), &output.symbol)),
            )
    }
}

/// Builds one author-facing diagnostic that names `rule`, the single rule it enforces (RN16).
fn diagnostic(rule: &str, message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("{rule}: {} (author)", message.into()),
        pos,
    )
}

/// Builds a diagnostic that names the generator as its source (K15).
///
/// The checker already typed the declaration against the library signature, so a shape the
/// generator cannot read here is a generator defect, never an author mistake.
fn generator_diagnostic(message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("K15: {} (generator)", message.into()),
        pos,
    )
}

pub(crate) struct RenderShape {
    pub(crate) layout_count: usize,
    instance_index: Option<usize>,
    depth_only: bool,
    has_fragment: bool,
}

/// Returns the parameter shape of a render declaration function (RN1, RN2, RN27, RN29).
///
/// The declaring file and name together identify the library function.
pub(crate) fn render_shape(module: &Module, name: &Symbol) -> Option<RenderShape> {
    let declaration = pipeline::function(module, name)?;
    if registered_library(module, &declaration.params.first()?.pos.file) != Some("typegpu.ts") {
        return None;
    }
    let (layout_count, instance_index, depth_only, has_fragment) =
        match crate::base_name(name).as_str() {
            "renderPipeline" => (0, None, false, true),
            "renderPipelineL" => (1, None, false, true),
            "renderPipelineInstanced" => (0, Some(1), false, true),
            "renderPipelineDepth" => (0, None, true, false),
            "renderPipelineDepthL" => (1, None, true, false),
            "renderPipelineDepthFragment" => (0, None, true, true),
            "renderPipelineDepthFragmentL" => (1, None, true, true),
            _ => return None,
        };
    Some(RenderShape {
        layout_count,
        instance_index,
        depth_only,
        has_fragment,
    })
}

/// Reports whether `ty` is the library class of this name.
///
/// The class must come from `typegpu-types.ts` or `typegpu.ts`, so a program class of the same
/// name never matches (RN1).
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn library_named(module: &Module, ty: &Type, name: &str, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(
        matches!(ty, Type::Class(id) if matches!(registered_library(module, &crate::class(module, id.0, "render::library_named", pos)?.pos.file), Some("typegpu-types.ts" | "typegpu.ts")) && crate::class(module, id.0, "render::library_named", pos)?.name == name),
    )
}

/// Returns the program's `@ValueType` class that `ty` names.
///
/// A library vector or matrix class gives `None`, so a vertex schema and a varyings class are
/// always the author's own (RN4, RN7).
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn value_class<'a>(
    module: &'a Module,
    ty: &Type,
    pos: &Pos,
) -> Result<Option<&'a subscript_compiler::hir::ClassDef>, Diagnostic> {
    let Type::Class(id) = ty else {
        return Ok(None);
    };
    let class = crate::class(module, id.0, "render::value_class", pos)?;
    if !class.is_value || registered_library(module, &class.pos.file) == Some("typegpu-types.ts") {
        return Ok(None);
    }

    Ok(Some(class))
}

/// Returns the `GPUVertexFormat` of one vertex attribute type (RN5).
///
/// A matrix, a nested schema, a `FixedArray`, `f16`, and `Vec3h` are not vertex attributes and
/// give `None`, which the caller reports as an RN5 diagnostic.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn vertex_format(
    module: &Module,
    ty: &Type,
    pos: &Pos,
) -> Result<Option<&'static str>, Diagnostic> {
    Ok(Some(match ty {
        Type::F32 => "float32",
        Type::U32 => "uint32",
        Type::I32 => "sint32",
        Type::Class(id)
            if registered_library(
                module,
                &crate::class(module, id.0, "render::vertex_format", pos)?
                    .pos
                    .file,
            ) == Some("typegpu-types.ts") =>
        {
            match crate::class(module, id.0, "render::vertex_format", pos)?
                .name
                .as_str()
            {
                "Vec2f" => "float32x2",
                "Vec3f" => "float32x3",
                "Vec4f" => "float32x4",
                "Vec2u" => "uint32x2",
                "Vec3u" => "uint32x3",
                "Vec4u" => "uint32x4",
                "Vec2i" => "sint32x2",
                "Vec3i" => "sint32x3",
                "Vec4i" => "sint32x4",
                "Vec2h" => "float16x2",
                "Vec4h" => "float16x4",
                _ => return Ok(None),
            }
        }
        _ => return Ok(None),
    }))
}

/// Reads one vertex schema into a vertex buffer slot (RN4).
///
/// `first_location` is the first shader location of this slot. The instance schema's locations
/// continue after the vertex schema's, so the caller passes the vertex schema's attribute count.
///
/// # Errors
///
/// Returns an RN4 diagnostic when the type is not a program `@ValueType` class, and an RN5
/// diagnostic when a field type is not a vertex attribute.
fn vertex_buffer(
    module: &Module,
    ty: &Type,
    slot: u32,
    first_location: u32,
    step_mode: &'static str,
    pos: &Pos,
) -> Result<VertexBuffer, Diagnostic> {
    let class = value_class(module, ty, pos)?.ok_or_else(|| {
        diagnostic(
            "RN4",
            "vertex input is not a program @ValueType class",
            pos.clone(),
        )
    })?;
    let mut attributes = Vec::new();
    for (index, field) in class.fields.iter().enumerate() {
        let format = vertex_format(module, &field.ty, &field.pos)?;
        let Some(format) = format else {
            return Err(diagnostic(
                "RN5",
                format!(
                    "vertex attribute `{}.{}` has unsupported type `{}`",
                    class.name,
                    field.name,
                    pipeline::type_name(module, &field.ty, &field.pos)?
                ),
                field.pos.clone(),
            ));
        };
        attributes.push(VertexAttribute {
            format,
            location: first_location + index as u32,
        });
    }
    Ok(VertexBuffer {
        schema: crate::struct_name(module, class),
        symbol: class.symbol.clone(),
        slot,
        step_mode,
        attributes,
    })
}

/// Reads the varyings class into its declaration and its fields (RN7).
///
/// The `position` field emits `@builtin(position)` and takes no location, so the other fields
/// number from 0 in declaration order. An integer field emits `@interpolate(flat)`.
///
/// # Errors
///
/// Returns an RN7 diagnostic when the type is not a program `@ValueType` class, when it has no
/// `position: Vec4f` field, or when a field type is outside RN7.
fn varyings<'a>(
    module: &'a Module,
    ty: &Type,
    pos: &Pos,
) -> Result<(&'a subscript_compiler::hir::ClassDef, Vec<Varying>), Diagnostic> {
    let class = value_class(module, ty, pos)?.ok_or_else(|| {
        diagnostic(
            "RN7",
            "varyings is not a program @ValueType class",
            pos.clone(),
        )
    })?;
    let position = class.fields.iter().find(|field| field.name == "position");
    let position = match position {
        Some(field) if library_named(module, &field.ty, "Vec4f", &field.pos)? => Some(field),
        _ => None,
    };
    if position.is_none() {
        return Err(diagnostic(
            "RN7",
            format!("varyings `{}` has no `position: Vec4f` field", class.name),
            class.pos.clone(),
        ));
    }
    // WGSL admits one `@builtin(position)` per entry point, so the `position` field takes no
    // location and the other fields number from 0 in declaration order (RN7).
    let mut location = 0;
    let mut fields = Vec::new();
    for field in &class.fields {
        if !varying_type(module, &field.ty, &field.pos)? {
            return Err(diagnostic(
                "RN7",
                format!(
                    "varying field `{}.{}` has unsupported type `{}`",
                    class.name,
                    field.name,
                    pipeline::type_name(module, &field.ty, &field.pos)?
                ),
                field.pos.clone(),
            ));
        }
        let builtin_position = field.name == "position";
        let field_location = (!builtin_position).then_some(location);
        if !builtin_position {
            location += 1;
        }
        let flat = matches!(field.ty, Type::I32 | Type::U32)
            || matches!(&field.ty, Type::Class(id) if registered_library(module, &crate::class(module, id.0, "render::varyings", &field.pos)?.pos.file) == Some("typegpu-types.ts") && matches!(crate::class(module, id.0, "render::varyings", &field.pos)?.name.as_str(), "Vec2i" | "Vec3i" | "Vec4i" | "Vec2u" | "Vec3u" | "Vec4u"));
        fields.push(Varying {
            name: field.name.clone(),
            ty: field.ty.clone(),
            builtin_position,
            location: field_location,
            flat,
        });
    }
    Ok((class, fields))
}

/// Reports whether `ty` is a legal varying field type (RN7).
///
/// The set is `f32`, `i32`, `u32`, and the library `f32`, `i32`, `u32`, and `f16` vectors. A
/// matrix, a schema class, a `FixedArray`, `boolean`, and scalar `f16` are outside it.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn varying_type(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(match ty {
        Type::F32 | Type::I32 | Type::U32 => true,
        Type::Class(id)
            if registered_library(
                module,
                &crate::class(module, id.0, "render::varying_type", pos)?
                    .pos
                    .file,
            ) == Some("typegpu-types.ts") =>
        {
            matches!(
                crate::class(module, id.0, "render::varying_type", pos)?
                    .name
                    .as_str(),
                "Vec2f"
                    | "Vec3f"
                    | "Vec4f"
                    | "Vec2i"
                    | "Vec3i"
                    | "Vec4i"
                    | "Vec2u"
                    | "Vec3u"
                    | "Vec4u"
                    | "Vec2h"
                    | "Vec3h"
                    | "Vec4h"
            )
        }
        _ => false,
    })
}

/// Reports whether the type is `f16` or an `f16` vector, which puts `enable f16;` on the module.
pub(crate) fn type_uses_f16(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(matches!(ty, Type::F16)
        || matches!(ty, Type::Class(id) if registered_library(module, &crate::class(module, id.0, "render::type_uses_f16", pos)?.pos.file) == Some("typegpu-types.ts") && matches!(crate::class(module, id.0, "render::type_uses_f16", pos)?.name.as_str(), "Vec2h" | "Vec3h" | "Vec4h")))
}

/// Reads one string-valued member of a `RenderPipelineSpec` literal (RN12).
///
/// A member reaches the HIR as a string literal, an enum member, or an integer over a string
/// alias, so all three forms resolve to the same text. An unset optional member gives `default`.
///
/// # Errors
///
/// Returns an RN1 diagnostic for nonliteral options or values.
/// Returns a K15 diagnostic for an absent library member or an unset required format.
fn descriptor_string(
    module: &Module,
    expr: &Expr,
    field_name: &str,
    default: &str,
) -> Result<String, Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "RN1",
            "render options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, field_name)? else {
        return Err(generator_diagnostic(
            format!("library RenderPipelineSpec lost its {field_name} field"),
            expr.pos.clone(),
        ));
    };
    match field {
        Some(value) => literal_string(module, value)?.ok_or_else(|| {
            diagnostic(
                "RN1",
                format!("render option `{field_name}` must be a string literal"),
                value.pos.clone(),
            )
        }),
        None if field_name == "format" => Err(generator_diagnostic(
            "library RenderPipelineSpec has no format value",
            expr.pos.clone(),
        )),
        None => Ok(default.to_owned()),
    }
}

fn literal_string(module: &Module, expr: &Expr) -> Result<Option<String>, Diagnostic> {
    Ok(match (&expr.kind, &expr.ty) {
        (ExprKind::Str(value), _) => Some(value.clone()),
        (ExprKind::EnumMember { member, .. }, _) => Some(member.clone()),
        (ExprKind::Int(value), Type::StringAlias(alias)) => {
            let definition = module.string_aliases.get(alias.0).ok_or_else(|| {
                crate::internal("render::literal_string", "missing string alias", &expr.pos)
            })?;
            definition
                .members
                .iter()
                .enumerate()
                .find(|(index, _)| definition.member_discriminant(*index) == Some(*value))
                .map(|(_, member)| member.clone())
        }
        _ => None,
    })
}

fn fragment_output(
    module: &Module,
    ty: &Type,
    pos: &Pos,
    depth_only: bool,
) -> Result<Option<FragmentOutput>, Diagnostic> {
    match (depth_only, ty) {
        (true, Type::Void) => return Ok(None),
        (true, _) => {
            return Err(diagnostic(
                "RN29",
                "depth fragment result must be void; use renderPipelineL with a color target for a color result",
                pos.clone(),
            ));
        }
        (false, Type::Void) => {
            return Err(diagnostic(
                "RN23",
                "use renderPipelineDepthFragment or renderPipelineDepthFragmentL for a void result",
                pos.clone(),
            ));
        }
        (false, _) => {}
    }
    if library_named(module, ty, "Vec4f", pos)? {
        return Ok(None);
    }
    let class = value_class(module, ty, pos)?.ok_or_else(|| {
        diagnostic(
            "RN23",
            "fragment result must be Vec4f or a @ValueType class of Vec4f fields",
            pos.clone(),
        )
    })?;
    let mut fields = Vec::new();
    for field in &class.fields {
        if !library_named(module, &field.ty, "Vec4f", &field.pos)? {
            return Err(diagnostic(
                "RN23",
                format!(
                    "fragment output field `{}.{}` must be Vec4f",
                    class.name, field.name
                ),
                field.pos.clone(),
            ));
        }
        fields.push(field.name.clone());
    }
    if fields.is_empty() {
        return Err(diagnostic(
            "RN23",
            "a fragment output class must have at least one Vec4f field",
            class.pos.clone(),
        ));
    }
    Ok(Some(FragmentOutput {
        symbol: class.symbol.clone(),
        name: crate::struct_name(module, class),
        fields,
    }))
}

fn target_formats(
    module: &Module,
    options: &Expr,
    output: Option<&FragmentOutput>,
) -> Result<Vec<String>, Diagnostic> {
    let format = descriptor_string(module, options, "format", "")?;
    let targets = crate::descriptor_field(module, options, "targets")?.ok_or_else(|| {
        generator_diagnostic(
            "library RenderPipelineSpec lost its targets field",
            options.pos.clone(),
        )
    })?;
    let entries = match targets {
        None => &[][..],
        Some(Expr {
            kind: ExprKind::ArrayLit(entries),
            ..
        }) => entries.as_slice(),
        Some(value) => {
            return Err(diagnostic(
                "RN23",
                "targets must be an array literal",
                value.pos.clone(),
            ))
        }
    };
    match output {
        Some(output) if output.fields.len() != entries.len() => {
            return Err(diagnostic(
                "RN23",
                format!(
                    "fragment result `{}` needs one target per field ({} fields, {} targets)",
                    output.symbol,
                    output.fields.len(),
                    entries.len()
                ),
                options.pos.clone(),
            ));
        }
        None if entries.len() > 1 => {
            return Err(diagnostic(
                "RN23",
                "a Vec4f fragment result accepts at most one target",
                options.pos.clone(),
            ))
        }
        None if entries.is_empty() => return Ok(vec![format]),
        _ => {}
    }
    if let Some(blend) = crate::descriptor_field(module, options, "blend")?.flatten() {
        return Err(diagnostic(
            "RN23",
            "a non-empty targets array cannot use a spec blend",
            blend.pos.clone(),
        ));
    }
    let mut formats = Vec::new();
    for entry in entries {
        let value = crate::descriptor_field(module, entry, "format")?
            .flatten()
            .ok_or_else(|| {
                diagnostic(
                    "RN23",
                    "each targets entry must be a descriptor literal",
                    entry.pos.clone(),
                )
            })?;
        formats.push(literal_string(module, value)?.ok_or_else(|| {
            diagnostic(
                "RN23",
                "each target format must be a literal",
                value.pos.clone(),
            )
        })?);
    }
    if formats.first() != Some(&format) {
        return Err(diagnostic(
            "RN23",
            "format must equal targets[0].format",
            options.pos.clone(),
        ));
    }
    Ok(formats)
}

fn validate_depth_options(module: &Module, options: &Expr) -> Result<(), Diagnostic> {
    if !matches!(&options.kind, ExprKind::DescriptorLit { .. }) {
        return Err(diagnostic(
            "RN1",
            "render options must be a descriptor literal",
            options.pos.clone(),
        ));
    }
    let depth = crate::descriptor_field(module, options, "depthStencil")?.flatten();
    if depth.is_none_or(|value| matches!(&value.kind, ExprKind::Null)) {
        return Err(diagnostic(
            "RN27",
            "depth-only pipeline requires a non-null depthStencil member",
            depth.map_or(&options.pos, |value| &value.pos).clone(),
        ));
    }
    if let Some(targets) = crate::descriptor_field(module, options, "targets")?.flatten() {
        if !matches!(&targets.kind, ExprKind::ArrayLit(entries) if entries.is_empty()) {
            return Err(diagnostic(
                "RN27",
                "depth-only pipeline requires an empty targets array",
                targets.pos.clone(),
            ));
        }
    }
    Ok(())
}

/// Reads the `indexFormat` member of a `RenderPipelineSpec` literal (RN18).
///
/// The member defaults to `undefined`, which gives `None`, and the generator then emits no
/// `_INDEX_FORMAT` constant. The runtime traps when a program sets an index buffer on such a
/// pipeline.
///
/// # Errors
///
/// Returns an RN18 diagnostic when the options are not a descriptor literal or when the value is
/// not a literal.
fn index_format(module: &Module, expr: &Expr) -> Result<Option<String>, Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "RN18",
            "render options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, "indexFormat")? else {
        return Err(generator_diagnostic(
            "library RenderPipelineSpec lost its indexFormat field",
            expr.pos.clone(),
        ));
    };
    match field {
        None => Ok(None),
        Some(Expr {
            kind: ExprKind::Str(value),
            ..
        }) => Ok((value != "undefined").then(|| value.clone())),
        Some(Expr {
            kind: ExprKind::Int(value),
            ty: Type::StringAlias(alias),
            pos,
            ..
        }) => {
            let definition = module.string_aliases.get(alias.0).ok_or_else(|| {
                crate::internal("render::index_format", "missing string alias", pos)
            })?;
            let index = if let Some(wire_values) = &definition.wire_values {
                wire_values
                    .iter()
                    .position(|wire| i64::from(*wire) == *value)
            } else {
                usize::try_from(*value).ok()
            };
            let member = index
                .and_then(|index| definition.members.get(index))
                .ok_or_else(|| {
                    diagnostic("RN18", "indexFormat has an unknown value", pos.clone())
                })?;
            Ok((member != "undefined").then(|| member.clone()))
        }
        Some(value) => Err(diagnostic(
            "RN18",
            "indexFormat must be a literal",
            value.pos.clone(),
        )),
    }
}

/// Reports whether `expr` holds a render pipeline declaration call anywhere inside it (RN1).
fn contains_render_call_expr(module: &Module, expr: &Expr) -> bool {
    if matches!(&expr.kind, ExprKind::Call { callee: Callee::Func(name), args: _, reference_writes: _, box_fill: _ } if render_shape(module, name).is_some())
    {
        return true;
    }
    match &expr.kind {
        ExprKind::Seq { effects, value } => effects
            .iter()
            .chain(std::iter::once(value.as_ref()))
            .any(|item| contains_render_call_expr(module, item)),
        ExprKind::Unary { operand, .. } | ExprKind::Cast(operand) | ExprKind::Length(operand) => {
            contains_render_call_expr(module, operand)
        }
        ExprKind::Binary { left, right, .. } => {
            contains_render_call_expr(module, left) || contains_render_call_expr(module, right)
        }
        ExprKind::Assign { target, value, .. } => {
            contains_render_call_expr(module, target) || contains_render_call_expr(module, value)
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            let receiver = match callee {
                Callee::Value(value) => contains_render_call_expr(module, value),
                Callee::Method { recv, .. } => contains_render_call_expr(module, recv),
                _ => false,
            };
            receiver
                || args
                    .iter()
                    .any(|arg| contains_render_call_expr(module, arg))
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => args
            .iter()
            .any(|arg| contains_render_call_expr(module, arg)),
        ExprKind::DescriptorLit { fields, .. } => fields
            .iter()
            .flatten()
            .any(|value| contains_render_call_expr(module, value)),
        ExprKind::Field { obj, .. } => contains_render_call_expr(module, obj),
        ExprKind::Index { obj, index, .. } => {
            contains_render_call_expr(module, obj) || contains_render_call_expr(module, index)
        }
        ExprKind::Cond { cond, then, els } => {
            contains_render_call_expr(module, cond)
                || contains_render_call_expr(module, then)
                || contains_render_call_expr(module, els)
        }
        _ => false,
    }
}

/// Reports whether `stmt` holds a render pipeline declaration call, nested bodies included.
fn contains_render_call_stmt(module: &Module, stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Let { init, .. } | Stmt::Expr(init) => contains_render_call_expr(module, init),
        Stmt::Return { value, .. } => value
            .as_ref()
            .is_some_and(|value| contains_render_call_expr(module, value)),
        Stmt::If {
            cond, then, els, ..
        } => {
            contains_render_call_expr(module, cond)
                || then
                    .iter()
                    .any(|stmt| contains_render_call_stmt(module, stmt))
                || els.as_ref().is_some_and(|body| {
                    body.iter()
                        .any(|stmt| contains_render_call_stmt(module, stmt))
                })
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            contains_render_call_expr(module, cond)
                || body
                    .iter()
                    .any(|stmt| contains_render_call_stmt(module, stmt))
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            init.as_deref()
                .is_some_and(|stmt| contains_render_call_stmt(module, stmt))
                || cond
                    .as_ref()
                    .is_some_and(|value| contains_render_call_expr(module, value))
                || step
                    .iter()
                    .any(|stmt| contains_render_call_stmt(module, stmt))
                || body
                    .iter()
                    .any(|stmt| contains_render_call_stmt(module, stmt))
        }
        Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
            contains_render_call_expr(module, subject)
                || body
                    .iter()
                    .any(|stmt| contains_render_call_stmt(module, stmt))
        }
        Stmt::Switch { disc, cases, .. } => {
            contains_render_call_expr(module, disc)
                || cases
                    .iter()
                    .flat_map(|case| &case.body)
                    .any(|stmt| contains_render_call_stmt(module, stmt))
        }
        Stmt::Block(body) => body
            .iter()
            .any(|stmt| contains_render_call_stmt(module, stmt)),
        Stmt::Using {
            body, finalizer, ..
        } => {
            body.iter()
                .any(|stmt| contains_render_call_stmt(module, stmt))
                || finalizer.as_ref().is_some_and(|body| {
                    body.iter()
                        .any(|stmt| contains_render_call_stmt(module, stmt))
                })
        }
        Stmt::Try { body, handler, .. } => body
            .iter()
            .chain(handler)
            .any(|stmt| contains_render_call_stmt(module, stmt)),
        Stmt::Throw { value, .. } => contains_render_call_expr(module, value),
        Stmt::Break(_) | Stmt::Continue(_) => false,
    }
}

/// Collects every module-level render pipeline declaration of one program (RN1).
///
/// The result follows the module's global declaration order.
///
/// # Errors
///
/// Returns every RN1 through RN8 violation. The cases include a declaration inside a function
/// and a vertex attribute type outside RN5. A varyings field type outside RN7 and a varyings
/// class with no `position` field also give one.
pub(crate) fn discover(module: &Module) -> Result<Vec<RenderPipeline>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    // A declaration is a module-level `const`, because the generator reads it at compile time. A
    // call inside a function body reaches no generated constant (RN1).
    for function in &module.functions {
        if registered_library(module, &function.pos.file) != Some("typegpu.ts")
            && function
                .body
                .iter()
                .any(|stmt| contains_render_call_stmt(module, stmt))
        {
            diagnostics.push(diagnostic(
                "RN1",
                "a render pipeline declaration appears inside a function",
                function.pos.clone(),
            ));
        }
    }
    let mut pipelines = Vec::new();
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
        let Some(RenderShape {
            layout_count,
            instance_index,
            depth_only,
            has_fragment,
        }) = render_shape(module, callee)
        else {
            continue;
        };
        if global.mutable {
            diagnostics.push(diagnostic(
                "RN1",
                "a render pipeline declaration must be const",
                global.pos.clone(),
            ));
            continue;
        }
        let vertex_name = args
            .first()
            .and_then(|expr| pipeline::named_entry(module, expr));
        let fragment_name = if has_fragment {
            args.get(1)
                .and_then(|expr| pipeline::named_entry(module, expr))
        } else {
            None
        };
        let Some(vertex_name) = vertex_name.filter(|_| !has_fragment || fragment_name.is_some())
        else {
            diagnostics.push(diagnostic(
                "RN1",
                "render kernels must be named functions",
                global.init.pos.clone(),
            ));
            continue;
        };
        let Some(vertex) = pipeline::function(module, vertex_name) else {
            diagnostics.push(generator_diagnostic(
                "a render kernel disappeared from typed HIR",
                global.init.pos.clone(),
            ));
            continue;
        };
        let callback = pipeline::callback_type(module, callee, 0, &global.init.pos)
            .map_err(|error| vec![error])?;
        let mut layouts = Vec::new();
        if layout_count == 1 {
            let ty = callback.params.first().ok_or_else(|| {
                vec![generator_diagnostic(
                    "missing declared layout type",
                    global.pos.clone(),
                )]
            })?;
            match pipeline::layout(module, ty, 0, &global.pos) {
                Ok(layout) => layouts.push(layout),
                Err(error) => diagnostics.push(error),
            }
        }
        let vertex_ty = callback.params.get(layout_count).ok_or_else(|| {
            vec![generator_diagnostic(
                "missing declared vertex type",
                global.pos.clone(),
            )]
        })?;
        let first = match vertex_buffer(module, vertex_ty, 0, 0, "vertex", &global.pos) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                continue;
            }
        };
        let first_location = first.attributes.len() as u32;
        let mut vertex_buffers = vec![first];
        if let Some(instance_index) = instance_index {
            let ty = callback
                .params
                .get(layout_count + instance_index)
                .ok_or_else(|| {
                    vec![generator_diagnostic(
                        "missing declared instance type",
                        global.pos.clone(),
                    )]
                })?;
            match vertex_buffer(module, ty, 1, first_location, "instance", &global.pos) {
                Ok(value) => vertex_buffers.push(value),
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            }
        }
        let (varyings_class, varyings) = match varyings(module, &callback.ret, &vertex.pos) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                continue;
            }
        };
        let varyings_name = crate::struct_name(module, varyings_class);
        let varyings_symbol = varyings_class.symbol.clone();
        let overlaps_vertex = vertex_buffers
            .iter()
            .any(|buffer| buffer.symbol == varyings_symbol);
        let overlaps_binding = layouts
            .iter()
            .flat_map(|layout| &layout.bindings)
            .any(|binding| {
                pipeline::class_symbol(module, &binding.item_ty)
                    .is_some_and(|symbol| *symbol == varyings_symbol)
            });
        // A varyings class carries `@location` attributes and gets no layout, so one class never
        // serves as both a varyings class and a vertex schema or a binding item (RN7).
        if overlaps_vertex || overlaps_binding {
            diagnostics.push(diagnostic(
                "RN7",
                format!("varyings `{varyings_symbol}` is also a vertex schema or binding item"),
                vertex.pos.clone(),
            ));
            continue;
        }
        let Some(options) = args.get(if has_fragment { 2 } else { 1 }) else {
            diagnostics.push(generator_diagnostic(
                "render declaration lost its options argument",
                global.pos.clone(),
            ));
            continue;
        };
        if let Some(value) = crate::descriptor_field(module, options, "depthOnly")
            .map_err(|error| vec![error])?
            .flatten()
        {
            diagnostics.push(diagnostic(
                "RN29",
                "omit depthOnly from the spec literal because the declaration function sets depthOnly",
                value.pos.clone(),
            ));
            continue;
        }
        let fragment_output = if let Some(name) = fragment_name {
            let Some(fragment) = pipeline::function(module, name) else {
                diagnostics.push(generator_diagnostic(
                    "a render kernel disappeared from typed HIR",
                    global.init.pos.clone(),
                ));
                continue;
            };
            match fragment_output(module, &fragment.ret, &fragment.pos, depth_only) {
                Ok(value) => value,
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            }
        } else {
            None
        };
        if depth_only {
            if let Err(error) = validate_depth_options(module, options) {
                diagnostics.push(error);
                continue;
            }
        }
        let location = match crate::descriptor_field(module, options, "location")
            .map_err(|e| vec![e])?
            .flatten()
        {
            None => 0,
            Some(value) => match pipeline::literal_u32(value) {
                Some(location) => location,
                None => {
                    diagnostics.push(diagnostic(
                        "RN24",
                        "location must be a u32 literal",
                        value.pos.clone(),
                    ));
                    continue;
                }
            },
        };
        let target_formats = if depth_only {
            Vec::new()
        } else {
            match target_formats(module, options, fragment_output.as_ref()) {
                Ok(value) => value,
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            }
        };
        let index_format = match index_format(module, options) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                continue;
            }
        };
        // The generator emits none of these three. The read rejects a non-literal value here,
        // and the runtime passes the values into the pipeline descriptor (RN12).
        for (field, default) in [
            ("topology", "triangle-list"),
            ("cullMode", "none"),
            ("frontFace", "ccw"),
        ] {
            if let Err(error) = descriptor_string(module, options, field, default) {
                diagnostics.push(error);
            }
        }
        let pipeline = RenderPipeline {
            declaration: global.name.clone(),
            vertex_entry: vertex_name.clone(),
            fragment_entry: fragment_name.cloned(),
            layouts,
            vertex_buffers,
            varyings_name,
            varyings_symbol,
            varyings,
            fragment_output,
            target_formats,
            location,
            index_format,
            pos: global.pos.clone(),
        };
        if let Some(error) = unreached_binding(module, &pipeline).map_err(|error| vec![error])? {
            diagnostics.push(error);
            continue;
        }
        pipelines.push(pipeline);
    }
    if diagnostics.is_empty() {
        Ok(pipelines)
    } else {
        Err(diagnostics)
    }
}

/// Returns the declaration symbols of the vertex and instance schema classes of every render
/// pipeline.
pub(crate) fn schema_classes(pipelines: &[RenderPipeline]) -> BTreeSet<Symbol> {
    pipelines
        .iter()
        .flat_map(|pipeline| &pipeline.vertex_buffers)
        .map(|buffer| buffer.symbol.clone())
        .collect()
}

/// Collects the bindings that `expr` reads, as `(group, field name)` pairs.
///
/// `layout_params` maps each layout parameter name to its group index, so a field access on a
/// layout parameter is a binding access (PI6). Any other field access descends without a record.
fn binding_reads_expr(
    expr: &Expr,
    layout_params: &BTreeMap<String, usize>,
    out: &mut BTreeSet<(usize, String)>,
) {
    if let ExprKind::Field { obj, name } = &expr.kind {
        if let ExprKind::Local(param, _, _) = &obj.kind {
            if let Some(group) = layout_params.get(param) {
                out.insert((*group, name.clone()));
            }
        }
    }
    match &expr.kind {
        ExprKind::Seq { effects, value } => {
            for item in effects.iter().chain(std::iter::once(value.as_ref())) {
                binding_reads_expr(item, layout_params, out);
            }
        }
        ExprKind::Unary { operand, .. } | ExprKind::Cast(operand) | ExprKind::Length(operand) => {
            binding_reads_expr(operand, layout_params, out)
        }
        ExprKind::Binary { left, right, .. } => {
            binding_reads_expr(left, layout_params, out);
            binding_reads_expr(right, layout_params, out);
        }
        ExprKind::Assign { target, value, .. } => {
            binding_reads_expr(target, layout_params, out);
            binding_reads_expr(value, layout_params, out);
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            match callee {
                Callee::Value(value) => binding_reads_expr(value, layout_params, out),
                Callee::Method { recv, .. } => binding_reads_expr(recv, layout_params, out),
                _ => {}
            }
            for arg in args {
                binding_reads_expr(arg, layout_params, out);
            }
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => {
            for arg in args {
                binding_reads_expr(arg, layout_params, out);
            }
        }
        ExprKind::DescriptorLit { fields, .. } => {
            for value in fields.iter().flatten() {
                binding_reads_expr(value, layout_params, out);
            }
        }
        ExprKind::Field { obj, .. } => binding_reads_expr(obj, layout_params, out),
        ExprKind::Index { obj, index, .. } => {
            binding_reads_expr(obj, layout_params, out);
            binding_reads_expr(index, layout_params, out);
        }
        ExprKind::Cond { cond, then, els } => {
            binding_reads_expr(cond, layout_params, out);
            binding_reads_expr(then, layout_params, out);
            binding_reads_expr(els, layout_params, out);
        }
        _ => {}
    }
}

/// Runs `binding_reads_expr` over every expression the statement holds, nested bodies included.
fn binding_reads_stmt(
    stmt: &Stmt,
    layout_params: &BTreeMap<String, usize>,
    out: &mut BTreeSet<(usize, String)>,
) {
    match stmt {
        Stmt::Let { init, .. } | Stmt::Expr(init) => binding_reads_expr(init, layout_params, out),
        Stmt::Return {
            value: Some(value), ..
        } => binding_reads_expr(value, layout_params, out),
        Stmt::Return { value: None, .. } => {}
        Stmt::If {
            cond, then, els, ..
        } => {
            binding_reads_expr(cond, layout_params, out);
            for item in then {
                binding_reads_stmt(item, layout_params, out);
            }
            if let Some(els) = els {
                for item in els {
                    binding_reads_stmt(item, layout_params, out);
                }
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            binding_reads_expr(cond, layout_params, out);
            for item in body {
                binding_reads_stmt(item, layout_params, out);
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
                binding_reads_stmt(init, layout_params, out);
            }
            if let Some(cond) = cond {
                binding_reads_expr(cond, layout_params, out);
            }
            for item in step {
                binding_reads_stmt(item, layout_params, out);
            }
            for item in body {
                binding_reads_stmt(item, layout_params, out);
            }
        }
        Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
            binding_reads_expr(subject, layout_params, out);
            for item in body {
                binding_reads_stmt(item, layout_params, out);
            }
        }
        Stmt::Switch { disc, cases, .. } => {
            binding_reads_expr(disc, layout_params, out);
            for item in cases.iter().flat_map(|case| &case.body) {
                binding_reads_stmt(item, layout_params, out);
            }
        }
        Stmt::Block(body) => {
            for item in body {
                binding_reads_stmt(item, layout_params, out);
            }
        }
        Stmt::Using {
            body, finalizer, ..
        } => {
            for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                for item in body {
                    binding_reads_stmt(item, layout_params, out);
                }
            }
        }
        Stmt::Try { body, handler, .. } => {
            for item in body.iter().chain(handler) {
                binding_reads_stmt(item, layout_params, out);
            }
        }
        Stmt::Throw { value, .. } => binding_reads_expr(value, layout_params, out),
        Stmt::Break(_) | Stmt::Continue(_) => {}
    }
}

/// Returns the bindings that one entry point reaches, as `(group, field name)` pairs (RN9).
///
/// An entry point the module does not declare gives an empty set, and emission then reports the
/// missing kernel.
///
/// Pipelines with a fragment kernel retain an omitted layout's stage visibility (K1).
/// This includes depth-only pipelines with a fragment kernel.
/// An input attachment needs a fragment read.
fn stage_bindings(
    module: &Module,
    pipeline: &RenderPipeline,
    entry: &Symbol,
) -> BTreeSet<(usize, String)> {
    let Some(kernel) = pipeline::function(module, entry) else {
        return BTreeSet::new();
    };
    let layout_params = kernel
        .params
        .iter()
        .take(pipeline.layouts.len())
        .enumerate()
        .map(|(group, param)| (param.name.clone(), group))
        .collect();
    let mut out = BTreeSet::new();
    if pipeline.fragment_entry.is_some() {
        out.extend(
            pipeline
                .layouts
                .iter()
                .enumerate()
                .skip(kernel.params.len())
                .flat_map(|(group, layout)| {
                    layout
                        .bindings
                        .iter()
                        .filter(|binding| !matches!(binding.kind, BindingKind::InputAttachment(_)))
                        .map(move |binding| (group, binding.name.clone()))
                }),
        );
    }
    for stmt in &kernel.body {
        binding_reads_stmt(stmt, &layout_params, &mut out);
    }

    out
}

/// Reports which entry points read one binding, as `(vertex, fragment)` (RN9).
///
/// The generated layout entry carries the visibility that this pair gives. A binding that
/// neither entry point reaches is an RN9 diagnostic at emission.
pub(crate) fn binding_visibility(
    module: &Module,
    pipeline: &RenderPipeline,
    group: usize,
    name: &str,
) -> Result<(bool, bool), Diagnostic> {
    let key = (group, name.to_owned());

    Ok((
        stage_bindings(module, pipeline, &pipeline.vertex_entry).contains(&key),
        pipeline
            .fragment_entry
            .as_ref()
            .is_some_and(|entry| stage_bindings(module, pipeline, entry).contains(&key)),
    ))
}

/// Returns the RN9 diagnostic of the first binding that neither entry point reaches.
///
/// The binding's visibility comes from the stages that read it, so a binding with no reader has no
/// visibility to emit.
///
fn unreached_binding(
    module: &Module,
    pipeline: &RenderPipeline,
) -> Result<Option<Diagnostic>, Diagnostic> {
    for layout in &pipeline.layouts {
        for binding in &layout.bindings {
            let (vertex, fragment) =
                binding_visibility(module, pipeline, layout.group as usize, &binding.name)?;
            if vertex && matches!(binding.kind, BindingKind::InputAttachment(_)) {
                return Ok(Some(diagnostic(
                    "RN25",
                    "input attachment in a vertex kernel",
                    binding.pos.clone(),
                )));
            }
            if !vertex && !fragment {
                let kernels = if pipeline.fragment_entry.is_some() {
                    "either render kernel"
                } else {
                    "the vertex kernel"
                };
                return Ok(Some(diagnostic(
                    "RN9",
                    format!("binding `{}` is not reached by {kernels}", binding.name),
                    binding.pos.clone(),
                )));
            }
        }
    }

    Ok(None)
}

/// Returns the `(group, field name)` pair that an assignment target names, or `None`.
///
/// `res.particles` and `res.particles[i]` both give the binding, because an index expression is a
/// place inside it (PI6).
fn binding_key(expr: &Expr, layout_params: &BTreeMap<String, usize>) -> Option<(usize, String)> {
    match &expr.kind {
        ExprKind::Field { obj, name } => {
            let ExprKind::Local(param, _, _) = &obj.kind else {
                return None;
            };
            Some((*layout_params.get(param)?, name.clone()))
        }
        ExprKind::Index { obj, .. } => binding_key(obj, layout_params),
        _ => None,
    }
}

/// Collects the bindings that `expr` writes, as `(group, field name)` pairs.
///
/// A write is an assignment whose target is a binding place, or a `set` call on one. `set` is the
/// accessor behind the authored index form (PI5).
fn written_binding_expr(
    expr: &Expr,
    layout_params: &BTreeMap<String, usize>,
    out: &mut Vec<(usize, String)>,
) {
    match &expr.kind {
        ExprKind::Seq { effects, value } => {
            for item in effects.iter().chain(std::iter::once(value.as_ref())) {
                written_binding_expr(item, layout_params, out);
            }
        }
        ExprKind::Assign { target, value, .. } => {
            if let Some(binding) = binding_key(target, layout_params) {
                out.push(binding);
            }
            written_binding_expr(target, layout_params, out);
            written_binding_expr(value, layout_params, out);
        }
        ExprKind::Call {
            callee: Callee::Method { recv, name },
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            if name.source_name() == "set" {
                if let Some(binding) = binding_key(recv, layout_params) {
                    out.push(binding);
                }
            }
            written_binding_expr(recv, layout_params, out);
            for arg in args {
                written_binding_expr(arg, layout_params, out);
            }
        }
        ExprKind::Call {
            callee,
            args,
            reference_writes: _,
            box_fill: _,
        } => {
            if let Callee::Value(value) = callee {
                written_binding_expr(value, layout_params, out);
            }
            for arg in args {
                written_binding_expr(arg, layout_params, out);
            }
        }
        ExprKind::Unary { operand, .. } | ExprKind::Cast(operand) | ExprKind::Length(operand) => {
            written_binding_expr(operand, layout_params, out);
        }
        ExprKind::Binary { left, right, .. } => {
            written_binding_expr(left, layout_params, out);
            written_binding_expr(right, layout_params, out);
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => {
            for arg in args {
                written_binding_expr(arg, layout_params, out);
            }
        }
        ExprKind::DescriptorLit { fields, .. } => {
            for value in fields.iter().flatten() {
                written_binding_expr(value, layout_params, out);
            }
        }
        ExprKind::Field { obj, .. } => {
            written_binding_expr(obj, layout_params, out);
        }
        ExprKind::Index { obj, index, .. } => {
            written_binding_expr(obj, layout_params, out);
            written_binding_expr(index, layout_params, out);
        }
        ExprKind::Cond { cond, then, els } => {
            written_binding_expr(cond, layout_params, out);
            written_binding_expr(then, layout_params, out);
            written_binding_expr(els, layout_params, out);
        }
        _ => {}
    }
}

/// Runs `written_binding_expr` over every expression the statement holds, nested bodies included.
fn written_binding_stmt(
    stmt: &Stmt,
    layout_params: &BTreeMap<String, usize>,
    out: &mut Vec<(usize, String)>,
) {
    match stmt {
        Stmt::Let { init, .. } | Stmt::Expr(init) => {
            written_binding_expr(init, layout_params, out);
        }
        Stmt::Return {
            value: Some(value), ..
        } => written_binding_expr(value, layout_params, out),
        Stmt::If {
            cond, then, els, ..
        } => {
            written_binding_expr(cond, layout_params, out);
            for item in then {
                written_binding_stmt(item, layout_params, out);
            }
            if let Some(body) = els {
                for item in body {
                    written_binding_stmt(item, layout_params, out);
                }
            }
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            written_binding_expr(cond, layout_params, out);
            for item in body {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            if let Some(item) = init {
                written_binding_stmt(item, layout_params, out);
            }
            if let Some(value) = cond {
                written_binding_expr(value, layout_params, out);
            }
            for item in step {
                written_binding_stmt(item, layout_params, out);
            }
            for item in body {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
            written_binding_expr(subject, layout_params, out);
            for item in body {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::Switch { disc, cases, .. } => {
            written_binding_expr(disc, layout_params, out);
            for item in cases.iter().flat_map(|case| &case.body) {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::Block(body) => {
            for item in body {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::Using {
            body, finalizer, ..
        } => {
            for body in [Some(body), finalizer.as_ref()].into_iter().flatten() {
                for item in body {
                    written_binding_stmt(item, layout_params, out);
                }
            }
        }
        Stmt::Try { body, handler, .. } => {
            for item in body.iter().chain(handler) {
                written_binding_stmt(item, layout_params, out);
            }
        }
        Stmt::Throw { value, .. } => written_binding_expr(value, layout_params, out),
        Stmt::Return { value: None, .. } | Stmt::Break(_) | Stmt::Continue(_) => {}
    }
}

/// Rejects a vertex kernel that writes a `MutStorage` binding (RN9).
///
/// # Errors
///
/// Returns an RN9 diagnostic that names the binding. A declaration whose vertex kernel the
/// module does not declare passes, because emission reports that kernel.
pub(crate) fn reject_vertex_storage_writes(
    module: &Module,
    pipeline: &RenderPipeline,
) -> Result<(), Diagnostic> {
    let Some(vertex) = pipeline::function(module, &pipeline.vertex_entry) else {
        return Ok(());
    };
    let layout_params = vertex
        .params
        .iter()
        .take(pipeline.layouts.len())
        .enumerate()
        .map(|(group, param)| (param.name.clone(), group))
        .collect();
    // The walk covers the complete body, so a write in any statement reaches the check (RN16).
    let mut writes = Vec::new();
    for statement in &vertex.body {
        written_binding_stmt(statement, &layout_params, &mut writes);
    }
    for (group, name) in writes {
        let mutable = pipeline
            .layouts
            .get(group)
            .ok_or_else(|| {
                crate::internal(
                    "render::reject_vertex_storage_writes",
                    "missing layout",
                    &vertex.pos,
                )
            })?
            .bindings
            .iter()
            .any(|binding| binding.name == name && binding.kind == BindingKind::MutStorage);
        if !mutable {
            continue;
        }
        return Err(diagnostic(
            "RN9",
            format!("vertex kernel writes storage binding `{name}`"),
            vertex.pos.clone(),
        ));
    }
    Ok(())
}
