//! Pipeline declarations, layouts, and binding-wrapper discovery.

use std::collections::BTreeSet;

use crate::registered_library;

use subscript_compiler::hir::{Callee, ClassDef, Expr, ExprKind, Function, Module, Stmt, Symbol};
use subscript_compiler::{Diagnostic, Pos, RuleCode, Type};

/// The address space and the resource kind of one layout binding (PI5, TX1).
///
/// `Guard` is the hidden uniform binding of a guarded declaration (PI15). It reaches the layout
/// spec and no resources class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindingKind {
    Uniform,
    Storage,
    MutStorage,
    InputAttachment(u32),
    Texture(TextureSampleType, TextureViewDimension),
    StorageTexture(
        StorageTextureFormat,
        StorageTextureAccess,
        TextureViewDimension,
    ),
    Sampler,
    ComparisonSampler,
    Guard,
}

/// The sampled type of a texture binding (TX1, TX15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureSampleType {
    Float,
    Depth,
}

/// The view dimension of a texture binding (TX1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureViewDimension {
    TwoD,
    TwoDArray,
    Cube,
}

impl TextureViewDimension {
    /// Returns the dimension of the emitted WGSL texture type, such as `2d_array`.
    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            Self::TwoD => "2d",
            Self::TwoDArray => "2d_array",
            Self::Cube => "cube",
        }
    }

    /// Returns the `GPUTextureViewDimension` value that the generated layout spec carries.
    pub(crate) fn webgpu(self) -> &'static str {
        match self {
            Self::TwoD => "2d",
            Self::TwoDArray => "2d-array",
            Self::Cube => "cube",
        }
    }
}

impl TextureSampleType {
    /// Returns the WGSL type of the sampled texture.
    pub(crate) fn wgsl(self, dimension: TextureViewDimension) -> String {
        match self {
            Self::Float => format!("texture_{}<f32>", dimension.wgsl()),
            Self::Depth => format!("texture_depth_{}", dimension.wgsl()),
        }
    }

    /// Returns the `GPUTextureSampleType` value that the generated layout spec carries.
    pub(crate) fn webgpu(self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Depth => "depth",
        }
    }
}

/// The format of a storage texture binding (TX1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StorageTextureFormat {
    Rgba8unorm,
    Rgba16float,
    R32float,
    Rgba32float,
}

/// The access mode of a storage texture binding (TX1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StorageTextureAccess {
    Write,
    Read,
    ReadWrite,
}

impl StorageTextureAccess {
    /// Returns the access argument of the emitted WGSL `texture_storage_2d` type.
    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::ReadWrite => "read_write",
        }
    }

    /// Returns the `GPUStorageTextureAccess` value that the generated layout spec carries.
    pub(crate) fn webgpu(self) -> &'static str {
        match self {
            Self::Write => "write-only",
            Self::Read => "read-only",
            Self::ReadWrite => "read-write",
        }
    }

    /// Reports whether a kernel can call `dimensions` and `load` on a binding with this access.
    pub(crate) fn can_read(self) -> bool {
        matches!(self, Self::Read | Self::ReadWrite)
    }

    /// Reports whether a kernel can call `store` on a binding with this access.
    pub(crate) fn can_write(self) -> bool {
        matches!(self, Self::Write | Self::ReadWrite)
    }
}

impl StorageTextureFormat {
    /// Returns the format argument of the emitted WGSL `texture_storage_2d` type.
    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            Self::Rgba8unorm => "rgba8unorm",
            Self::Rgba16float => "rgba16float",
            Self::R32float => "r32float",
            Self::Rgba32float => "rgba32float",
        }
    }

    /// Returns the `GPUTextureFormat` value that the generated layout spec carries.
    pub(crate) fn webgpu(self) -> &'static str {
        self.wgsl()
    }
}

impl BindingKind {
    /// Returns the address space of the emitted WGSL `var` declaration.
    ///
    /// A texture and a sampler declare no address space, so both give the empty string.
    pub(crate) fn wgsl(self) -> &'static str {
        match self {
            Self::Uniform => "uniform",
            Self::Storage => "storage, read",
            Self::MutStorage => "storage, read_write",
            Self::Guard => "uniform",
            Self::InputAttachment(_)
            | Self::Texture(_, _)
            | Self::StorageTexture(_, _, _)
            | Self::Sampler
            | Self::ComparisonSampler => "",
        }
    }

    /// Returns the `kind` value that the generated layout spec entry carries.
    pub(crate) fn webgpu(self) -> &'static str {
        match self {
            Self::Uniform => "uniform",
            Self::Storage => "read-only-storage",
            Self::MutStorage => "storage",
            Self::InputAttachment(_) => "inputAttachment",
            Self::Texture(_, _) => "texture",
            Self::StorageTexture(_, _, _) => "storageTexture",
            Self::Sampler => "sampler",
            Self::ComparisonSampler => "comparisonSampler",
            Self::Guard => "guard",
        }
    }

    /// Reports whether a `GPUBuffer` fills the binding, which every guard binding also does.
    pub(crate) fn is_buffer(self) -> bool {
        matches!(
            self,
            Self::Uniform | Self::Storage | Self::MutStorage | Self::Guard
        )
    }
}

/// One binding of a layout class.
#[derive(Debug, Clone)]
pub(crate) struct Binding {
    /// The source name of the layout field.
    pub(crate) name: String,
    /// The binding index, which is the field's declaration position from 0 (PI3).
    pub(crate) index: u32,
    /// The address space and the resource kind.
    pub(crate) kind: BindingKind,
    /// The wrapper's item type `T`, which sizes the binding.
    pub(crate) item_ty: Type,
    /// The field declaration position.
    pub(crate) pos: Pos,
}

/// One layout class of a pipeline declaration (PI3).
#[derive(Debug, Clone)]
pub(crate) struct Layout {
    /// The layout class name.
    pub(crate) name: String,
    /// The layout class's declaration symbol, which identifies the class.
    pub(crate) symbol: Symbol,
    /// The bind group index, which is the kernel's parameter order (PI2).
    pub(crate) group: u32,
    /// The bindings, in field declaration order. A guarded declaration appends its guard last.
    pub(crate) bindings: Vec<Binding>,
}

/// Returns the fields that occur in more than one group of a module.
pub(crate) fn shared_binding_fields(layouts: &[Layout]) -> BTreeSet<&str> {
    let mut seen = BTreeSet::new();
    layouts
        .iter()
        .flat_map(|layout| &layout.bindings)
        .map(|binding| binding.name.as_str())
        .filter(|name| !seen.insert(*name))
        .collect()
}

/// One compute pipeline declaration (PI1).
#[derive(Debug, Clone)]
pub(crate) struct Pipeline {
    /// The module-level `const` name that carries the declaration.
    pub(crate) declaration: String,
    /// The kernel function's declaration symbol. Its source name is the WGSL entry point.
    pub(crate) entry: Symbol,
    /// The workgroup size, from the descriptor literal.
    pub(crate) workgroup: [u32; 3],
    /// Whether sequential host simulation keeps the kernel's behavior (CL2).
    pub(crate) host_runnable: bool,
    /// Whether the declaration owns a hidden guard binding (PI15).
    pub(crate) guarded: bool,
    /// The layout classes, in group order from 0.
    pub(crate) layouts: Vec<Layout>,
    /// The declaration position.
    pub(crate) pos: Pos,
}

/// Builds one author-facing diagnostic that names `rule`, the single rule it enforces (PI13).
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

/// Returns the class name of a class type, and `None` for every other type.
pub(crate) fn class_name<'a>(module: &'a Module, ty: &Type) -> Option<&'a str> {
    let Type::Class(id) = ty else { return None };
    module.classes.get(id.0).map(|class| class.name.as_str())
}

/// Returns the declaration symbol of a class type, and `None` for every other type.
pub(crate) fn class_symbol<'a>(module: &'a Module, ty: &Type) -> Option<&'a Symbol> {
    let Type::Class(id) = ty else { return None };
    module.classes.get(id.0).map(|class| &class.symbol)
}

/// Renders one type the way the checker prints it, for a diagnostic message.
pub(crate) fn type_name(module: &Module, ty: &Type, pos: &Pos) -> Result<String, Diagnostic> {
    // Type display requires infallible callbacks. A missing name invalidates the complete result.
    let error = std::cell::RefCell::new(None);
    let name = |value: Option<&str>, table: &str, index: usize| {
        value.map(str::to_owned).unwrap_or_else(|| {
            *error.borrow_mut() = Some(crate::internal(
                "pipeline::type_name",
                format!("missing {table} {index}"),
                pos,
            ));
            String::new()
        })
    };
    let text = subscript_compiler::types::display_type(
        ty,
        &|id| {
            name(
                module.classes.get(id.0).map(|item| item.name.as_str()),
                "class",
                id.0,
            )
        },
        &|id| {
            name(
                module.enums.get(id.0).map(|item| item.name.as_str()),
                "enum",
                id.0,
            )
        },
        &|id| {
            name(
                module
                    .string_aliases
                    .get(id.0)
                    .map(|item| item.name.as_str()),
                "string alias",
                id.0,
            )
        },
    );
    match error.into_inner() {
        Some(error) => Err(error),
        None => Ok(text),
    }
}

/// Returns the class definition when the type is a class that `typegpu.ts` declares.
///
/// The file that declares a class identifies a library class. The class name alone never does.
pub(crate) fn library_class<'a>(
    module: &'a Module,
    ty: &Type,
) -> Option<&'a subscript_compiler::hir::ClassDef> {
    let Type::Class(id) = ty else { return None };
    module
        .classes
        .get(id.0)
        .filter(|class| registered_library(module, &class.pos.file) == Some("typegpu.ts"))
}

/// Classifies a sampled texture or sampler declared in `typegpu.ts`.
pub(crate) fn sampled_binding_kind(class_name: &str) -> Option<BindingKind> {
    match class_name {
        "TextureDepth2d" => Some(BindingKind::Texture(
            TextureSampleType::Depth,
            TextureViewDimension::TwoD,
        )),
        "TextureDepthCube" => Some(BindingKind::Texture(
            TextureSampleType::Depth,
            TextureViewDimension::Cube,
        )),
        "Sampler" => Some(BindingKind::Sampler),
        "ComparisonSampler" => Some(BindingKind::ComparisonSampler),
        name if name.starts_with("Texture2d<") => Some(BindingKind::Texture(
            TextureSampleType::Float,
            TextureViewDimension::TwoD,
        )),
        name if name.starts_with("Texture2dArray<") => Some(BindingKind::Texture(
            TextureSampleType::Float,
            TextureViewDimension::TwoDArray,
        )),
        _ => None,
    }
}

/// Classifies one layout field type as a binding wrapper and returns its item type (PI5, TX1).
///
/// The result is `None` when the type is not a library wrapper, which the caller reports as a PI3
/// violation. A buffer wrapper carries its `T` in the host body's `values` array, and a storage
/// texture carries its format marker in `formats`.
///
/// # Errors
///
/// Returns a TX1 diagnostic for a sampled color texture type outside `f32` or a storage texture
/// format outside the marker set. A missing library marker field gives a generator diagnostic.
fn wrapper(
    module: &Module,
    input_index: u32,
    ty: &Type,
    pos: &Pos,
) -> Result<Option<(BindingKind, Type)>, Diagnostic> {
    let Some(class) = library_class(module, ty) else {
        return Ok(None);
    };
    let kind = if class.name.starts_with("Uniform<") {
        BindingKind::Uniform
    } else if class.name.starts_with("Storage<") {
        BindingKind::Storage
    } else if class.name.starts_with("MutStorage<") {
        BindingKind::MutStorage
    } else if let Some(kind) = sampled_binding_kind(&class.name).or_else(|| {
        class
            .name
            .starts_with("InputAttachment<")
            .then_some(BindingKind::InputAttachment(input_index))
    }) {
        match kind {
            BindingKind::Sampler | BindingKind::ComparisonSampler => {
                return Ok(Some((kind, ty.clone())));
            }
            BindingKind::Texture(TextureSampleType::Depth, _) => {
                return Ok(Some((kind, Type::F32)));
            }
            _ => {}
        }
        let Some(values) = class.fields.iter().find(|field| field.name == "values") else {
            return Err(generator_diagnostic(
                "library texture wrapper lost its typed marker field",
                pos.clone(),
            ));
        };
        let Type::Array(item) = &values.ty else {
            return Err(generator_diagnostic(
                "library texture wrapper typed marker is not an array",
                pos.clone(),
            ));
        };
        if item.as_ref() != &Type::F32 {
            if matches!(kind, BindingKind::InputAttachment(_)) {
                return Err(diagnostic(
                    "RN25",
                    "input attachment type must be f32",
                    pos.clone(),
                ));
            }
            return Err(diagnostic(
                "TX1",
                "texture sample type must be f32",
                pos.clone(),
            ));
        }
        return Ok(Some((kind, Type::F32)));
    } else if class.name.starts_with("StorageTexture2d<")
        || class.name.starts_with("ReadStorageTexture2d<")
        || class.name.starts_with("ReadWriteStorageTexture2d<")
        || class.name.starts_with("ReadStorageTexture2dArray<")
        || class.name.starts_with("WriteStorageTexture2dArray<")
    {
        let access = if class.name.starts_with("ReadWriteStorageTexture2d<") {
            StorageTextureAccess::ReadWrite
        } else if class.name.starts_with("ReadStorageTexture2d<")
            || class.name.starts_with("ReadStorageTexture2dArray<")
        {
            StorageTextureAccess::Read
        } else {
            StorageTextureAccess::Write
        };
        let Some(formats) = class.fields.iter().find(|field| field.name == "formats") else {
            return Err(generator_diagnostic(
                "library storage texture wrapper lost its format marker field",
                pos.clone(),
            ));
        };
        let Type::Array(item) = &formats.ty else {
            return Err(generator_diagnostic(
                "library storage texture wrapper format marker is not an array",
                pos.clone(),
            ));
        };
        let marker = library_class(module, item).and_then(|marker| match marker.name.as_str() {
            "Rgba8unorm" => Some(StorageTextureFormat::Rgba8unorm),
            "Rgba16float" => Some(StorageTextureFormat::Rgba16float),
            "R32float" => Some(StorageTextureFormat::R32float),
            "Rgba32float" => Some(StorageTextureFormat::Rgba32float),
            _ => None,
        });
        let Some(format) = marker else {
            return Err(diagnostic(
                "TX1",
                "storage texture format must be a float-channel library marker",
                pos.clone(),
            ));
        };
        return Ok(Some((
            BindingKind::StorageTexture(
                format,
                access,
                if class.name.contains("Texture2dArray<") {
                    TextureViewDimension::TwoDArray
                } else {
                    TextureViewDimension::TwoD
                },
            ),
            (**item).clone(),
        )));
    } else {
        return Ok(None);
    };
    let Some(values) = class.fields.iter().find(|field| field.name == "values") else {
        return Ok(None);
    };
    let Type::Array(item) = &values.ty else {
        return Ok(None);
    };
    Ok(Some((kind, (**item).clone())))
}

/// Reports whether `ty` is a legal item type for a buffer binding wrapper (PI5).
///
/// The set is `f32`, `i32`, `u32`, a schema class, and a library vector or matrix. A library
/// runtime class and a bool vector are outside it.
///
/// # Errors
///
/// If the type names a class the module does not hold, returns an internal diagnostic.
fn allowed_binding_item(module: &Module, ty: &Type, pos: &Pos) -> Result<bool, Diagnostic> {
    Ok(match ty {
        Type::F32 | Type::I32 | Type::U32 => true,
        Type::Class(id) => {
            let class = crate::class(module, id.0, "pipeline::allowed_binding_item", pos)?;
            class.is_value
                && (registered_library(module, &class.pos.file) != Some("typegpu.ts"))
                && (registered_library(module, &class.pos.file) != Some("webgpu.ts"))
                && !crate::schema::is_bool_vector(module, ty, pos)?
        }
        _ => false,
    })
}

/// Reports whether `statement` is the assignment `this.<field> = <parameter>` (PI3).
fn assigns_field(statement: &Stmt, field: &str, parameter: &str) -> bool {
    let Stmt::Expr(expr) = statement else {
        return false;
    };
    let ExprKind::Assign {
        op: None,
        target,
        value,
        ..
    } = &expr.kind
    else {
        return false;
    };
    let ExprKind::Field { obj, name, .. } = &target.kind else {
        return false;
    };
    if !matches!(obj.kind, ExprKind::This) || name != field {
        return false;
    }
    matches!(&value.kind, ExprKind::Local(local, _, _) if local == parameter)
}

/// Returns the position of `statement` when the statement carries one.
fn statement_pos(statement: &Stmt) -> Option<Pos> {
    match statement {
        Stmt::Expr(expr) => Some(expr.pos.clone()),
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
        | Stmt::Using { pos, .. } => Some(pos.clone()),
        Stmt::Break(pos) | Stmt::Continue(pos) => Some(pos.clone()),
        Stmt::Block(body) => body.first().and_then(statement_pos),
    }
}

/// Checks the constructor of a layout class against PI3.
///
/// The constructor takes one parameter per field, in declaration order, each typed as its field.
/// The body is the assignments `this.<field> = <parameter>` in the same order and nothing else.
/// The generator reads the field list, so one spelling serves every layout class.
///
/// # Errors
///
/// A class with no constructor, and a constructor of any other form, give a PI3 diagnostic that
/// names the class and the first departure.
fn layout_constructor(class: &ClassDef) -> Result<(), Diagnostic> {
    let Some(ctor) = &class.ctor else {
        return Err(diagnostic(
            "PI3",
            format!("layout class `{}` declares no constructor", class.name),
            class.pos.clone(),
        ));
    };
    for (index, field) in class.fields.iter().enumerate() {
        let Some(parameter) = ctor.params.get(index) else {
            return Err(diagnostic(
                "PI3",
                format!(
                    "layout constructor of `{}` declares no parameter for field `{}`",
                    class.name, field.name
                ),
                ctor.pos.clone(),
            ));
        };
        if parameter.ty != field.ty {
            return Err(diagnostic(
                "PI3",
                format!(
                    "layout constructor parameter `{}` of `{}` is not the type of field `{}`",
                    parameter.name, class.name, field.name
                ),
                parameter.pos.clone(),
            ));
        }
        let Some(statement) = ctor.body.get(index) else {
            return Err(diagnostic(
                "PI3",
                format!(
                    "layout constructor of `{}` omits the assignment `this.{} = {}`",
                    class.name, field.name, parameter.name
                ),
                ctor.pos.clone(),
            ));
        };
        if !assigns_field(statement, &field.name, &parameter.name) {
            return Err(diagnostic(
                "PI3",
                format!(
                    "layout constructor of `{}` holds a statement that is not `this.{} = {}`",
                    class.name, field.name, parameter.name
                ),
                statement_pos(statement).unwrap_or_else(|| ctor.pos.clone()),
            ));
        }
    }
    if let Some(parameter) = ctor.params.get(class.fields.len()) {
        return Err(diagnostic(
            "PI3",
            format!(
                "layout constructor of `{}` declares the parameter `{}` that names no field",
                class.name, parameter.name
            ),
            parameter.pos.clone(),
        ));
    }
    if let Some(statement) = ctor.body.get(class.fields.len()) {
        return Err(diagnostic(
            "PI3",
            format!(
                "layout constructor of `{}` holds a statement after the field assignments",
                class.name
            ),
            statement_pos(statement).unwrap_or_else(|| ctor.pos.clone()),
        ));
    }
    Ok(())
}

/// Reads one layout class into its bindings (PI3).
///
/// `group` becomes the bind group index. Binding indices follow field declaration order from 0.
///
/// # Errors
///
/// A class that is not a plain class of binding wrappers gives a PI3 diagnostic, and so does a
/// constructor outside the PI3 form. A class with no field gives a TX2 diagnostic. A buffer item
/// type outside PI5 gives a PI5 diagnostic.
pub(crate) fn layout(
    module: &Module,
    ty: &Type,
    group: u32,
    pos: &Pos,
) -> Result<Layout, Diagnostic> {
    let Type::Class(id) = ty else {
        return Err(diagnostic(
            "PI3",
            "pipeline layout is not a class",
            Pos::new("", 1, 1),
        ));
    };
    let class = crate::class(module, id.0, "pipeline::layout", pos)?;
    // A layout class is a plain class: not `@ValueType`, not `@Descriptor`, and not a library class
    // (PI3). The author never instantiates it.
    if class.is_value
        || class.is_descriptor
        || registered_library(module, &class.pos.file) == Some("typegpu.ts")
    {
        return Err(diagnostic(
            "PI3",
            format!("`{}` is not a plain layout class", class.name),
            class.pos.clone(),
        ));
    }
    if !class.methods.is_empty() || class.index_signature.is_some() {
        return Err(diagnostic(
            "PI3",
            format!("layout class `{}` contains a non-field member", class.name),
            class.pos.clone(),
        ));
    }
    if class.fields.is_empty() {
        return Err(diagnostic(
            "TX2",
            format!("layout class `{}` is empty", class.name),
            class.pos.clone(),
        ));
    }
    layout_constructor(class)?;
    // The binding index is the field's declaration position from 0 (PI3). A guarded declaration
    // appends its hidden binding after this loop.
    let mut bindings = Vec::new();
    let mut input_index = 0;
    for (index, field) in class.fields.iter().enumerate() {
        let Some((kind, item_ty)) = wrapper(module, input_index, &field.ty, &field.pos)? else {
            return Err(diagnostic(
                "PI3",
                format!(
                    "layout field `{}.{}` is not a Uniform, Storage, or MutStorage binding wrapper",
                    class.name, field.name
                ),
                field.pos.clone(),
            ));
        };
        if kind.is_buffer() && !allowed_binding_item(module, &item_ty, &field.pos)? {
            return Err(diagnostic(
                "PI5",
                format!(
                    "layout field `{}.{}` has a binding item type outside PI5",
                    class.name, field.name
                ),
                field.pos.clone(),
            ));
        }
        if matches!(kind, BindingKind::InputAttachment(_)) {
            input_index += 1;
        }
        bindings.push(Binding {
            name: field.name.clone(),
            index: index as u32,
            kind,
            item_ty,
            pos: field.pos.clone(),
        });
    }
    Ok(Layout {
        name: class.name.clone(),
        symbol: class.symbol.clone(),
        group,
        bindings,
    })
}

/// Returns the value of an integer literal that fits a `u32`, and `None` for every other
/// expression.
pub(crate) fn literal_u32(expr: &Expr) -> Option<u32> {
    let ExprKind::Int(value) = expr.kind else {
        return None;
    };
    u32::try_from(value).ok()
}

/// Reads the `workgroupSize` member of a `ComputePipelineSpec` literal (PI1).
///
/// The size reaches the WGSL `@workgroup_size` attribute and the generated `_WORKGROUP_*`
/// constants, so it must be known before emission.
///
/// # Errors
///
/// Returns a PI1 diagnostic for nonliteral options or dimensions, or a zero dimension.
/// Returns a K15 diagnostic for an invalid library field or array length.
fn workgroup(module: &Module, expr: &Expr) -> Result<[u32; 3], Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, "workgroupSize")? else {
        return Err(generator_diagnostic(
            "library ComputePipelineSpec lost its workgroupSize field",
            expr.pos.clone(),
        ));
    };
    let Some(value) = field else {
        return Err(generator_diagnostic(
            "library ComputePipelineSpec has no workgroupSize value",
            expr.pos.clone(),
        ));
    };
    let ExprKind::ArrayLit(values) = &value.kind else {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup size is not literal",
            value.pos.clone(),
        ));
    };
    let [x_value, y_value, z_value] = values.as_slice() else {
        return Err(generator_diagnostic(
            "library ComputePipelineSpec workgroupSize has an invalid array length",
            value.pos.clone(),
        ));
    };
    let Some(x) = literal_u32(x_value) else {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup size is not literal",
            x_value.pos.clone(),
        ));
    };
    let Some(y) = literal_u32(y_value) else {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup size is not literal",
            y_value.pos.clone(),
        ));
    };
    let Some(z) = literal_u32(z_value) else {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup size is not literal",
            z_value.pos.clone(),
        ));
    };
    if x == 0 || y == 0 || z == 0 {
        return Err(diagnostic(
            "PI1",
            "pipeline workgroup dimensions must be nonzero",
            value.pos.clone(),
        ));
    }
    Ok([x, y, z])
}

/// Checks that the spec's `name` member equals the declaration's `const` name.
///
/// The runtime names the pipeline from `spec.name` in its CL2 trap, and the generated constants
/// carry the declaration name. The check keeps one name for one pipeline.
///
/// # Errors
///
/// Returns a PI1 diagnostic when the member is absent, is not a string literal, or differs from
/// `declaration`.
fn validate_pipeline_name(
    module: &Module,
    expr: &Expr,
    declaration: &str,
) -> Result<(), Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "PI1",
            "pipeline options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, "name")? else {
        return Err(generator_diagnostic(
            "library ComputePipelineSpec lost its name field",
            expr.pos.clone(),
        ));
    };
    let Some(value) = field else {
        return Err(diagnostic(
            "PI1",
            format!("pipeline `{declaration}` options omit name"),
            expr.pos.clone(),
        ));
    };
    let ExprKind::Str(name) = &value.kind else {
        return Err(diagnostic(
            "PI1",
            format!("pipeline `{declaration}` name is not a string literal"),
            value.pos.clone(),
        ));
    };
    if name != declaration {
        return Err(diagnostic(
            "PI1",
            format!("pipeline `{declaration}` options name is `{name}`"),
            value.pos.clone(),
        ));
    }
    Ok(())
}

/// Reads the `guarded` member of a `ComputePipelineSpec` literal, which defaults to false (PI15).
///
/// # Errors
///
/// Returns a PI15 diagnostic when the options are not a descriptor literal or when the member is
/// not a boolean literal. The generator emits the guard `if` at compile time, so a computed value
/// has no meaning.
fn guarded_option(module: &Module, expr: &Expr) -> Result<bool, Diagnostic> {
    let ExprKind::DescriptorLit { .. } = &expr.kind else {
        return Err(diagnostic(
            "PI15",
            "guarded pipeline options must be a descriptor literal",
            expr.pos.clone(),
        ));
    };
    let Some(field) = crate::descriptor_field(module, expr, "guarded")? else {
        return Err(generator_diagnostic(
            "library ComputePipelineSpec lost its guarded field",
            expr.pos.clone(),
        ));
    };
    match field {
        None => Ok(false),
        Some(Expr {
            kind: ExprKind::Bool(value),
            ..
        }) => Ok(*value),
        Some(value) => Err(diagnostic(
            "PI15",
            "pipeline guarded option must be a boolean literal",
            value.pos.clone(),
        )),
    }
}

/// Returns the module-level function of this declaration symbol, and `None` when the module
/// declares none.
///
/// A callee and a function reference carry the checker's declaration symbol, so the symbol and
/// never the source name identifies the function.
pub(crate) fn function<'a>(module: &'a Module, symbol: &Symbol) -> Option<&'a Function> {
    module
        .functions
        .iter()
        .find(|function| function.symbol == *symbol)
}

/// Returns the named entry behind a function reference or a checker adapter (K1).
pub(crate) fn named_entry<'a>(module: &Module, expr: &'a Expr) -> Option<&'a Symbol> {
    if let ExprKind::FuncRef(symbol) = &expr.kind {
        return Some(symbol);
    }
    let ExprKind::Lambda {
        id,
        params,
        captures,
        owns_environment: false,
        is_async: false,
        body,
        ret,
        ..
    } = &expr.kind
    else {
        return None;
    };
    // The checker reserves these names. A source lambda cannot declare them.
    if !captures.is_empty()
        || !params
            .iter()
            .enumerate()
            .all(|(index, param)| param.name == format!("[[discard#{}.{index}]]", id.0))
    {
        return None;
    }
    let call = match body.as_slice() {
        [Stmt::Expr(call)]
        | [Stmt::Return {
            value: Some(call), ..
        }] => call,
        _ => return None,
    };
    let ExprKind::Call {
        callee: Callee::Func(symbol),
        args,
        reference_writes: _,
        box_fill: _,
    } = &call.kind
    else {
        return None;
    };
    let target = function(module, symbol)?;
    if target.is_async
        || target.is_generator
        || target.params.len() > params.len()
        || (target.params.len() == params.len() && target.ret == *ret)
        || args.len() != target.params.len()
        || !args
            .iter()
            .zip(params)
            .zip(&target.params)
            .all(|((arg, param), own)| {
                matches!(&arg.kind, ExprKind::Local(name, ty, false)
                if *name == param.name && *ty == own.ty && arg.ty == own.ty)
            })
    {
        return None;
    }
    Some(symbol)
}

/// Reads concrete callback types from the monomorphized declaration, including inferred types.
///
/// # Errors
///
/// If the HIR lacks a concrete callback type, returns a generator diagnostic.
pub(crate) fn callback_type<'a>(
    module: &'a Module,
    callee: &Symbol,
    index: usize,
    pos: &Pos,
) -> Result<&'a subscript_compiler::types::FuncType, Diagnostic> {
    let ty = function(module, callee)
        .and_then(|function| function.params.get(index))
        .map(|param| &param.ty);
    if let Some(Type::Func(callback)) = ty {
        return Ok(callback);
    }
    Err(generator_diagnostic(
        format!(
            "declaration `{callee}` callback {index} has no concrete function type in HIR: {ty:?}"
        ),
        pos.clone(),
    ))
}

/// Returns the layout count of a `computePipeline` declaration function, and `None` for every
/// other call.
///
/// The layout count is the group count (PI2). The declaring file identifies the library function,
/// so a program's own `computePipeline` never matches (PI1).
pub(crate) fn compute_arity(module: &Module, name: &Symbol) -> Option<usize> {
    let base = crate::base_name(name);
    let declaration = function(module, name)?;
    if registered_library(module, &declaration.params.first()?.pos.file) != Some("typegpu.ts") {
        return None;
    }
    Some(match base.as_str() {
        "computePipeline" => 1,
        "computePipeline2" => 2,
        "computePipeline3" => 3,
        "computePipeline4" => 4,
        _ => return None,
    })
}

/// Reports whether `expr` holds a `computePipeline` call anywhere inside it.
///
/// The caller runs the walk over function bodies alone, where a declaration is a PI1 violation.
fn call_in_expr(module: &Module, expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Seq { effects, value } => effects.iter().chain(std::iter::once(value.as_ref())).any(|item| call_in_expr(module, item)),
        ExprKind::Call { callee: Callee::Func(name), args: _, reference_writes: _, box_fill: _ } if compute_arity(module, name).is_some() => true,
        ExprKind::AbsenceTest { value: operand, .. } | ExprKind::Unary { operand, .. } | ExprKind::Cast(operand) | ExprKind::Length(operand) => call_in_expr(module, operand),
        ExprKind::Binary { left, right, .. } => call_in_expr(module, left) || call_in_expr(module, right),
        ExprKind::Assign { target, value, .. } => call_in_expr(module, target) || call_in_expr(module, value),
        ExprKind::Call { callee, args, reference_writes: _, box_fill: _ } => {
            matches!(callee, Callee::Value(value) if call_in_expr(module, value))
                || matches!(callee, Callee::Method { recv, .. } if call_in_expr(module, recv))
                || args.iter().any(|arg| call_in_expr(module, arg))
        }
        ExprKind::New { args, .. } | ExprKind::ArrayLit(args) => args.iter().any(|arg| call_in_expr(module, arg)),
        ExprKind::DescriptorLit { fields, .. } => fields.iter().flatten().any(|value| call_in_expr(module, value)),
        ExprKind::Field { obj, .. } => call_in_expr(module, obj),
        ExprKind::Index { obj, index, .. } => call_in_expr(module, obj) || call_in_expr(module, index),
        ExprKind::Template(parts) => parts.iter().any(|part| matches!(part, subscript_compiler::hir::TplPart::Expr(value) if call_in_expr(module, value))),
        ExprKind::Lambda { body, .. } => body.iter().any(|stmt| stmt_has_compute(module, stmt)),
        ExprKind::Cond { cond, then, els } => call_in_expr(module, cond) || call_in_expr(module, then) || call_in_expr(module, els),
        _ => false,
    }
}

/// Reports whether `stmt` holds a `computePipeline` call anywhere inside it, nested bodies
/// included.
fn stmt_has_compute(module: &Module, stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Let { init, .. } | Stmt::Expr(init) => call_in_expr(module, init),
        Stmt::Return { value, .. } => value
            .as_ref()
            .is_some_and(|value| call_in_expr(module, value)),
        Stmt::If {
            cond, then, els, ..
        } => {
            call_in_expr(module, cond)
                || then.iter().any(|stmt| stmt_has_compute(module, stmt))
                || els
                    .as_ref()
                    .is_some_and(|items| items.iter().any(|stmt| stmt_has_compute(module, stmt)))
        }
        Stmt::While { cond, body, .. } | Stmt::DoWhile { cond, body, .. } => {
            call_in_expr(module, cond) || body.iter().any(|stmt| stmt_has_compute(module, stmt))
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            init.as_deref()
                .is_some_and(|stmt| stmt_has_compute(module, stmt))
                || cond
                    .as_ref()
                    .is_some_and(|value| call_in_expr(module, value))
                || step.iter().any(|stmt| stmt_has_compute(module, stmt))
                || body.iter().any(|stmt| stmt_has_compute(module, stmt))
        }
        Stmt::ForOf { subject, body, .. } | Stmt::GeneratorForOf { subject, body, .. } => {
            call_in_expr(module, subject) || body.iter().any(|stmt| stmt_has_compute(module, stmt))
        }
        Stmt::Switch { disc, cases, .. } => {
            call_in_expr(module, disc)
                || cases
                    .iter()
                    .flat_map(|case| &case.body)
                    .any(|stmt| stmt_has_compute(module, stmt))
        }
        Stmt::Block(body) => body.iter().any(|stmt| stmt_has_compute(module, stmt)),
        Stmt::Using {
            body, finalizer, ..
        } => body
            .iter()
            .chain(finalizer.iter().flatten())
            .any(|stmt| stmt_has_compute(module, stmt)),
        Stmt::Try { body, handler, .. } => body
            .iter()
            .chain(handler)
            .any(|stmt| stmt_has_compute(module, stmt)),
        Stmt::Throw { value, .. } => call_in_expr(module, value),
        Stmt::Break(_) | Stmt::Continue(_) => false,
    }
}

/// Collects every module-level compute pipeline declaration of one program (PI1).
///
/// `shells` names the functions whose bodies are author WGSL, which the barrier check and the
/// host-runnable check both skip. The result follows the module's global declaration order.
///
/// # Errors
///
/// Returns every PI1, PI3, PI5, and PI15 violation. A declaration inside a function, a mutable
/// declaration, a non-literal workgroup size, and a guarded kernel that reaches a barrier are
/// the cases.
pub(crate) fn discover(
    module: &Module,
    shells: &crate::shell::ShellProgram,
) -> Result<Vec<Pipeline>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    // A declaration is a module-level `const`, because the generator reads it at compile time. A
    // call inside a function body reaches no generated constant (PI1).
    for function in &module.functions {
        if registered_library(module, &function.pos.file) != Some("typegpu.ts")
            && function
                .body
                .iter()
                .any(|stmt| stmt_has_compute(module, stmt))
        {
            diagnostics.push(diagnostic(
                "PI1",
                "a pipeline declaration appears inside a function",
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
        let Some(arity) = compute_arity(module, callee) else {
            continue;
        };
        if global.mutable {
            diagnostics.push(diagnostic(
                "PI1",
                "a pipeline declaration must be const",
                global.pos.clone(),
            ));
            continue;
        }
        let Some(entry) = args.first().and_then(|expr| named_entry(module, expr)) else {
            diagnostics.push(diagnostic(
                "K1",
                "pipeline kernel is not a named function",
                global.init.pos.clone(),
            ));
            continue;
        };
        let Some(kernel) = function(module, entry) else {
            diagnostics.push(generator_diagnostic(
                format!("kernel `{}` disappeared from typed HIR", entry),
                global.init.pos.clone(),
            ));
            continue;
        };
        if kernel.ret != Type::Void {
            let result =
                type_name(module, &kernel.ret, &kernel.pos).map_err(|error| vec![error])?;
            diagnostics.push(diagnostic(
                "K1",
                format!(
                    "kernel `{}` returns `{result}`; a kernel returns void",
                    kernel.name
                ),
                kernel.pos.clone(),
            ));
            continue;
        }
        let callback =
            callback_type(module, callee, 0, &global.init.pos).map_err(|error| vec![error])?;
        if callback.params.len() != arity + 1 || kernel.params.len() > callback.params.len() {
            diagnostics.push(generator_diagnostic(
                format!("kernel `{}` has an impossible parameter count", kernel.name),
                kernel.pos.clone(),
            ));
            continue;
        }
        let mut layouts = Vec::new();
        for (group, ty) in callback.params.iter().take(arity).enumerate() {
            match layout(module, ty, group as u32, &global.init.pos) {
                Ok(layout) => layouts.push(layout),
                Err(error) => diagnostics.push(error),
            }
        }
        if let Some(input) = layouts
            .iter()
            .flat_map(|layout| &layout.bindings)
            .find(|binding| matches!(binding.kind, BindingKind::InputAttachment(_)))
        {
            diagnostics.push(diagnostic(
                "RN25",
                "input attachment in a compute kernel",
                input.pos.clone(),
            ));
            continue;
        }
        let invocation = callback.params.get(arity).ok_or_else(|| {
            vec![generator_diagnostic(
                "missing declared invocation type",
                global.pos.clone(),
            )]
        })?;
        let invocation_ok = class_name(module, invocation)
            .is_some_and(|name| name == "ComputeInvocation")
            && library_class(module, invocation).is_some();
        if !invocation_ok {
            diagnostics.push(generator_diagnostic(
                format!("kernel `{}` lost its ComputeInvocation type", kernel.name),
                global.init.pos.clone(),
            ));
            continue;
        }
        let Some(options) = args.get(1) else {
            diagnostics.push(generator_diagnostic(
                "pipeline declaration lost its options argument",
                global.init.pos.clone(),
            ));
            continue;
        };
        if let Err(error) = validate_pipeline_name(module, options, &global.name) {
            diagnostics.push(error);
            continue;
        }
        let guarded = match guarded_option(module, options) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                continue;
            }
        };
        // The guard occupies one binding of the last layout, and the one-layout form is the only
        // form the rule defines (PI15).
        if guarded && arity != 1 {
            diagnostics.push(diagnostic(
                "PI15",
                "guarded is legal on the one-layout computePipeline form only",
                options.pos.clone(),
            ));
            continue;
        }
        // The guard wraps the body in an `if` over the global id, which is non-uniform control
        // flow. A barrier inside it is illegal, so the two do not combine (PI15, K22).
        if guarded {
            match crate::kernel::reaches_barrier(module, kernel, shells) {
                Ok(true) => {
                    diagnostics.push(diagnostic(
                        "PI15",
                        format!("guarded pipeline `{}` reaches a barrier", global.name),
                        kernel.pos.clone(),
                    ));
                    continue;
                }
                Ok(false) => {}
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            }
        }
        let host_runnable = match crate::kernel::host_runnable(module, kernel, shells) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                continue;
            }
        };
        match workgroup(module, options) {
            Ok(workgroup) if layouts.len() == arity => {
                if guarded {
                    let Some(last) = layouts.last_mut() else {
                        diagnostics.push(generator_diagnostic(
                            "guarded pipeline has no last layout",
                            global.pos.clone(),
                        ));
                        continue;
                    };
                    // The guard takes the last layout's highest binding index plus one, so the
                    // author's own bindings keep their declaration-order indices (PI15).
                    let binding = last
                        .bindings
                        .iter()
                        .map(|binding| binding.index)
                        .max()
                        .map_or(0, |binding| binding + 1);
                    last.bindings.push(Binding {
                        name: format!("{}_guard", global.name),
                        index: binding,
                        kind: BindingKind::Guard,
                        item_ty: Type::U32,
                        pos: options.pos.clone(),
                    });
                }
                pipelines.push(Pipeline {
                    declaration: global.name.clone(),
                    entry: entry.clone(),
                    workgroup,
                    host_runnable,
                    guarded,
                    layouts,
                    pos: global.pos.clone(),
                });
            }
            // A layout failed and pushed its own diagnostic. The run ends in an error, so this
            // declaration produces nothing.
            Ok(_) => {}
            Err(error) => diagnostics.push(error),
        }
    }
    if diagnostics.is_empty() {
        Ok(pipelines)
    } else {
        Err(diagnostics)
    }
}

/// Returns the declaration symbols of the author schema classes that the pipelines' binding item
/// types name.
///
/// The result excludes the library vector, matrix, and atomic classes, which carry no generated
/// layout constants.
pub(crate) fn schema_classes(module: &Module, pipelines: &[Pipeline]) -> BTreeSet<Symbol> {
    pipelines
        .iter()
        .flat_map(|pipeline| &pipeline.layouts)
        .flat_map(|layout| &layout.bindings)
        .filter_map(|binding| match &binding.item_ty {
            Type::Class(id) => module.classes.get(id.0),
            _ => None,
        })
        .filter(|class| {
            class.is_value
                && registered_library(module, &class.pos.file) != Some("typegpu-types.ts")
        })
        .map(|class| class.symbol.clone())
        .collect()
}
