//! Typed-HIR schema discovery and validation.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use subscript_compiler::hir::{ClassDef, Module, Symbol};
use subscript_compiler::{Diagnostic, Pos, RuleCode, Type};

use crate::layout::{self, Matrix, Member, Scalar, Struct, TypeTree, Vector};
use crate::registered_library;

/// One schema class and the layout tree that the layout engine measures.
#[derive(Debug, Clone)]
pub(crate) struct Schema {
    /// The class name, as the author declared it.
    pub(crate) name: String,
    /// The struct spelling before WGSL identifier mapping.
    pub(crate) struct_name: String,
    /// The class's declaration symbol, which identifies the class.
    pub(crate) symbol: Symbol,
    /// Support module owners that import this declaration's schema facts.
    pub(crate) support_owners: BTreeSet<String>,
    /// The layout tree, with the members in declaration order (SC2).
    pub(crate) tree: TypeTree,
    /// The class declaration position.
    pub(crate) pos: Pos,
    /// The field declaration positions, in declaration order.
    pub(crate) field_positions: Vec<Pos>,
}

impl Schema {
    /// Identifies this layout and its struct in the generator result.
    pub(crate) fn generated_name(&self) -> String {
        if self.struct_name == self.name {
            self.name.clone()
        } else {
            crate::mapping::ident(&self.struct_name)
        }
    }
}

/// Builds one author-facing diagnostic that names `rule`, the single rule it enforces (SC14).
fn diagnostic(rule: &str, message: impl Into<String>, pos: Pos) -> Diagnostic {
    Diagnostic::new(
        RuleCode::S100,
        format!("{rule}: {} (author)", message.into()),
        pos,
    )
}

/// Reports whether the type is a `Vec2b`, `Vec3b`, or `Vec4b` of `typegpu-types.ts` (K26).
///
/// WGSL gives `bool` no host-shareable layout, so a bool vector is never a schema field.
pub(crate) fn is_bool_vector(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(matches!(ty, Type::Class(id)
        if registered_library(module, &crate::class(module, id.0, "schema::is_bool_vector", pos)?.pos.file) == Some("typegpu-types.ts")
            && matches!(crate::class(module, id.0, "schema::is_bool_vector", pos)?.name.as_str(), "Vec2b" | "Vec3b" | "Vec4b")))
}

/// Reports whether the class is one of the indirect argument schemas of `typegpu-types.ts` (PI17).
///
/// A program writes these into a buffer, so the layout engine sizes them like any schema.
fn is_indirect_schema(module: &Module, class: &ClassDef) -> bool {
    registered_library(module, &class.pos.file) == Some("typegpu-types.ts")
        && matches!(
            class.name.as_str(),
            "DispatchIndirectArgs" | "DrawIndirectArgs" | "DrawIndexedIndirectArgs"
        )
}

/// Reports whether a name match against this class can name a schema (SC1).
///
/// A library class is a vector, a matrix, or a runtime type, never a schema. The indirect argument
/// schemas are the one exception.
fn is_schema_candidate(module: &Module, class: &ClassDef) -> bool {
    !matches!(
        registered_library(module, &class.pos.file),
        Some("webgpu.ts" | "typegpu-types.ts" | "typegpu.ts")
    ) || is_indirect_schema(module, class)
}

/// Returns the component scalar and the lane count of a library vector class name (SC5).
fn vector_shape(name: &str) -> Option<(Scalar, u8)> {
    Some(match name {
        "Vec2f" => (Scalar::F32, 2),
        "Vec3f" => (Scalar::F32, 3),
        "Vec4f" => (Scalar::F32, 4),
        "Vec2i" => (Scalar::I32, 2),
        "Vec3i" => (Scalar::I32, 3),
        "Vec4i" => (Scalar::I32, 4),
        "Vec2u" => (Scalar::U32, 2),
        "Vec3u" => (Scalar::U32, 3),
        "Vec4u" => (Scalar::U32, 4),
        "Vec2h" => (Scalar::F16, 2),
        "Vec3h" => (Scalar::F16, 3),
        "Vec4h" => (Scalar::F16, 4),
        _ => return None,
    })
}

/// Returns the column count and the row count of a library matrix class name (SC5).
fn matrix_shape(name: &str) -> Option<(u8, u8)> {
    Some(match name {
        "Mat2x2f" => (2, 2),
        "Mat3x3f" => (3, 3),
        "Mat4x4f" => (4, 4),
        _ => return None,
    })
}

/// Returns the class alignment override that `@ValueType({ align: n })` declares, for the C layout.
fn class_alignment(class: &ClassDef) -> Option<u32> {
    class.alignment_override.as_ref().map(|value| value.value)
}

/// Builds the layout tree of a vector, matrix, or atomic class of `typegpu-types.ts` (SC5).
///
/// A class that another file declares gives `None`, so a name alone never makes a library type.
/// A matrix reads its column alignment from the `Vec<rows>f` class of the same file.
pub(crate) fn library_tree(module: &Module, class: &ClassDef) -> Option<TypeTree> {
    if registered_library(module, &class.pos.file) != Some("typegpu-types.ts") {
        return None;
    }
    if let Some((scalar, lanes)) = vector_shape(&class.name) {
        return Some(TypeTree::Vector(Vector {
            scalar,
            lanes,
            c_alignment: class_alignment(class),
        }));
    }
    if class.name == "AtomicU32" {
        return Some(TypeTree::Atomic(Scalar::U32));
    }
    if class.name == "AtomicI32" {
        return Some(TypeTree::Atomic(Scalar::I32));
    }
    let (columns, rows) = matrix_shape(&class.name)?;
    let column_name = format!("Vec{rows}f");
    let column_alignment = module
        .classes
        .iter()
        .find(|candidate| {
            registered_library(module, &candidate.pos.file) == Some("typegpu-types.ts")
                && candidate.name == column_name
        })
        .and_then(class_alignment);
    Some(TypeTree::Matrix(Matrix {
        columns,
        rows,
        c_alignment: class_alignment(class),
        column_alignment,
    }))
}

/// Builds one schema's layout tree from the typed HIR.
struct Walker<'a> {
    module: &'a Module,
    /// The class ids on the current path, which turns an infinite descent into an SC3 diagnostic.
    stack: HashSet<usize>,
}

impl Walker<'_> {
    /// Maps one field type to its layout tree. `field_name` and `pos` name the field in a
    /// diagnostic.
    ///
    /// # Errors
    ///
    /// Returns LY8 for `boolean`, SC5 for a bool vector, and SC3 for every other illegal field
    /// type. A nested class descends, so the diagnostic names the innermost field.
    fn type_tree(
        &mut self,
        ty: &Type,
        field_name: &str,
        pos: &Pos,
    ) -> Result<TypeTree, Diagnostic> {
        match ty {
            Type::F32 => Ok(TypeTree::Scalar(Scalar::F32)),
            Type::I32 => Ok(TypeTree::Scalar(Scalar::I32)),
            Type::U32 => Ok(TypeTree::Scalar(Scalar::U32)),
            Type::F16 => Ok(TypeTree::Scalar(Scalar::F16)),
            Type::Bool => Err(diagnostic(
                "LY8",
                format!("field `{field_name}` has WGSL-incompatible type `boolean`. Use `u32`"),
                pos.clone(),
            )),
            Type::FixedArray(element, length) => Ok(TypeTree::Array(
                Box::new(self.type_tree(element, field_name, pos)?),
                *length,
            )),
            Type::Class(id) if is_bool_vector(self.module, ty, pos)? => Err(diagnostic(
                "SC5",
                format!(
                    "field `{field_name}` has non-host-shareable boolean vector type `{}`",
                    crate::class(self.module, id.0, "schema::type_tree", pos)?.name
                ),
                pos.clone(),
            )),
            Type::Class(id)
                if crate::class(self.module, id.0, "schema::type_tree", pos)?.is_value =>
            {
                self.class_tree(id.0, pos)
            }
            other => Err(diagnostic(
                "SC3",
                format!(
                    "field `{field_name}` has illegal schema type `{}`",
                    crate::pipeline::type_name(self.module, other, pos)?
                ),
                pos.clone(),
            )),
        }
    }

    /// Maps one value class to its layout tree, with the members in declaration order (SC2).
    ///
    /// # Errors
    ///
    /// Returns LY9 for a class with no field and SC3 for a value-class cycle. A field type gives
    /// the diagnostics of `type_tree`.
    fn class_tree(&mut self, index: usize, pos: &Pos) -> Result<TypeTree, Diagnostic> {
        let class = crate::class(self.module, index, "schema::class_tree", pos)?;
        // A vector, a matrix, or an atomic is a leaf with its own arithmetic, never a struct.
        if let Some(tree) = library_tree(self.module, class) {
            return Ok(tree);
        }
        if class.fields.is_empty() {
            return Err(diagnostic(
                "LY9",
                format!("schema `{}` has no fields", class.name),
                class.pos.clone(),
            ));
        }
        if !self.stack.insert(index) {
            return Err(diagnostic(
                "SC3",
                format!("schema `{}` contains a value-class cycle", class.name),
                class.pos.clone(),
            ));
        }
        let members = class
            .fields
            .iter()
            .map(|field| {
                Ok(Member {
                    name: field.name.clone(),
                    ty: self.type_tree(&field.ty, &field.name, &field.pos)?,
                })
            })
            .collect::<Result<Vec<_>, Diagnostic>>();
        self.stack.remove(&index);
        Ok(TypeTree::Struct(Struct {
            name: crate::struct_name(self.module, class),
            members: members?,
            c_alignment: class_alignment(class),
        }))
    }
}

/// Compares the C layout with the WGSL layout and returns the SC9 diagnostic when they differ.
///
/// The schema class is the host type, so one layout serves both sides. The check runs field by
/// field first, so the diagnostic names the first field that moves, then the alignment, then the
/// size. No padding field is ever generated: the author reorders or adds an alignment override.
///
/// # Errors
///
/// If a field has no recorded position, returns an internal diagnostic.
fn identity_diagnostic(schema: &Schema) -> Result<Option<Diagnostic>, Diagnostic> {
    let wgsl = layout::wgsl_layout(&schema.tree);
    let c = layout::c_layout(&schema.tree);
    // Field positions and layout members follow the same schema field order.
    for (index, (wgsl_member, c_member)) in wgsl.members.iter().zip(&c.members).enumerate() {
        if wgsl_member.offset != c_member.offset {
            return Ok(Some(diagnostic(
                "SC9",
                format!(
                    "schema `{}` field `{}` has C offset {} and WGSL offset {}. Add an alignment override to the field class or reorder fields",
                    schema.name, wgsl_member.name, c_member.offset, wgsl_member.offset
                ),
                schema.field_positions.get(index).ok_or_else(|| crate::internal("schema::identity_diagnostic", "missing field position", &schema.pos))?.clone(),
            )));
        }
    }
    if wgsl.align != c.align {
        return Ok(Some(diagnostic(
            "SC9",
            format!(
                "schema `{}` has C alignment {} and WGSL alignment {}. Add an alignment override to the field class or reorder fields",
                schema.name, c.align, wgsl.align
            ),
            schema.pos.clone(),
        )));
    }
    if wgsl.size != c.size {
        return Ok(Some(diagnostic(
            "SC9",
            format!(
                "schema `{}` has C size {} and WGSL size {}. Add an alignment override to the field class or reorder fields",
                schema.name, c.size, wgsl.size
            ),
            schema.pos.clone(),
        )));
    }

    Ok(None)
}

/// Returns the message of the first uniform address space violation in `tree` (LY11).
///
/// The uniform space adds two rules to the default layout: an array stride is a multiple of 16,
/// and a struct-typed member sits at a multiple of 16. `path` is the dotted member path, empty at
/// the root, and it reaches the message so that the author finds the member.
fn uniform_violation(tree: &TypeTree, path: &str) -> Option<String> {
    match tree {
        TypeTree::Array(element, _) => {
            let stride = layout::wgsl_layout(tree).stride.unwrap_or(0);
            if !stride.is_multiple_of(16) {
                return Some(format!(
                    "member `{path}` has array stride {stride}, not a multiple of 16"
                ));
            }
            uniform_violation(element, path)
        }
        TypeTree::Struct(structure) => {
            let layout = layout::wgsl_layout(tree);
            for (member, member_layout) in structure.members.iter().zip(layout.members) {
                let member_path = if path.is_empty() {
                    member.name.clone()
                } else {
                    format!("{path}.{}", member.name)
                };
                if matches!(member.ty, TypeTree::Struct(_))
                    && !member_layout.offset.is_multiple_of(16)
                {
                    return Some(format!(
                        "member `{member_path}` has struct offset {}, not a multiple of 16",
                        member_layout.offset
                    ));
                }
                if let Some(violation) = uniform_violation(&member.ty, &member_path) {
                    return Some(violation);
                }
            }
            None
        }
        TypeTree::Scalar(_) | TypeTree::Vector(_) | TypeTree::Matrix(_) | TypeTree::Atomic(_) => {
            None
        }
    }
}

/// Returns the declaration symbols of the schema classes that a `Uniform<T>` wrapper carries
/// (PI7).
///
/// The checker instantiates one class per `T`, so the module holds a `Uniform<...>` class for every
/// uniform binding item. The caller runs the LY11 check on these schemas alone.
///
/// # Errors
///
/// If a wrapper names a class the module does not hold, returns an internal diagnostic.
fn uniform_schema_classes(module: &Module) -> Result<BTreeSet<Symbol>, Diagnostic> {
    let mut classes = BTreeSet::new();
    for class in &module.classes {
        if registered_library(module, &class.pos.file) != Some("typegpu.ts")
            || class.is_value
            || !class.name.starts_with("Uniform<")
        {
            continue;
        }
        // The host body stores the value in `values`, so that field's type names `T` (PI5).
        let Some(field) = class.fields.iter().find(|field| field.name == "values") else {
            continue;
        };
        let ty = match &field.ty {
            Type::Array(element) => element.as_ref(),
            ty => ty,
        };
        if let Type::Class(id) = ty {
            classes.insert(
                crate::class(module, id.0, "schema::uniform_schema_classes", &field.pos)?
                    .symbol
                    .clone(),
            );
        }
    }
    Ok(classes)
}

/// Adds the class at `index` and the classes its fields reach to `reachable` (SC1).
///
/// A field of another schema is a schema use, so a nested class becomes a schema without a name in
/// `intended`. A class already in the set stops the descent, so a cycle terminates here.
///
/// # Errors
///
/// If a field names a class the module does not hold, returns an internal diagnostic.
fn collect_reachable(
    module: &Module,
    index: usize,
    reachable: &mut BTreeSet<usize>,
    pos: &Pos,
) -> Result<(), Diagnostic> {
    if !reachable.insert(index) {
        return Ok(());
    }
    for field in &crate::class(module, index, "schema::collect_reachable", pos)?.fields {
        collect_type_reachable(module, &field.ty, reachable, &field.pos)?;
    }

    Ok(())
}

/// Descends one field type and adds the schema classes it reaches to `reachable`.
///
/// A library vector, a matrix, an atomic, and a bool vector are leaves that carry no member, so
/// none of them enters the set. An illegal field type stays for the walker to reject.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn collect_type_reachable(
    module: &Module,
    ty: &Type,
    reachable: &mut BTreeSet<usize>,
    pos: &Pos,
) -> Result<(), Diagnostic> {
    match ty {
        Type::FixedArray(element, _) => collect_type_reachable(module, element, reachable, pos)?,
        Type::Class(id)
            if crate::class(module, id.0, "schema::collect_type_reachable", pos)?.is_value
                && library_tree(
                    module,
                    crate::class(module, id.0, "schema::collect_type_reachable", pos)?,
                )
                .is_none()
                && !is_bool_vector(module, ty, pos)? =>
        {
            collect_reachable(module, id.0, reachable, pos)?;
        }
        _ => {}
    }

    Ok(())
}

/// The support key and source position of an imported schema fact.
#[derive(PartialEq, Eq)]
pub(crate) struct SchemaImport {
    pub(crate) owner: String,
    pub(crate) pos: Pos,
}

/// Attributes a schema rejection to each support import that requested the class.
fn report_import_error(
    errors: &mut Vec<Diagnostic>,
    error: Diagnostic,
    sites: Option<&Vec<&SchemaImport>>,
) {
    if let Some(sites) = sites {
        for site in sites {
            errors.push(crate::with_import_note(
                error.clone(),
                &site.owner,
                &site.pos,
            ));
        }
    } else {
        errors.push(error);
    }
}

/// Collects every schema class that the schema uses reach, with its layout tree.
///
/// `intended` holds the declaration symbols of the classes that the bindings, the vertex buffers,
/// and the kernels require. `imported` holds the schema names that the support-module import
/// requires. An import carries only a name, so a name resolves to the schema candidate of that
/// name. Each imported name keeps its import position. The
/// result follows the module's class declaration order, not the order of the uses.
///
/// # Errors
///
/// Returns every violation of the reachable classes. SC1 names a class that is not a schema, and
/// SC3 or SC5 names an illegal field type. SC9 names a layout mismatch, SC10 a uniform
/// violation, and SC11 a field name that holds `_` or starts with `#`.
pub(crate) fn discover(
    module: &Module,
    intended: &BTreeSet<Symbol>,
    imported: &std::collections::BTreeMap<String, Vec<SchemaImport>>,
) -> Result<Vec<Schema>, Vec<Diagnostic>> {
    let uniform_classes = uniform_schema_classes(module).map_err(|error| vec![error])?;
    let mut schemas = Vec::new();
    let mut diagnostics = Vec::new();
    let mut reachable = BTreeSet::new();
    // Each use resolves to the index of a schema candidate, or to `None` when no candidate
    // matches. The set orders the uses by source name and drops a repeated use of one class.
    let candidate = |matches: &dyn Fn(&ClassDef) -> bool| {
        module
            .classes
            .iter()
            .position(|class| matches(class) && is_schema_candidate(module, class))
    };
    let mut uses = BTreeSet::new();
    let mut sites_by_class = BTreeMap::<usize, Vec<&SchemaImport>>::new();
    for (name, sites) in imported {
        let (schemas, others): (Vec<_>, Vec<_>) = module
            .classes
            .iter()
            .enumerate()
            .filter(|(_, class)| class.name == *name && is_schema_candidate(module, class))
            .partition(|(_, class)| class.is_value && !class.is_boundary);
        for site in sites {
            let local = |(_, class): &(usize, &ClassDef)| {
                subscript_compiler::module_key(&class.pos.file) == site.owner
            };
            let index = match (schemas.iter().find(|c| local(c)), schemas.as_slice()) {
                (Some((index, _)), _) | (None, [(index, _)]) => Some(*index),
                (None, [(_, first), (_, second), ..]) => {
                    return Err(vec![crate::class_collision(
                        name,
                        &first.pos,
                        &second.pos,
                        &format!("ambiguous schema import from `{}.typegpu`", site.owner),
                    )])
                }
                // Keep the declaration position for SC1 when the import has no schema.
                (None, []) => others
                    .iter()
                    .find(|c| local(c))
                    .or(others.first())
                    .map(|(index, _)| *index),
            };
            if let Some(index) = index {
                sites_by_class.entry(index).or_default().push(site);
            }
            uses.insert((name.clone(), index));
        }
    }
    uses.extend(intended.iter().map(|symbol| {
        (
            symbol.source_name(),
            candidate(&|class| class.symbol == *symbol),
        )
    }));
    // First pass: resolve each use to a class and collect the classes its fields reach.
    for (name, index) in uses {
        let Some((index, class)) =
            index.and_then(|index| module.classes.get(index).map(|class| (index, class)))
        else {
            let missing =
                |pos: &Pos| diagnostic("SC1", format!("`{name}` is not a schema"), pos.clone());
            if let Some(sites) = imported.get(&name) {
                diagnostics.extend(sites.iter().map(|site| {
                    crate::with_import_note(missing(&site.pos), &site.owner, &site.pos)
                }));
            } else {
                diagnostics.push(missing(&module.entry_pos));
            }
            continue;
        };
        if !class.is_value || class.is_boundary {
            report_import_error(
                &mut diagnostics,
                diagnostic(
                    "SC1",
                    format!("`{name}` is not a schema"),
                    class.pos.clone(),
                ),
                sites_by_class.get(&index),
            );
            continue;
        }
        collect_reachable(module, index, &mut reachable, &class.pos)
            .map_err(|error| vec![error])?;
    }
    // Second pass: walk the reachable classes in declaration order, which fixes the result order.
    // Every violation lands in `diagnostics`, so one run reports every schema defect.
    for (index, class) in module.classes.iter().enumerate() {
        if !reachable.contains(&index) {
            continue;
        }
        for field in &class.fields {
            // `X_OFFSET_a_b` must name one field, so a field name with `_` is ambiguous (SC11).
            if field.name.starts_with('#') {
                diagnostics.push(diagnostic(
                    "SC11",
                    format!("schema `{}` field `{}` is a private name, which cannot name a layout constant", class.name, field.name),
                    field.pos.clone(),
                ));
            } else if field.name.contains('_') {
                diagnostics.push(diagnostic(
                    "SC11",
                    format!(
                        "schema `{}` field `{}` contains `_`, which makes layout constant names ambiguous",
                        class.name, field.name
                    ),
                    field.pos.clone(),
                ));
            }
        }
        let mut walker = Walker {
            module,
            stack: HashSet::new(),
        };
        match walker.class_tree(index, &class.pos) {
            Ok(tree) => {
                let schema = Schema {
                    name: class.name.clone(),
                    struct_name: crate::struct_name(module, class),
                    symbol: class.symbol.clone(),
                    tree,
                    pos: class.pos.clone(),
                    support_owners: sites_by_class
                        .get(&index)
                        .into_iter()
                        .flatten()
                        .map(|site| site.owner.clone())
                        .collect(),
                    field_positions: class.fields.iter().map(|field| field.pos.clone()).collect(),
                };
                // The uniform check reads the WGSL layout, so it runs on a schema whose two
                // layouts already agree (SC9, then SC10).
                if let Some(error) = identity_diagnostic(&schema).map_err(|error| vec![error])? {
                    diagnostics.push(error);
                } else if uniform_classes.contains(&schema.symbol) {
                    if let Some(message) = uniform_violation(&schema.tree, "") {
                        diagnostics.push(diagnostic(
                            "SC10",
                            format!(
                                "uniform schema `{}` {message}. Add `@ValueType({{ align: 16 }})` to the member class or wrap the array element",
                                schema.name
                            ),
                            schema.pos.clone(),
                        ));
                    }
                }
                schemas.push(schema);
            }
            Err(error) if error.message.starts_with("SC3:") => {
                report_import_error(&mut diagnostics, error, sites_by_class.get(&index))
            }
            Err(error) => diagnostics.push(error),
        }
    }
    if diagnostics.is_empty() {
        Ok(schemas)
    } else {
        Err(diagnostics)
    }
}
