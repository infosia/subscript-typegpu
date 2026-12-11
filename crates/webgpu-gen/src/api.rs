//! API-layer join, J9 validation, and byte-stable source emission.

mod subpass;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use weedle::Parse;

use crate::api_model::{
    IdlArgument, IdlMember, IdlMemberKind, IdlModel, IdlType, MirrorField, MirrorModel, MirrorParam,
};
use crate::naming;
use crate::patterns::tiled::{self, Query as TiledQuery};
use crate::policy::{ApiDeviationRow, ApiSection, Policy};

/// The reserved member key of the `GPUDevice` constructor, which the host seam uses.
const GPU_DEVICE_CONSTRUCTOR: &str = "GPUDevice.@constructor";
/// The deviation pattern that opens the host seam (J13).
const BORROWED_DEVICE_PATTERN: &str = "borrowed-device";
/// The reserved member key of the `GPUAdapter` constructor.
const GPU_ADAPTER_CONSTRUCTOR: &str = "GPUAdapter.@constructor";
/// The deviation pattern that permits a borrowed host adapter.
const BORROWED_ADAPTER_PATTERN: &str = "borrowed-adapter";
/// The synthetic API member of the typed f32 buffer write (S3).
const GPU_QUEUE_WRITE_BUFFER_F32: &str = "GPUQueue.writeBufferF32";
/// The synthetic API member of the typed f32 mapped read (S3).
const GPU_BUFFER_READ_MAPPED_RANGE_F32: &str = "GPUBuffer.readMappedRangeF32";
/// The deviation pattern of the typed f32 write member.
const TYPED_WRITE_F32_PATTERN: &str = "typed-write-f32";
/// The deviation pattern of the typed f32 read member.
const TYPED_READ_F32_PATTERN: &str = "typed-read-f32";

/// One IDL-joined enum mapping consumed by the facade header generator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CEnumAlias {
    /// Generated subscript_typegpu enum typedef.
    pub boundary_name: String,
    /// GPUWeb IDL enum alias.
    pub public_name: String,
}

/// Generated API source plus the pattern/override measurement.
#[derive(Debug)]
pub struct GeneratedApi {
    /// Exact `api/webgpu.ts` bytes.
    pub source: String,
    /// Exact ambient aliases for enums that cross host C boundaries.
    pub wire_enum_aliases: String,
    /// IDL-joined enum typedefs that migrate through `@subscript-cenum`.
    pub cenum_aliases: Vec<CEnumAlias>,
    /// Emitted members produced without a per-member shape override.
    pub pattern_members: usize,
    /// Emitted members whose shape is controlled by a deviation row.
    pub override_members: usize,
    /// Selected IDL members explicitly excluded by J9 policy.
    pub excluded_members: usize,
    /// Wrapper classes emitted around the member surface, accounted
    /// separately from IDL members.
    pub wrapper_constructs: usize,
    /// API result types emitted from facade fill records.
    pub result_constructs: usize,
    /// Named policy notes for namespaces that become classes of static constants.
    pub namespace_reshape_notes: Vec<String>,
    /// Selected optional-without-default Q32 dictionary members whose
    /// absence lowers to a boundary-only Undefined sentinel.
    pub absence_enum_members: Vec<String>,
}

/// Named J9 two-way policy failures for the API section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiPolicyError {
    /// Policy names no selected IDL or joined mirror construct.
    Unknown {
        /// Offending policy key.
        entry: String,
    },
    /// A valid policy row was consumed by no generation step.
    Dead {
        /// Unconsumed policy key.
        entry: String,
    },
    /// A policy classification is repeated.
    Duplicate {
        /// Repeated policy key.
        entry: String,
    },
    /// A selected IDL member has no J9 classification.
    Unpoliced {
        /// Reachable IDL member.
        construct: String,
    },
    /// A real construct does not satisfy the selected emission pattern.
    Invalid {
        /// Policy key or join construct.
        entry: String,
        /// Shape mismatch.
        message: String,
    },
}

impl fmt::Display for ApiPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiPolicyError::Unknown { entry } => write!(
                f,
                "api policy error (unknown): policy names `{entry}` but the selected IDL/mirror join has no such construct"
            ),
            ApiPolicyError::Dead { entry } => write!(
                f,
                "api policy error (dead): api policy entry `{entry}` was consumed by no generation step"
            ),
            ApiPolicyError::Duplicate { entry } => write!(
                f,
                "api policy error (duplicate): api policy lists `{entry}` more than once"
            ),
            ApiPolicyError::Unpoliced { construct } => write!(
                f,
                "api policy error (unpoliced): `{construct}` is reachable from the selected IDL subset but is neither generated, deviation-rowed, nor excluded"
            ),
            ApiPolicyError::Invalid { message, .. } if message.starts_with("internal:") => {
                write!(f, "{message}")
            }
            ApiPolicyError::Invalid { entry, message } => {
                write!(f, "api policy error (invalid): `{entry}`: {message}")
            }
        }
    }
}

impl std::error::Error for ApiPolicyError {}

/// API extraction, mirror ingestion, TOML, or J9 failure.
#[derive(Debug)]
pub enum ApiError {
    /// GPUWeb `<script type=idl>` extraction or pre-pass failure.
    IdlExtraction(String),
    /// `weedle2` rejected the post-pre-pass source or left a remainder.
    IdlParse(String),
    /// Owned IDL projection failed.
    IdlModel(String),
    /// Generated mirror projection failed.
    Mirror(String),
    /// `policy.toml` failed to deserialize.
    Toml(toml::de::Error),
    /// J9 or join validation failed.
    Policy(ApiPolicyError),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::IdlExtraction(error) => write!(f, "gpuweb IDL extraction: {error}"),
            ApiError::IdlParse(error) => write!(f, "gpuweb IDL parse: {error}"),
            ApiError::IdlModel(error) => write!(f, "gpuweb IDL model: {error}"),
            ApiError::Mirror(error) => write!(f, "subscript_typegpu mirror model: {error}"),
            ApiError::Toml(error) => write!(f, "policy.toml: {error}"),
            ApiError::Policy(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<ApiPolicyError> for ApiError {
    fn from(error: ApiPolicyError) -> Self {
        ApiError::Policy(error)
    }
}

#[derive(Clone, Debug)]
/// What one selected IDL member is under J9: generated, deviation-rowed, or excluded.
enum Classification {
    Generate(String),
    Deviation(Box<ApiDeviationRow>),
    Exclude,
}

#[derive(Clone, Debug)]
/// One selected IDL member with its J9 classification.
struct ClassifiedMember {
    classification: Classification,
}

#[derive(Clone, Debug)]
/// One field of an emitted descriptor class, with the conversion that lowers it.
struct DescriptorFieldPlan {
    /// The IDL dictionary member name, which is also the emitted field name.
    name: String,
    /// The emitted API type text.
    ty: String,
    /// The field is definite, so the emitted class gives it no default.
    required: bool,
    /// The default, already rendered as subscript source text.
    default: Option<String>,
    /// How the constructor lowers this field into the boundary struct.
    conversion: DescriptorFieldConversion,
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// One limits field that the required-limits conversion copies (H2).
struct RequiredLimitFieldPlan {
    name: String,
    ty: String,
}

#[derive(Clone, Debug)]
/// How one descriptor field lowers from its API type into its boundary field.
///
/// `Direct` copies the value. Every other variant carries the names the emitted constructor
/// needs: a boundary class, a public class, a raw handle field, or the absent-value list.
enum DescriptorFieldConversion {
    DependencyType,
    Direct,
    Enum,
    OptionalEnum {
        public_name: String,
        undefined_key: String,
    },
    RequiredOptionalBool,
    EnumArray,
    Descriptor(String),
    DescriptorArray(String),
    RecordEntries {
        api_name: String,
        boundary_name: String,
    },
    RequiredLimits {
        api_name: String,
        boundary_name: String,
        fields: Vec<RequiredLimitFieldPlan>,
        u32_unspecified: u32,
    },
    OptionalDescriptor {
        boundary_name: String,
        absent_values: Vec<String>,
    },
    NullableDescriptor {
        boundary_name: String,
    },
    Handle(String),
    HandleArray {
        boundary_name: String,
        api_name: String,
        raw_field: String,
    },
    NullableHandle {
        boundary_name: String,
        api_name: String,
        raw_field: String,
    },
}

#[derive(Clone, Debug)]
/// One emitted descriptor class, joined from an IDL dictionary and its mirror boundary struct.
struct DescriptorPlan {
    /// The canonical IDL dictionary name.
    idl_name: String,
    /// The IDL type name that a field-type join names, which a mapping row can override.
    idl_type: String,
    /// The other IDL dictionary names that alias this one.
    idl_aliases: Vec<String>,
    /// The emitted API class name.
    name: String,
    /// The mirror boundary class name, empty for a public-only dictionary.
    boundary_name: String,
    /// The dictionary has no boundary struct, so the policy row supplies its field types.
    public_only: bool,
    /// The emitted fields, in IDL member order.
    fields: Vec<DescriptorFieldPlan>,
    /// The mirror class fields, in declaration order, which is the constructor order.
    boundary_fields: Vec<MirrorField>,
    /// Boundary field name to literal, for a field that no IDL member fills.
    boundary_defaults: BTreeMap<String, String>,
    /// The boundary fields that hold a nested aggregate built from several IDL members.
    nested_boundaries: Vec<NestedBoundaryPlan>,
}

#[derive(Clone, Debug)]
/// One boundary field that holds a nested aggregate built from several IDL members.
struct NestedBoundaryPlan {
    /// The boundary field name.
    field_name: String,
    /// The nested mirror class name.
    boundary_name: String,
    /// The IDL members that fill it, in the nested constructor order.
    members: Vec<String>,
}

#[derive(Clone, Debug)]
/// One IDL namespace, emitted as a class of `static readonly` flag constants.
struct NamespacePlan {
    name: String,
    value_type: String,
    constants: Vec<(String, u64)>,
}

#[derive(Clone, Debug)]
/// One enum member, joined from its IDL spelling to its mirror constant.
struct EnumMemberPlan {
    /// The IDL member name, which is the public string value.
    idl_name: String,
    /// The mirror constant name.
    mirror_name: String,
    /// The numeric value the constant carries at the boundary.
    wire_value: i64,
}

#[derive(Clone, Debug)]
/// One IDL enum joined to its mirror constant set.
struct EnumPlan {
    /// The public IDL enum name.
    name: String,
    /// The mirror enum name.
    mirror_name: String,
    /// The members that an IDL member produced.
    members: Vec<EnumMemberPlan>,
    /// The boundary-only members, from `[[enum_exclusions]]` rows.
    exclusions: Vec<EnumMemberPlan>,
}

#[derive(Clone, Debug)]
/// One enum that the mirror carries and the IDL does not, emitted for a result record.
struct SyntheticEnumPlan {
    name: String,
    mirror_name: String,
    members: Vec<EnumMemberPlan>,
    exclusions: Vec<String>,
    fallback: Option<String>,
}

#[derive(Clone, Debug)]
/// How one result-record field converts from its boundary field.
enum ResultRecordFieldConversion {
    Direct,
    Enum,
    SyntheticEnum,
}

#[derive(Clone, Debug)]
/// One field of an emitted result-record class.
struct ResultRecordFieldPlan {
    name: String,
    ty: String,
    conversion: ResultRecordFieldConversion,
}

#[derive(Clone, Debug)]
/// One facade-filled record, emitted as a public class with a conversion function (F11 Rev 1).
struct ResultRecordPlan {
    /// The public class name, which is the IDL interface name.
    name: String,
    /// The mirror boundary class name.
    boundary_name: String,
    /// The public fields, in mirror field order, which is the constructor order.
    fields: Vec<ResultRecordFieldPlan>,
    /// The enum that the mirror carries and the IDL does not.
    synthetic_enum: Option<SyntheticEnumPlan>,
    /// The conversion returns `null` for at least one synthetic enum constant.
    nullable: bool,
    /// One literal per boundary field, for the record a script builds before the fill call.
    seed_values: Vec<String>,
}

#[derive(Clone, Debug)]
/// How one fill export reports success: a boolean return, or the status value 1.
enum RecordFillSuccess {
    Boolean,
    StatusOne,
}

#[derive(Clone, Debug)]
/// One `default<Name>` helper that supplies a descriptor field's default at the call site.
struct DefaultHelperPlan {
    name: String,
    ty: String,
    default: String,
}

#[derive(Clone, Debug)]
/// One emitted method, by shape.
///
/// Each variant carries the mirror export names and the plans that its renderer needs. The
/// shape decides the renderer, not the IDL member kind alone.
enum MethodPlan {
    Tiled(TiledQuery),
    Async {
        name: String,
        begin: String,
        params: Vec<MethodParamPlan>,
        begin_args: Vec<String>,
        take: Option<String>,
        result_class: Option<String>,
        nullable: bool,
        boolean_result: bool,
    },
    Attribute {
        name: String,
        getter: String,
        return_type: String,
        result_class: Option<String>,
    },
    Operation {
        name: String,
        function: String,
        params: Vec<MethodParamPlan>,
        return_type: String,
        result_class: Option<String>,
        call_args: Vec<String>,
        default_variant: Option<DefaultVariantPlan>,
    },
    MappedRange {
        read: String,
        write: String,
    },
    WriteBufferRange,
    TypedWriteF32 {
        function: String,
    },
    TypedReadF32 {
        function: String,
    },
    ErrorScopePop {
        name: String,
        begin: String,
        take: String,
        record: String,
        result_class: String,
        nullable: bool,
        conversion: String,
        seed_values: Vec<String>,
    },
    RecordDrain {
        name: String,
        function: String,
        record: String,
        result_class: String,
        conversion: String,
        seed_values: Vec<String>,
        pump: bool,
    },
    RecordFill {
        name: String,
        function: String,
        record: String,
        result_class: String,
        conversion: String,
        seed_values: Vec<String>,
        success: RecordFillSuccess,
    },
}

/// Joins the IDL's optional source range with the whole-write and A6 exports.
fn build_write_buffer_range(
    mirror: &MirrorModel,
    member: &IdlMember,
) -> Result<MethodPlan, ApiPolicyError> {
    let required_handle = |name: &str| IdlType::Named {
        name: name.to_owned(),
        nullable: false,
    };
    let size64 = IdlType::Scalar("u64".into());
    let expected = [
        ("buffer", &required_handle("GPUBuffer"), false, None),
        ("bufferOffset", &size64, false, None),
        (
            "data",
            &required_handle("AllowSharedBufferSource"),
            false,
            None,
        ),
        ("dataOffset", &size64, true, Some("0")),
        ("size", &size64, true, None),
    ];
    if !matches!(&member.kind,
        IdlMemberKind::Operation { return_type: IdlType::Undefined, arguments }
        if arguments.iter().map(|arg| (arg.name.as_str(), &arg.ty, arg.optional, arg.default.as_deref())).eq(expected))
    {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "expected the IDL writeBuffer operation with optional dataOffset and size"
                .into(),
        });
    }

    let prefix = [
        ("queue", "SubscriptTypegpuQueue"),
        ("buffer", "SubscriptTypegpuBuffer"),
        ("bufferOffset", "u64"),
    ];
    for (name, extra, result) in [
        ("subscript_typegpu_queue_write_buffer", &[][..], "void"),
        (
            crate::patterns::write_buffer_range::NAME,
            &[("dataOffset", "u64"), ("size", "u64")][..],
            "i32",
        ),
    ] {
        let function = mirror
            .functions
            .get(name)
            .ok_or_else(|| unknown(&format!("mirror.{name}")))?;
        let expected = prefix
            .into_iter()
            .chain(extra.iter().copied())
            .chain([("data", "u8[]")]);
        if function.return_type != result
            || !function
                .params
                .iter()
                .map(|p| (p.name.as_str(), p.ty.as_str()))
                .eq(expected)
        {
            return Err(ApiPolicyError::Invalid {
                entry: format!("mirror.{name}"),
                message: "unexpected queue write signature".into(),
            });
        }
    }
    Ok(MethodPlan::WriteBufferRange)
}

/// Builds the mapped-range read and write pair from the IDL `getMappedRange` operation.
///
/// The IDL returns an `ArrayBuffer` over `offset` and `size`. Neither an `ArrayBuffer` nor a
/// raw pointer is available, so the API layer emits two range methods instead. Both mirror
/// exports take the receiver, a u64 offset, and a byte array, and both return an i32 status.
fn build_mapped_range_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Operation {
        return_type,
        arguments,
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "mapped-range requires an IDL operation".to_owned(),
        });
    };
    if !matches!(
        return_type,
        IdlType::Named {
            name,
            nullable: false
        } if name == "ArrayBuffer"
    ) {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "mapped-range requires the IDL ArrayBuffer result".to_owned(),
        });
    }
    let argument_names = arguments
        .iter()
        .map(|argument| argument.name.as_str())
        .collect::<Vec<_>>();
    if argument_names != ["offset", "size"] {
        return Err(ApiPolicyError::Invalid {
            entry: format!("{}.arguments", member.key()),
            message: format!(
                "mapped-range expects IDL arguments [\"offset\", \"size\"], found {argument_names:?}"
            ),
        });
    }
    let read = format!(
        "subscript_typegpu_{}_read_mapped_range",
        naming::snake(receiver)
    );
    let write = format!(
        "subscript_typegpu_{}_write_mapped_range",
        naming::snake(receiver)
    );
    let read_fn = mirror
        .functions
        .get(&read)
        .ok_or_else(|| unknown(&format!("mirror.{read}")))?;
    validate_parameter_types(
        read_fn,
        &[
            format!("SubscriptTypegpu{receiver}"),
            "u64".to_owned(),
            "u8[]".to_owned(),
        ],
    )?;
    if read_fn.return_type != "i32" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{read}"),
            message: "mapped-range read must return i32 status".to_owned(),
        });
    }
    let write_fn = mirror
        .functions
        .get(&write)
        .ok_or_else(|| unknown(&format!("mirror.{write}")))?;
    validate_parameter_types(
        write_fn,
        &[
            format!("SubscriptTypegpu{receiver}"),
            "u64".to_owned(),
            "u8[]".to_owned(),
        ],
    )?;
    if write_fn.return_type != "i32" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{write}"),
            message: "mapped-range write must return i32 status".to_owned(),
        });
    }
    Ok(MethodPlan::MappedRange { read, write })
}

impl MethodPlan {
    /// The wrapper class this method constructs, or `None` when it constructs none.
    fn result_class(&self) -> Option<&str> {
        match self {
            MethodPlan::Async { result_class, .. }
            | MethodPlan::Attribute { result_class, .. }
            | MethodPlan::Operation { result_class, .. } => result_class.as_deref(),
            MethodPlan::RecordDrain { result_class, .. }
            | MethodPlan::RecordFill { result_class, .. } => Some(result_class),
            MethodPlan::MappedRange { .. }
            | MethodPlan::Tiled(_)
            | MethodPlan::WriteBufferRange
            | MethodPlan::TypedWriteF32 { .. }
            | MethodPlan::TypedReadF32 { .. }
            | MethodPlan::ErrorScopePop { .. } => None,
        }
    }
}

#[derive(Clone, Debug)]
/// One emitted method parameter.
struct MethodParamPlan {
    /// The parameter name, taken from the IDL argument.
    name: String,
    /// The emitted API type text.
    api_type: String,
    /// The expression that lowers the parameter into the boundary call.
    expression: String,
    /// The default, already rendered as subscript source text.
    default: Option<String>,
    /// The lowering helper this parameter needs, when its expression calls one.
    helper: Option<MethodParamHelper>,
}

#[derive(Clone, Debug)]
/// A lowering helper that one method parameter needs beside the emitted method.
enum MethodParamHelper {
    HandleArray {
        boundary_name: String,
        api_name: String,
        raw_field: String,
    },
    NullableHandle {
        boundary_name: String,
        api_name: String,
        raw_field: String,
    },
    NullableDescriptor {
        boundary_name: String,
        api_name: String,
    },
}

#[derive(Clone, Debug)]
/// A second method that passes a null descriptor, for an operation whose descriptor defaults.
struct DefaultVariantPlan {
    name: String,
    descriptor_expression: String,
}

#[derive(Clone, Debug)]
/// One emitted API class, joined from an IDL interface and its mirror handle.
struct InterfacePlan {
    /// The public class name, which is the IDL interface name.
    name: String,
    /// The boundary name, without the `SubscriptTypegpu` prefix.
    boundary: String,
    /// The public field that holds the boundary handle (J13).
    raw_field: String,
    /// The emitted methods, in IDL member order.
    methods: Vec<MethodPlan>,
    /// The class holds the instance handle, because it polls futures or builds a class that does.
    needs_instance: bool,
    /// The wrapper can borrow a host handle.
    supports_borrow: bool,
}

#[derive(Clone, Debug)]
/// The resolved API emission plan.
struct ApiPlan {
    policy: ApiSection,
    descriptors: Vec<DescriptorPlan>,
    namespaces: Vec<NamespacePlan>,
    enums: Vec<EnumPlan>,
    result_records: Vec<ResultRecordPlan>,
    interfaces: Vec<InterfacePlan>,
    pattern_members: usize,
    override_members: usize,
    wrapper_constructs: usize,
    result_constructs: usize,
    has_tiled_capabilities: bool,
}

#[derive(Clone, Debug)]
/// One `[api]` policy row, tracked for the dead check (J9).
struct LedgerRow {
    key: String,
    consumed: bool,
}

/// Generates the API layer from GPUWeb IDL, the committed facade mirror,
/// and the shared policy document.
pub fn generate_api(
    gpuweb_document: &str,
    mirror_source: &str,
    policy_text: &str,
) -> Result<GeneratedApi, ApiError> {
    let extracted =
        crate::idl::extract_gpuweb_idl(gpuweb_document).map_err(ApiError::IdlExtraction)?;
    let (remaining, definitions) = weedle::Definitions::parse(&extracted.weedle_source)
        .map_err(|error| ApiError::IdlParse(format!("{error:?}")))?;
    if !remaining.trim().is_empty() {
        return Err(ApiError::IdlParse(format!(
            "unconsumed remainder `{remaining}`"
        )));
    }
    let idl = IdlModel::from_definitions(&definitions, &extracted.namespace_constants)
        .map_err(ApiError::IdlModel)?;
    let mirror = MirrorModel::parse(mirror_source).map_err(ApiError::Mirror)?;
    let policy: Policy = toml::from_str(policy_text).map_err(ApiError::Toml)?;
    let api_policy = policy.api.ok_or_else(|| ApiPolicyError::Unknown {
        entry: "api".to_owned(),
    })?;
    let plan = build_plan(&idl, &mirror, api_policy)?;
    let source = render(&plan)?;
    let wire_enum_aliases = render_wire_enum_aliases(&plan)?;
    let cenum_aliases = plan
        .enums
        .iter()
        .map(|enum_plan| CEnumAlias {
            boundary_name: enum_plan.mirror_name.clone(),
            public_name: enum_plan.name.clone(),
        })
        .collect();
    Ok(GeneratedApi {
        source,
        wire_enum_aliases,
        cenum_aliases,
        pattern_members: plan.pattern_members,
        override_members: plan.override_members,
        excluded_members: plan.policy.exclude.len(),
        wrapper_constructs: plan.wrapper_constructs,
        result_constructs: plan.result_constructs,
        namespace_reshape_notes: plan
            .policy
            .namespaces
            .iter()
            .map(|name| format!("{name}: {}", plan.policy.namespace_reason))
            .collect(),
        absence_enum_members: plan
            .descriptors
            .iter()
            .flat_map(|descriptor| {
                descriptor
                    .fields
                    .iter()
                    .filter(|field| {
                        matches!(
                            &field.conversion,
                            DescriptorFieldConversion::OptionalEnum { .. }
                        )
                    })
                    .map(|field| format!("{}.{}", descriptor.idl_name, field.name))
            })
            .collect(),
    })
}

/// Joins the pinned IDL, the generated mirror, and the API policy into the emission plan.
///
/// The function collects every selected member, classifies each one under J9, then builds the
/// enums, the result records, the descriptors, the namespaces, and the interfaces. That order
/// is fixed, because each stage reads the plans that the stages before it produced. A member
/// with no classification is `Unpoliced`, and a policy row that no stage consumed is `Dead`.
fn build_plan(
    idl: &IdlModel,
    mirror: &MirrorModel,
    policy: ApiSection,
) -> Result<ApiPlan, ApiPolicyError> {
    check_policy_duplicates(&policy)?;
    check_reasons(&policy)?;
    validate_interface_parents(idl, &policy)?;

    // Every member of every selected construct enters `reachable`. A policy row that names no
    // key in it is `Unknown`, and a key with no row is `Unpoliced` (J9).
    let mut reachable = BTreeMap::new();
    let mut ordered_interface_members = BTreeMap::new();
    let mut ordered_result_record_members = BTreeMap::new();
    let mut ordered_flattened_members = BTreeMap::new();
    let mut ordered_dictionary_members = BTreeMap::new();
    let mut ordered_namespace_members = BTreeMap::new();
    let mut ordered_enum_members = BTreeMap::new();

    for interface in &policy.interfaces {
        let members = idl
            .interface_members(interface)
            .map_err(|_| unknown(interface))?;
        let members = select_operation_overloads(interface, members, &policy)?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_interface_members.insert(interface.clone(), members);
    }
    for row in &policy.result_records {
        let members = idl
            .interface_members(&row.interface)
            .map_err(|_| unknown(&row.interface))?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_result_record_members.insert(row.interface.clone(), members);
    }
    for row in &policy.flattened_interfaces {
        let members = idl
            .interface_members(&row.interface)
            .map_err(|_| unknown(&row.interface))?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_flattened_members.insert(row.interface.clone(), members);
    }
    for dictionary in &policy.dictionaries {
        let members = idl
            .dictionary_members(dictionary)
            .map_err(|_| unknown(dictionary))?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_dictionary_members.insert(dictionary.clone(), members);
    }
    for namespace in &policy.namespaces {
        let members = idl
            .namespace_members(namespace)
            .map_err(|_| unknown(namespace))?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_namespace_members.insert(namespace.clone(), members);
    }
    for enum_name in &policy.enums {
        let members = idl
            .enum_members(enum_name)
            .map_err(|_| unknown(enum_name))?;
        for member in &members {
            reachable.insert(member.key(), member.clone());
        }
        ordered_enum_members.insert(enum_name.clone(), members);
    }
    validate_flattened_interfaces(&policy, &ordered_flattened_members)?;
    let borrowed_constructors = [
        validate_borrowed_constructor_policy(
            &policy,
            GPU_DEVICE_CONSTRUCTOR,
            BORROWED_DEVICE_PATTERN,
            "device",
            ordered_interface_members
                .get("GPUDevice")
                .is_some_and(|members| members.iter().any(|member| member.name == "queue")),
        )?,
        validate_borrowed_constructor_policy(
            &policy,
            GPU_ADAPTER_CONSTRUCTOR,
            BORROWED_ADAPTER_PATTERN,
            "adapter",
            ordered_interface_members.contains_key("GPUAdapter"),
        )?,
    ];

    if !policy
        .interfaces
        .iter()
        .any(|name| name == &policy.singleton_interface)
    {
        return Err(ApiPolicyError::Invalid {
            entry: policy.singleton_interface.clone(),
            message: "singleton_interface must be a selected API interface".to_owned(),
        });
    }

    let mut ledger = Vec::new();
    for row in &policy.generate {
        if !reachable.contains_key(&row.member) {
            return Err(unknown(&row.member));
        }
        ledger.push(LedgerRow {
            key: format!("generate:{}", row.member),
            consumed: false,
        });
    }
    for row in &policy.deviations {
        if !(reachable.contains_key(&row.member)
            || borrowed_constructors.contains(&Some(row.member.as_str()))
            || synthetic_anchor(row).is_some())
        {
            return Err(unknown(&row.member));
        }
        ledger.push(LedgerRow {
            key: format!("deviation:{}", row.member),
            consumed: false,
        });
    }
    for row in &policy.exclude {
        if !reachable.contains_key(&row.member) {
            return Err(unknown(&row.member));
        }
        ledger.push(LedgerRow {
            key: format!("exclude:{}", row.member),
            consumed: false,
        });
    }
    for constructor in borrowed_constructors.into_iter().flatten() {
        consume(&mut ledger, &format!("deviation:{constructor}"));
    }
    for row in policy
        .deviations
        .iter()
        .filter(|row| synthetic_anchor(row).is_some())
    {
        if !synthetic_anchor(row).is_some_and(|anchor| reachable.contains_key(anchor)) {
            return Err(ApiPolicyError::Dead {
                entry: row.member.clone(),
            });
        }
        validate_synthetic_deviation(row)?;
        consume(&mut ledger, &format!("deviation:{}", row.member));
    }

    // The J9 trichotomy: each reachable member is generated, deviation-rowed, or excluded.
    // The pattern check runs here, so a row that names a member of the wrong kind fails early.
    let mut classified = BTreeMap::new();
    for (key, member) in &reachable {
        if let Some(row) = policy.generate.iter().find(|row| row.member == *key) {
            validate_pattern(member, &row.pattern, false)?;
            consume(&mut ledger, &format!("generate:{key}"));
            classified.insert(
                key.clone(),
                ClassifiedMember {
                    classification: Classification::Generate(row.pattern.clone()),
                },
            );
        } else if let Some(row) = policy.deviations.iter().find(|row| row.member == *key) {
            validate_pattern(member, &row.pattern, true)?;
            validate_deviation(member, row)?;
            consume(&mut ledger, &format!("deviation:{key}"));
            classified.insert(
                key.clone(),
                ClassifiedMember {
                    classification: Classification::Deviation(Box::new(row.clone())),
                },
            );
        } else if policy.exclude.iter().any(|row| row.member == *key) {
            consume(&mut ledger, &format!("exclude:{key}"));
            classified.insert(
                key.clone(),
                ClassifiedMember {
                    classification: Classification::Exclude,
                },
            );
        } else {
            return Err(ApiPolicyError::Unpoliced {
                construct: key.clone(),
            });
        }
    }
    // A row that no classification reached is dead policy. It names a construct the join no
    // longer selects, so the record and the code disagree.
    if let Some(dead) = ledger.iter().find(|row| !row.consumed) {
        let entry = dead
            .key
            .split_once(':')
            .map_or(dead.key.as_str(), |(_, entry)| entry);
        return Err(ApiPolicyError::Dead {
            entry: entry.to_owned(),
        });
    }

    validate_common_mirror(mirror, &policy)?;
    // The build order is a dependency order. Enums feed the result records and the descriptors.
    // The descriptors and the result records feed the interfaces.
    let enums = build_enums(mirror, &policy, &ordered_enum_members, &classified)?;
    let result_records = build_result_records(
        mirror,
        &policy,
        &ordered_result_record_members,
        &classified,
        &enums,
    )?;
    let mut descriptors = build_descriptors(
        mirror,
        &policy,
        &ordered_dictionary_members,
        &classified,
        &enums,
        &result_records,
    )?;
    let subpasses = !policy.subpass.is_empty()
        || policy
            .deviations
            .iter()
            .any(|r| r.pattern == "tiled-discovery");
    if subpasses {
        subpass::validate_policy(&policy)?;
        subpass::add_descriptors(mirror, &mut descriptors)?;
    }
    validate_no_migrated_enum_array_reads(mirror, &enums, &descriptors)?;
    let namespaces = build_namespaces(mirror, &policy, &ordered_namespace_members, &classified)?;
    let mut interfaces = build_interfaces(
        mirror,
        &policy,
        &ordered_interface_members,
        &classified,
        &descriptors,
        &enums,
        &result_records,
    )?;
    if subpasses {
        subpass::add_interfaces(mirror, &mut interfaces)?;
    }
    compute_instance_needs(&mut interfaces, &policy.singleton_interface);

    let pattern_members = policy.generate.len();
    let override_members = policy.deviations.len()
        + policy.subpass.len()
        + policy
            .result_records
            .iter()
            .map(|row| row.extensions.len())
            .sum::<usize>();
    let wrapper_constructs = interfaces.len();
    let has_tiled_capabilities = interfaces
        .iter()
        .flat_map(|i| &i.methods)
        .any(|m| matches!(m, MethodPlan::Tiled(TiledQuery::Capabilities)));
    let result_constructs = result_records.len() + usize::from(has_tiled_capabilities);
    Ok(ApiPlan {
        policy,
        descriptors,
        namespaces,
        enums,
        result_records,
        interfaces,
        pattern_members,
        override_members,
        wrapper_constructs,
        result_constructs,
        has_tiled_capabilities,
    })
}

/// The IDL member that anchors a generated companion method.
///
/// A typed f32 member has no IDL declaration. It attaches to the IDL member of its byte-form
/// sibling, so the emitted method lands in the right class (S3).
fn synthetic_anchor(row: &ApiDeviationRow) -> Option<&'static str> {
    match (row.member.as_str(), row.pattern.as_str()) {
        ("GPU.tiled", "tiled-discovery") => Some("GPU.requestAdapter"),
        ("GPUAdapter.hasMultiSubpass" | "GPUAdapter.tiledCapabilities", "tiled-discovery") => {
            Some("GPUAdapter.features")
        }
        ("GPUDevice.hasMultiSubpass", "tiled-discovery") => Some("GPUDevice.features"),
        (GPU_QUEUE_WRITE_BUFFER_F32, TYPED_WRITE_F32_PATTERN) => Some("GPUQueue.writeBuffer"),
        (GPU_BUFFER_READ_MAPPED_RANGE_F32, TYPED_READ_F32_PATTERN) => {
            Some("GPUBuffer.getMappedRange")
        }
        _ => None,
    }
}

/// The API member name that an `[[typed_pairs]]` row's `object.method` source implies.
///
/// The result is the WebGPU spelling plus an `F32` suffix, for example `GPUQueue.writeBufferF32`.
/// A source without a dot returns `None`.
pub(crate) fn typed_pair_api_member(source: &str) -> Option<String> {
    let (object, method) = source.split_once('.')?;
    Some(format!(
        "GPU{}.{}F32",
        naming::pascal(object),
        naming::camel(method)
    ))
}

/// Whether the API policy carries a typed-f32 deviation row for `member`.
///
/// The plan calls this to refuse a typed pair whose API sibling no policy row anchors (S3).
pub(crate) fn has_synthetic_typed_anchor(policy: &Policy, member: &str) -> bool {
    policy.api.as_ref().is_some_and(|api| {
        api.deviations
            .iter()
            .any(|row| row.member == member && synthetic_anchor(row).is_some())
    })
}

/// Rejects a typed f32 deviation row that carries any reshape control.
///
/// The row has no IDL member to reshape, so member, pattern, and reason are the only fields it
/// accepts.
fn validate_synthetic_deviation(row: &ApiDeviationRow) -> Result<(), ApiPolicyError> {
    let controls_are_empty = row.boundary_receiver.is_none()
        && row.drop_arguments.is_empty()
        && !row.nullable_return
        && !row.boolean_result
        && row.begin_function.is_none()
        && row.boundary_arguments.is_empty()
        && row.overload_arguments.is_empty()
        && row.required_arguments.is_empty()
        && row.default_variant.is_none()
        && !row.required_field
        && row.field_default.is_none()
        && row.absent_boundary_values.is_empty()
        && row.boundary_defaults.is_empty()
        && row.record_entry_api.is_none()
        && row.record_entry_boundary.is_none()
        && row.required_limits_api.is_none()
        && row.required_limits_source.is_none()
        && row.required_limits_u32_unspecified.is_none();
    if controls_are_empty {
        Ok(())
    } else {
        Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: format!(
                "{} deviations accept only member, pattern, and reason",
                if row.pattern == "tiled-discovery" {
                    "tiled"
                } else {
                    "typed f32"
                }
            ),
        })
    }
}

/// Rejects a migrated enum in a C-to-script array-read position.
///
/// A migrated enum crosses as a string union through `@subscript-cenum`. That alias supplies a
/// function-position wire mapping and a script-to-C descriptor array. An array that the backend
/// fills has no such mapping, so the join refuses it.
fn validate_no_migrated_enum_array_reads(
    mirror: &MirrorModel,
    enums: &[EnumPlan],
    descriptors: &[DescriptorPlan],
) -> Result<(), ApiPolicyError> {
    let migrated = enums
        .iter()
        .map(|enum_plan| enum_plan.mirror_name.as_str())
        .collect::<BTreeSet<_>>();
    for function in mirror.functions.values() {
        if function
            .return_type
            .strip_suffix("[]")
            .is_some_and(|element| migrated.contains(element))
        {
            return Err(ApiPolicyError::Invalid {
                entry: format!("mirror.{}.return", function.name),
                message: "migrated enum appears in a C-to-script array-read position".to_owned(),
            });
        }
    }

    let input_array_fields = descriptors
        .iter()
        .flat_map(|descriptor| {
            descriptor
                .fields
                .iter()
                .filter(|field| matches!(field.conversion, DescriptorFieldConversion::EnumArray))
                .map(|field| (descriptor.boundary_name.as_str(), field.name.as_str()))
        })
        .collect::<BTreeSet<_>>();
    for (class, fields) in &mirror.classes {
        for field in fields {
            if field
                .ty
                .strip_suffix("[]")
                .is_some_and(|element| migrated.contains(element))
                && !input_array_fields.contains(&(class.as_str(), field.name.as_str()))
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{class}.{}", field.name),
                    message: "migrated enum appears in a C-to-script array-read position"
                        .to_owned(),
                });
            }
        }
    }
    Ok(())
}

/// Keeps one overload per IDL operation name.
///
/// An overloaded operation needs a deviation row whose `overload_arguments` names exactly one
/// overload by its argument names. A selector that matches no overload, that matches several,
/// or that names an operation without overloads is an invalid row.
fn select_operation_overloads(
    interface: &str,
    members: Vec<IdlMember>,
    policy: &ApiSection,
) -> Result<Vec<IdlMember>, ApiPolicyError> {
    let mut groups: BTreeMap<&str, Vec<&IdlMember>> = BTreeMap::new();
    for member in &members {
        groups.entry(&member.name).or_default().push(member);
    }
    let mut selected = BTreeMap::new();
    for (name, overloads) in groups.iter().filter(|(_, members)| members.len() > 1) {
        let key = format!("{interface}.{name}");
        let row = policy
            .deviations
            .iter()
            .find(|row| row.member == key)
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: key.clone(),
                message: format!(
                    "IDL operation has {} overloads; select one with overload_arguments in a deviation row",
                    overloads.len()
                ),
            })?;
        if row.overload_arguments.is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: key,
                message:
                    "overloaded IDL operation requires a non-empty overload_arguments selector"
                        .to_owned(),
            });
        }
        let matches = overloads
            .iter()
            .filter(|member| operation_argument_names(member) == row.overload_arguments)
            .copied()
            .collect::<Vec<_>>();
        let [chosen] = matches.as_slice() else {
            return Err(ApiPolicyError::Invalid {
                entry: row.member.clone(),
                message: format!(
                    "overload_arguments {:?} selects {} overloads, expected exactly one",
                    row.overload_arguments,
                    matches.len()
                ),
            });
        };
        selected.insert((*name).to_owned(), operation_argument_names(chosen));
    }
    for row in policy.deviations.iter().filter(|row| {
        row.member.starts_with(&format!("{interface}.")) && !row.overload_arguments.is_empty()
    }) {
        let name = row.member.split_once('.').map_or("", |(_, name)| name);
        if groups.get(name).map_or(0, Vec::len) < 2 {
            return Err(ApiPolicyError::Invalid {
                entry: row.member.clone(),
                message: "overload_arguments names an IDL operation without overloads".to_owned(),
            });
        }
    }
    let mut emitted = BTreeSet::new();
    Ok(members
        .into_iter()
        .filter(|member| {
            let Some(chosen) = selected.get(member.name.as_str()) else {
                return true;
            };
            operation_argument_names(member) == *chosen && emitted.insert(member.name.clone())
        })
        .collect())
}

/// The argument names of one IDL operation, in declaration order.
///
/// Any other member kind gives an empty list.
fn operation_argument_names(member: &IdlMember) -> Vec<String> {
    match &member.kind {
        IdlMemberKind::Operation { arguments, .. } => arguments
            .iter()
            .map(|argument| argument.name.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// Builds an `Unknown` policy error for one join key.
fn unknown(entry: &str) -> ApiPolicyError {
    ApiPolicyError::Unknown {
        entry: entry.to_owned(),
    }
}

/// Validates a reserved constructor deviation for a borrowed wrapper.
///
/// The caller requires a row when it selects `GPUAdapter` or `GPUDevice.queue`.
/// If a row exists without that requirement, return `Unknown`.
/// If the caller requires a row and none exists, return `Unpoliced`.
/// If the pattern differs or the row has any reshape control, return `Invalid`.
/// Return `Ok(Some(constructor))` for a valid row or `Ok(None)` if no row applies.
fn validate_borrowed_constructor_policy(
    policy: &ApiSection,
    constructor: &'static str,
    pattern: &str,
    handle: &str,
    required: bool,
) -> Result<Option<&'static str>, ApiPolicyError> {
    let row = policy
        .deviations
        .iter()
        .find(|row| row.member == constructor);
    if !required {
        if row.is_some() {
            return Err(unknown(constructor));
        }
        return Ok(None);
    }
    let row = row.ok_or_else(|| ApiPolicyError::Unpoliced {
        construct: constructor.to_owned(),
    })?;
    if row.pattern != pattern {
        return Err(ApiPolicyError::Invalid {
            entry: constructor.to_owned(),
            message: format!(
                "{handle} ownership transfer requires pattern `{pattern}`, found `{}`",
                row.pattern
            ),
        });
    }
    if row.boundary_receiver.is_some()
        || !row.drop_arguments.is_empty()
        || row.nullable_return
        || row.boolean_result
        || row.begin_function.is_some()
        || !row.boundary_arguments.is_empty()
        || !row.overload_arguments.is_empty()
        || !row.required_arguments.is_empty()
        || row.default_variant.is_some()
        || row.required_field
        || row.field_default.is_some()
        || !row.absent_boundary_values.is_empty()
        || !row.boundary_defaults.is_empty()
        || row.record_entry_api.is_some()
        || row.record_entry_boundary.is_some()
        || row.required_limits_api.is_some()
        || row.required_limits_source.is_some()
        || row.required_limits_u32_unspecified.is_some()
    {
        return Err(ApiPolicyError::Invalid {
            entry: constructor.to_owned(),
            message: format!("{pattern} accepts only member, pattern, and reason"),
        });
    }
    Ok(Some(constructor))
}

/// Checks every selected interface's IDL parent against its `[[api.interface_parents]]` row.
///
/// An interface that inherits needs a row that names the parent the pinned IDL declares. A row
/// for an interface that inherits nothing is `Dead`. Inheritance therefore never passes
/// unrecorded.
fn validate_interface_parents(idl: &IdlModel, policy: &ApiSection) -> Result<(), ApiPolicyError> {
    for row in &policy.interface_parents {
        idl.interface_parent(&row.interface)
            .map_err(|_| unknown(&row.interface))?;
    }

    let mut consumed = BTreeSet::new();
    let selected = policy
        .interfaces
        .iter()
        .map(String::as_str)
        .chain(
            policy
                .result_records
                .iter()
                .map(|row| row.interface.as_str()),
        )
        .chain(
            policy
                .flattened_interfaces
                .iter()
                .map(|row| row.interface.as_str()),
        )
        .collect::<Vec<_>>();
    for interface in selected {
        let parent = idl
            .interface_parent(interface)
            .map_err(|_| unknown(interface))?;
        let Some(parent) = parent else {
            continue;
        };
        let row = policy
            .interface_parents
            .iter()
            .find(|row| row.interface == interface)
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: format!("{interface}.parent"),
                message: format!(
                    "IDL interface inherits `{parent}`; add an [[api.interface_parents]] record with that parent and a reason"
                ),
            })?;
        if row.parent != parent {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{interface}.parent"),
                message: format!(
                    "policy names parent `{}`, but the pinned IDL declares `{parent}`",
                    row.parent
                ),
            });
        }
        consumed.insert(interface);
    }

    if let Some(row) = policy
        .interface_parents
        .iter()
        .find(|row| !consumed.contains(row.interface.as_str()))
    {
        return Err(ApiPolicyError::Dead {
            entry: format!("{}.parent", row.interface),
        });
    }
    Ok(())
}

/// Checks one mirror function's parameter types against the expected list, in order.
fn validate_parameter_types(
    function: &crate::api_model::MirrorFunction,
    expected: &[String],
) -> Result<(), ApiPolicyError> {
    let actual = function
        .params
        .iter()
        .map(|parameter| parameter.ty.clone())
        .collect::<Vec<_>>();
    if actual == expected {
        Ok(())
    } else {
        Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{}", function.name),
            message: format!("parameter types are {actual:?}, expected {expected:?}"),
        })
    }
}

/// Marks one ledger row consumed. A key that no row carries changes nothing.
fn consume(ledger: &mut [LedgerRow], key: &str) {
    if let Some(row) = ledger.iter_mut().find(|row| row.key == key) {
        row.consumed = true;
    }
}

/// Rejects a repeated key in every `[api]` policy section (J9).
///
/// Each section carries its own key space. A dictionary mapping claims its dictionary, its API
/// name, its IDL type, and its boundary name, so two rows collide on none of the four.
fn check_policy_duplicates(policy: &ApiSection) -> Result<(), ApiPolicyError> {
    for names in [
        &policy.interfaces,
        &policy.dictionaries,
        &policy.namespaces,
        &policy.enums,
    ] {
        let mut seen = BTreeSet::new();
        for name in names {
            if !seen.insert(name) {
                return Err(ApiPolicyError::Duplicate {
                    entry: name.clone(),
                });
            }
        }
    }
    let mut selected_interfaces = BTreeSet::new();
    for interface in &policy.interfaces {
        selected_interfaces.insert(interface.as_str());
    }
    for row in &policy.result_records {
        if !selected_interfaces.insert(row.interface.as_str()) {
            return Err(ApiPolicyError::Duplicate {
                entry: row.interface.clone(),
            });
        }
    }
    for row in &policy.flattened_interfaces {
        if !selected_interfaces.insert(row.interface.as_str()) {
            return Err(ApiPolicyError::Duplicate {
                entry: row.interface.clone(),
            });
        }
    }
    let mut interface_parents = BTreeSet::new();
    for row in &policy.interface_parents {
        if !interface_parents.insert(&row.interface) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.parent", row.interface),
            });
        }
    }
    let mut namespace_mappings = BTreeSet::new();
    let mut namespace_boundaries = BTreeSet::new();
    for row in &policy.namespace_mappings {
        if !namespace_mappings.insert(&row.namespace) || !namespace_boundaries.insert(&row.boundary)
        {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.namespace_mapping", row.namespace),
            });
        }
    }
    let mut enum_members = BTreeSet::new();
    let mut mirror_members = BTreeSet::new();
    for row in &policy.enum_mappings {
        let key = format!("{}.{}", row.enum_name, row.member);
        if !enum_members.insert(key.clone()) {
            return Err(ApiPolicyError::Duplicate { entry: key });
        }
        if !mirror_members.insert(&row.mirror) {
            return Err(ApiPolicyError::Duplicate {
                entry: row.mirror.clone(),
            });
        }
    }
    let mut dictionary_mappings = BTreeSet::new();
    let mut dictionary_apis = BTreeSet::new();
    let mut dictionary_types = BTreeSet::new();
    let mut dictionary_boundaries = BTreeSet::new();
    for row in &policy.dictionary_mappings {
        if !dictionary_mappings.insert(&row.dictionary)
            || !dictionary_apis.insert(&row.api)
            || !dictionary_types.insert(&row.idl_type)
            || !dictionary_boundaries.insert(&row.boundary)
        {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.dictionary_mapping", row.dictionary),
            });
        }
    }
    let mut dictionary_aliases = BTreeSet::new();
    for row in &policy.dictionary_aliases {
        if !dictionary_aliases.insert(&row.dictionary) || row.dictionary == row.canonical {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.dictionary_alias", row.dictionary),
            });
        }
    }
    let mut dictionary_nestings = BTreeSet::new();
    for row in &policy.dictionary_nestings {
        let key = format!("{}.{}", row.dictionary, row.boundary_field);
        if !dictionary_nestings.insert(key.clone()) {
            return Err(ApiPolicyError::Duplicate { entry: key });
        }
    }
    let mut public_only_dictionaries = BTreeSet::new();
    for row in &policy.public_only_dictionaries {
        if !public_only_dictionaries.insert(&row.dictionary) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.public_only_dictionary", row.dictionary),
            });
        }
        if dictionary_mappings.contains(&row.dictionary) {
            return Err(ApiPolicyError::Invalid {
                entry: row.dictionary.clone(),
                message: "dictionary cannot have both boundary and public-only mappings".to_owned(),
            });
        }
    }
    let mut default_helper_members = BTreeSet::new();
    let mut default_helper_names = BTreeSet::new();
    for row in &policy.default_helper_renames {
        if !default_helper_members.insert(&row.member) || !default_helper_names.insert(&row.helper)
        {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.default_helper", row.member),
            });
        }
    }
    let mut enum_exclusions = BTreeSet::new();
    for row in &policy.enum_exclusions {
        let key = format!("{}.{}", row.enum_name, row.mirror);
        if !enum_exclusions.insert(key.clone()) {
            return Err(ApiPolicyError::Duplicate { entry: key });
        }
    }
    let mut generated = BTreeSet::new();
    for member in policy
        .generate
        .iter()
        .map(|row| &row.member)
        .chain(policy.deviations.iter().map(|row| &row.member))
    {
        if !generated.insert(member) {
            return Err(ApiPolicyError::Duplicate {
                entry: member.clone(),
            });
        }
    }
    let mut excluded = BTreeSet::new();
    for row in &policy.exclude {
        if !excluded.insert(&row.member) {
            return Err(ApiPolicyError::Duplicate {
                entry: row.member.clone(),
            });
        }
    }
    Ok(())
}

/// Rejects an empty reason in every `[api]` policy row that carries one (F18).
///
/// A reason records why the emitted shape leaves the IDL shape. An empty reason erases that
/// record.
fn check_reasons(policy: &ApiSection) -> Result<(), ApiPolicyError> {
    let mut required = vec![
        ("api.singleton", policy.singleton_reason.as_str()),
        ("api.dispose", policy.manual_dispose_reason.as_str()),
    ];
    if !policy.namespaces.is_empty() {
        required.push(("api.namespace", policy.namespace_reason.as_str()));
    }
    for row in &policy.result_records {
        required.push((row.interface.as_str(), row.reason.as_str()));
        required.extend(
            row.extensions
                .iter()
                .map(|extension| (extension.name.as_str(), extension.reason.as_str())),
        );
    }
    for row in &policy.flattened_interfaces {
        required.push((row.interface.as_str(), row.reason.as_str()));
    }
    for (entry, reason) in required {
        if reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: entry.to_owned(),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.interface_parents {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.parent", row.interface),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.namespace_mappings {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.namespace_mapping", row.namespace),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.dictionary_mappings {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.dictionary_mapping", row.dictionary),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.dictionary_aliases {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.dictionary_alias", row.dictionary),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.dictionary_nestings {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.{}", row.dictionary, row.boundary_field),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.public_only_dictionaries {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.public_only_dictionary", row.dictionary),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.default_helper_renames {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.default_helper", row.member),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.enum_mappings {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.{}", row.enum_name, row.member),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.enum_exclusions {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.{}", row.enum_name, row.mirror),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.deviations {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: row.member.clone(),
                message: "empty reason".to_owned(),
            });
        }
    }
    for row in &policy.exclude {
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: row.member.clone(),
                message: "empty reason".to_owned(),
            });
        }
    }
    Ok(())
}

/// Checks that the emission pattern matches the IDL member kind.
///
/// `deviation` selects the pattern set. A generate row admits the faithful patterns, and a
/// deviation row admits the reshaping ones. `result-record-field` is the one pattern both
/// sets admit.
fn validate_pattern(
    member: &IdlMember,
    pattern: &str,
    deviation: bool,
) -> Result<(), ApiPolicyError> {
    let valid = match (&member.kind, pattern) {
        (IdlMemberKind::Operation { .. }, "operation") => true,
        (IdlMemberKind::Operation { .. }, "async-request") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "attribute-accessor") if !deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-field") if !deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-required") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-default") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-optional-descriptor") if deviation => {
            true
        }
        (IdlMemberKind::DictionaryField { .. }, "dictionary-nullable-handle") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-required-handle") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-optional-handle") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-nullable-descriptor") if deviation => {
            true
        }
        (IdlMemberKind::DictionaryField { .. }, "dictionary-record-entries") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-required-limits") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-descriptor-array") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-required-optional-bool")
            if deviation =>
        {
            true
        }
        (IdlMemberKind::DictionaryField { .. }, "dictionary-handle-array") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-enum-array") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-union-descriptor") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "dictionary-boundary-default") if deviation => true,
        (IdlMemberKind::DictionaryField { .. }, "binding-resource") if deviation => true,
        (IdlMemberKind::NamespaceConstant { .. }, "namespace-constant") if !deviation => true,
        (IdlMemberKind::EnumValue, "enum-value") if !deviation => true,
        (IdlMemberKind::Operation { .. }, "write-buffer-range")
            if deviation && member.key() == "GPUQueue.writeBuffer" =>
        {
            true
        }
        (IdlMemberKind::Operation { .. }, "mapped-range") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "label-method") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "result-record-field") => true,
        (IdlMemberKind::Operation { .. }, "error-scope-pop") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "device-lost-poll") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "uncaptured-error-drain") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "feature-probe") if deviation => true,
        (IdlMemberKind::Attribute { .. }, "result-record-fill") if deviation => true,
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!("pattern `{pattern}` does not match the IDL member kind"),
        })
    }
}

/// Checks one deviation row's controls against the IDL member it names.
///
/// An operation row reshapes arguments and results. A dictionary-field row reshapes the field,
/// and each dictionary pattern requires its own controls. Every other member kind accepts
/// neither group. A control outside the member's group is an invalid row.
fn validate_deviation(member: &IdlMember, row: &ApiDeviationRow) -> Result<(), ApiPolicyError> {
    let arguments = match &member.kind {
        IdlMemberKind::Operation { arguments, .. } => arguments,
        IdlMemberKind::DictionaryField { .. } => {
            if !row.drop_arguments.is_empty()
                || !row.boundary_arguments.is_empty()
                || !row.overload_arguments.is_empty()
                || !row.required_arguments.is_empty()
                || row.default_variant.is_some()
                || row.nullable_return
                || row.boolean_result
                || row.begin_function.is_some()
            {
                return Err(ApiPolicyError::Invalid {
                    entry: row.member.clone(),
                    message: "dictionary deviations cannot reshape operation results or arguments"
                        .to_owned(),
                });
            }
            if row.pattern != "dictionary-record-entries"
                && (row.record_entry_api.is_some() || row.record_entry_boundary.is_some())
            {
                return Err(ApiPolicyError::Invalid {
                    entry: row.member.clone(),
                    message: "record entry controls require dictionary-record-entries".to_owned(),
                });
            }
            let has_required_limits_controls = row.required_limits_api.is_some()
                || row.required_limits_source.is_some()
                || row.required_limits_u32_unspecified.is_some();
            if row.pattern != "dictionary-required-limits" && has_required_limits_controls {
                return Err(ApiPolicyError::Invalid {
                    entry: row.member.clone(),
                    message: "required-limits controls require dictionary-required-limits"
                        .to_owned(),
                });
            }
            match row.pattern.as_str() {
                "dictionary-required" if row.required_field => {}
                "dictionary-default" if row.field_default.is_some() => {}
                "dictionary-optional-descriptor" if !row.absent_boundary_values.is_empty() => {}
                "dictionary-nullable-handle" if row.field_default.as_deref() == Some("null") => {}
                "dictionary-required-handle" => {}
                "dictionary-optional-handle" if row.field_default.as_deref() == Some("null") => {}
                "dictionary-nullable-descriptor"
                    if row.field_default.as_deref() == Some("null") => {}
                "dictionary-record-entries"
                    if row.field_default.as_deref() == Some("[]")
                        && row.record_entry_api.is_some()
                        && row.record_entry_boundary.is_some() => {}
                "dictionary-required-limits"
                    if row.required_limits_api.is_some()
                        && row.required_limits_source.is_some()
                        && row.required_limits_u32_unspecified.is_some() => {}
                "dictionary-descriptor-array" => {}
                "dictionary-required-optional-bool" if row.required_field => {}
                "dictionary-handle-array" => {}
                "dictionary-enum-array" => {}
                "dictionary-union-descriptor" if row.field_default.is_some() => {}
                "dictionary-boundary-default" if !row.boundary_defaults.is_empty() => {}
                "binding-resource" => {}
                _ => {
                    return Err(ApiPolicyError::Invalid {
                        entry: row.member.clone(),
                        message: format!(
                            "dictionary deviation fields do not match pattern `{}`",
                            row.pattern
                        ),
                    })
                }
            }
            return Ok(());
        }
        _ => {
            if !row.drop_arguments.is_empty()
                || !row.boundary_arguments.is_empty()
                || !row.overload_arguments.is_empty()
                || !row.required_arguments.is_empty()
                || row.default_variant.is_some()
            {
                return Err(ApiPolicyError::Invalid {
                    entry: row.member.clone(),
                    message: "only operations may reshape IDL arguments".to_owned(),
                });
            }
            if row.required_field
                || row.field_default.is_some()
                || !row.absent_boundary_values.is_empty()
                || !row.boundary_defaults.is_empty()
                || row.record_entry_api.is_some()
                || row.record_entry_boundary.is_some()
                || row.required_limits_api.is_some()
                || row.required_limits_source.is_some()
                || row.required_limits_u32_unspecified.is_some()
                || row.begin_function.is_some()
            {
                return Err(ApiPolicyError::Invalid {
                    entry: row.member.clone(),
                    message: "dictionary deviation controls apply only to dictionary fields"
                        .to_owned(),
                });
            }
            return Ok(());
        }
    };
    for dropped in &row.drop_arguments {
        if !arguments.iter().any(|argument| argument.name == *dropped) {
            return Err(unknown(&format!("{}.argument.{dropped}", row.member)));
        }
    }
    if !row.overload_arguments.is_empty()
        && operation_argument_names(member) != row.overload_arguments
    {
        return Err(ApiPolicyError::Invalid {
            entry: format!("{}.overload_arguments", row.member),
            message: "selected overload arguments moved after overload selection".to_owned(),
        });
    }
    for required in &row.required_arguments {
        let argument = arguments
            .iter()
            .find(|argument| argument.name == *required)
            .ok_or_else(|| unknown(&format!("{}.argument.{required}", row.member)))?;
        if !argument.optional || argument.default.is_none() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.argument.{required}", row.member),
                message: "required_arguments must name an optional IDL argument with a default"
                    .to_owned(),
            });
        }
    }
    if row.boolean_result && row.nullable_return {
        return Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: "boolean_result and nullable_return are mutually exclusive".to_owned(),
        });
    }
    if row.begin_function.is_some() && row.pattern != "async-request" {
        return Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: "begin_function applies only to async-request operations".to_owned(),
        });
    }
    if row.required_field {
        return Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: "required_field applies only to dictionary fields".to_owned(),
        });
    }
    if row.field_default.is_some()
        || !row.absent_boundary_values.is_empty()
        || !row.boundary_defaults.is_empty()
        || row.record_entry_api.is_some()
        || row.record_entry_boundary.is_some()
        || row.required_limits_api.is_some()
        || row.required_limits_source.is_some()
        || row.required_limits_u32_unspecified.is_some()
    {
        return Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: "dictionary deviation controls apply only to dictionary fields".to_owned(),
        });
    }
    Ok(())
}

/// Checks that the mirror declares the instance create, the pump, and the two future exports.
///
/// Every async method the API layer emits calls all four (F6, L8). The singleton's handle type
/// must exist too, because each wrapper reaches the instance through it.
fn validate_common_mirror(mirror: &MirrorModel, policy: &ApiSection) -> Result<(), ApiPolicyError> {
    for function in [
        "subscript_typegpu_create_instance",
        "subscript_typegpu_instance_process_events",
        "subscript_typegpu_future_status",
        "subscript_typegpu_future_drop",
    ] {
        if !mirror.functions.contains_key(function) {
            return Err(unknown(&format!("mirror.{function}")));
        }
    }
    let singleton_handle = format!("SubscriptTypegpu{}", policy.singleton_boundary);
    if !mirror.handles.contains(&singleton_handle) {
        return Err(unknown(&format!("mirror.{singleton_handle}")));
    }
    Ok(())
}

/// Builds one descriptor class plan per selected IDL dictionary.
///
/// Each dictionary joins a mirror boundary class, unless a `[[public_only_dictionaries]]` row
/// supplies the field types instead. An alias dictionary contributes no plan of its own. A
/// boundary field with no generated IDL member, no boundary default, and no nesting row is an
/// error, so the join stays total in both directions (J9).
fn build_descriptors(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
    enums: &[EnumPlan],
    result_records: &[ResultRecordPlan],
) -> Result<Vec<DescriptorPlan>, ApiPolicyError> {
    for row in &policy.dictionary_mappings {
        if !policy.dictionaries.contains(&row.dictionary) {
            return Err(unknown(&format!("{}.dictionary_mapping", row.dictionary)));
        }
        if !mirror.classes.contains_key(&row.boundary) {
            return Err(unknown(&format!("mirror.{}", row.boundary)));
        }
    }
    for row in &policy.dictionary_aliases {
        if !policy.dictionaries.contains(&row.dictionary) {
            return Err(unknown(&format!("{}.dictionary_alias", row.dictionary)));
        }
        if !policy.dictionaries.contains(&row.canonical) {
            return Err(unknown(&format!("{}.dictionary_alias", row.canonical)));
        }
        if policy
            .dictionary_aliases
            .iter()
            .any(|candidate| candidate.dictionary == row.canonical)
        {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.dictionary_alias", row.dictionary),
                message: "dictionary aliases cannot target another alias".to_owned(),
            });
        }
    }
    for row in &policy.dictionary_nestings {
        if !policy.dictionaries.contains(&row.dictionary) {
            return Err(unknown(&format!(
                "{}.{}",
                row.dictionary, row.boundary_field
            )));
        }
    }
    for row in &policy.public_only_dictionaries {
        if !policy.dictionaries.contains(&row.dictionary) {
            return Err(unknown(&format!(
                "{}.public_only_dictionary",
                row.dictionary
            )));
        }
    }
    let identities = policy
        .dictionaries
        .iter()
        .filter(|idl_name| {
            !policy
                .dictionary_aliases
                .iter()
                .any(|row| row.dictionary == **idl_name)
        })
        .map(|idl_name| {
            let idl_aliases = policy
                .dictionary_aliases
                .iter()
                .filter(|row| row.canonical == *idl_name)
                .map(|row| row.dictionary.clone())
                .collect::<Vec<_>>();
            if policy
                .public_only_dictionaries
                .iter()
                .any(|row| row.dictionary == *idl_name)
            {
                DescriptorPlan {
                    idl_name: idl_name.clone(),
                    idl_type: idl_name.clone(),
                    idl_aliases,
                    name: idl_name.clone(),
                    boundary_name: String::new(),
                    public_only: true,
                    fields: Vec::new(),
                    boundary_fields: Vec::new(),
                    boundary_defaults: BTreeMap::new(),
                    nested_boundaries: Vec::new(),
                }
            } else if let Some(row) = policy
                .dictionary_mappings
                .iter()
                .find(|row| row.dictionary == *idl_name)
            {
                DescriptorPlan {
                    idl_name: idl_name.clone(),
                    idl_type: row.idl_type.clone(),
                    idl_aliases,
                    name: row.api.clone(),
                    boundary_name: row.boundary.clone(),
                    public_only: false,
                    fields: Vec::new(),
                    boundary_fields: Vec::new(),
                    boundary_defaults: BTreeMap::new(),
                    nested_boundaries: Vec::new(),
                }
            } else {
                DescriptorPlan {
                    idl_name: idl_name.clone(),
                    idl_type: idl_name.clone(),
                    idl_aliases,
                    name: idl_name.clone(),
                    boundary_name: format!(
                        "SubscriptTypegpu{}",
                        idl_name.trim_start_matches("GPU")
                    ),
                    public_only: false,
                    fields: Vec::new(),
                    boundary_fields: Vec::new(),
                    boundary_defaults: BTreeMap::new(),
                    nested_boundaries: Vec::new(),
                }
            }
        })
        .collect::<Vec<_>>();
    let mut plans = Vec::new();
    for identity in &identities {
        let name = &identity.idl_name;
        let boundary_name = &identity.boundary_name;
        let boundary_fields = if identity.public_only {
            let row = policy
                .public_only_dictionaries
                .iter()
                .find(|row| row.dictionary == *name)
                .ok_or_else(|| unknown(&format!("{name}.public_only_dictionary")))?;
            let mut seen = BTreeSet::new();
            row.field_types
                .iter()
                .map(|entry| {
                    let (field, ty) =
                        entry
                            .split_once('=')
                            .ok_or_else(|| ApiPolicyError::Invalid {
                                entry: format!("{name}.public_only_dictionary"),
                                message: format!("malformed field type join `{entry}`"),
                            })?;
                    if !seen.insert(field) {
                        return Err(ApiPolicyError::Duplicate {
                            entry: format!("{name}.{field}"),
                        });
                    }
                    Ok(MirrorField {
                        name: field.to_owned(),
                        ty: ty.to_owned(),
                    })
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            mirror
                .classes
                .get(boundary_name)
                .ok_or_else(|| unknown(&format!("mirror.{boundary_name}")))?
                .clone()
        };
        let nested_boundaries =
            nested_boundaries_for(mirror, policy, name, boundary_name, &boundary_fields)?;
        let members = ordered.get(name).ok_or_else(|| unknown(name))?;
        let mut fields = Vec::new();
        let mut boundary_defaults = BTreeMap::new();
        for member in members {
            let classified_member = classified
                .get(&member.key())
                .ok_or_else(|| unknown(&member.key()))?;
            if matches!(classified_member.classification, Classification::Exclude) {
                continue;
            }
            let IdlMemberKind::DictionaryField {
                ty,
                required,
                default,
            } = &member.kind
            else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "selected dictionary contains a non-field member".to_owned(),
                });
            };
            if let Classification::Deviation(row) = &classified_member.classification {
                // `GPUBindingResource` is an IDL union. The boundary spells it as five flat
                // fields, each nullable, and the backend validates the combination (C2).
                if row.pattern == "binding-resource" {
                    if name != "GPUBindGroupEntry"
                        || !matches!(ty, IdlType::Named { name, .. } if name == "GPUBindingResource")
                    {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: "binding-resource requires GPUBindGroupEntry.resource"
                                .to_owned(),
                        });
                    }
                    let resource_fields = [
                        (
                            "buffer",
                            "GPUBuffer | null",
                            "null",
                            "SubscriptTypegpuBuffer",
                            "buffer",
                        ),
                        ("offset", "u64", "0", "", ""),
                        ("size", "u64", "0", "", ""),
                        (
                            "sampler",
                            "GPUSampler | null",
                            "null",
                            "SubscriptTypegpuSampler",
                            "sampler",
                        ),
                        (
                            "textureView",
                            "GPUTextureView | null",
                            "null",
                            "SubscriptTypegpuTextureView",
                            "textureView",
                        ),
                    ];
                    for (field_name, api_type, default_value, handle, raw_field) in resource_fields
                    {
                        let boundary_field = boundary_fields
                            .iter()
                            .find(|field| field.name == field_name)
                            .ok_or_else(|| {
                                unknown(&format!("mirror.{boundary_name}.{field_name}"))
                            })?;
                        let conversion = if handle.is_empty() {
                            if boundary_field.ty != api_type {
                                return Err(ApiPolicyError::Invalid {
                                    entry: member.key(),
                                    message: format!(
                                        "flattened `{field_name}` declares `{}`, expected `{api_type}`",
                                        boundary_field.ty
                                    ),
                                });
                            }
                            DescriptorFieldConversion::Direct
                        } else {
                            if boundary_field.ty != format!("{handle} | null") {
                                return Err(ApiPolicyError::Invalid {
                                    entry: member.key(),
                                    message: format!(
                                        "flattened `{field_name}` declares `{}`, expected `{handle} | null`",
                                        boundary_field.ty
                                    ),
                                });
                            }
                            DescriptorFieldConversion::NullableHandle {
                                boundary_name: handle.to_owned(),
                                api_name: api_type.trim_end_matches(" | null").to_owned(),
                                raw_field: raw_field.to_owned(),
                            }
                        };
                        fields.push(DescriptorFieldPlan {
                            name: field_name.to_owned(),
                            ty: api_type.to_owned(),
                            required: false,
                            default: Some(default_value.to_owned()),
                            conversion,
                        });
                    }
                    continue;
                }
            }
            let mirror_field = if let Some(nested) = nested_boundaries
                .iter()
                .find(|nested| nested.members.contains(&member.name))
            {
                mirror
                    .classes
                    .get(&nested.boundary_name)
                    .and_then(|fields| fields.iter().find(|field| field.name == member.name))
                    .ok_or_else(|| {
                        unknown(&format!("mirror.{}.{}", nested.boundary_name, member.name))
                    })?
            } else {
                boundary_fields
                    .iter()
                    .find(|field| field.name == member.name)
                    .ok_or_else(|| unknown(&format!("mirror.{boundary_name}.{}", member.name)))?
            };
            let field_pattern = match &classified_member.classification {
                Classification::Generate(pattern) => pattern.as_str(),
                Classification::Deviation(row) => row.pattern.as_str(),
                Classification::Exclude => {
                    return Err(internal(
                        "api::build_descriptors",
                        "excluded fields returned above",
                    ))
                }
            };
            let (api_type, conversion) = descriptor_field_shape(
                mirror,
                policy,
                member,
                ty,
                mirror_field,
                &identities,
                enums,
                field_pattern,
                match &classified_member.classification {
                    Classification::Deviation(row) => Some(row),
                    _ => None,
                },
                result_records,
            )?;
            let (required, field_default) = match &classified_member.classification {
                Classification::Deviation(row) if row.pattern == "dictionary-required" => {
                    (true, None)
                }
                Classification::Deviation(row)
                    if row.pattern == "dictionary-required-optional-bool" =>
                {
                    (true, None)
                }
                Classification::Deviation(row) if row.pattern == "dictionary-default" => {
                    (false, row.field_default.clone())
                }
                Classification::Deviation(row) if row.pattern == "dictionary-union-descriptor" => {
                    (false, row.field_default.clone())
                }
                Classification::Deviation(row)
                    if row.pattern == "dictionary-optional-descriptor" =>
                {
                    (false, Some("null".to_owned()))
                }
                Classification::Deviation(row)
                    if row.pattern == "dictionary-nullable-handle"
                        || row.pattern == "dictionary-optional-handle"
                        || row.pattern == "dictionary-nullable-descriptor"
                        || row.pattern == "dictionary-record-entries" =>
                {
                    (false, row.field_default.clone())
                }
                Classification::Deviation(row) if row.pattern == "dictionary-required-limits" => {
                    (*required, default.clone())
                }
                Classification::Deviation(row)
                    if row.pattern == "dictionary-handle-array"
                        || row.pattern == "dictionary-enum-array"
                        || row.pattern == "dictionary-boundary-default"
                        || row.pattern == "dictionary-descriptor-array" =>
                {
                    (*required, default.clone())
                }
                Classification::Deviation(row) if row.pattern == "dictionary-required-handle" => {
                    (true, None)
                }
                Classification::Deviation(row) => {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!("unsupported dictionary pattern `{}`", row.pattern),
                    })
                }
                _ => (*required, default.clone()),
            };
            if let Classification::Deviation(row) = &classified_member.classification {
                for entry in &row.boundary_defaults {
                    let (field, value) =
                        entry
                            .split_once('=')
                            .ok_or_else(|| ApiPolicyError::Invalid {
                                entry: member.key(),
                                message: format!("malformed boundary default `{entry}`"),
                            })?;
                    if boundary_defaults
                        .insert(field.to_owned(), value.to_owned())
                        .is_some()
                    {
                        return Err(ApiPolicyError::Duplicate {
                            entry: format!("mirror.{boundary_name}.{field}"),
                        });
                    }
                }
            }
            fields.push(DescriptorFieldPlan {
                name: member.name.clone(),
                ty: api_type,
                required,
                default: if required { None } else { field_default },
                conversion,
            });
        }
        if name == "GPUBindGroupLayoutEntry" && !policy.subpass.is_empty() {
            fields.push(subpass::input_field(&boundary_fields)?);
        }
        for field in &boundary_fields {
            if !fields.iter().any(|candidate| candidate.name == field.name)
                && !boundary_defaults.contains_key(&field.name)
                && !nested_boundaries
                    .iter()
                    .any(|nested| nested.field_name == field.name)
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{boundary_name}.{}", field.name),
                    message: "facade descriptor field has no generated IDL dictionary member"
                        .to_owned(),
                });
            }
        }
        for field in boundary_defaults.keys() {
            if !boundary_fields
                .iter()
                .any(|candidate| &candidate.name == field)
            {
                return Err(unknown(&format!("mirror.{boundary_name}.{field}")));
            }
        }
        plans.push(DescriptorPlan {
            idl_name: name.clone(),
            idl_type: identity.idl_type.clone(),
            idl_aliases: identity.idl_aliases.clone(),
            name: identity.name.clone(),
            boundary_name: boundary_name.clone(),
            public_only: identity.public_only,
            fields,
            boundary_fields,
            boundary_defaults,
            nested_boundaries,
        });
    }
    validate_dictionary_aliases(policy, ordered, classified)?;
    Ok(plans)
}

/// Plans the boundary fields that hold a nested aggregate built from several IDL members.
///
/// Each `[[dictionary_nestings]]` row names one boundary field, its class, and the members that
/// fill it in constructor order. The nested class's field names must equal that member list
/// exactly.
fn nested_boundaries_for(
    mirror: &MirrorModel,
    policy: &ApiSection,
    dictionary: &str,
    boundary_name: &str,
    boundary_fields: &[MirrorField],
) -> Result<Vec<NestedBoundaryPlan>, ApiPolicyError> {
    let mut plans = Vec::new();
    let mut claimed_members = BTreeSet::new();
    let mut claimed_fields = BTreeSet::new();
    for row in policy
        .dictionary_nestings
        .iter()
        .filter(|row| row.dictionary == dictionary)
    {
        if !claimed_fields.insert(&row.boundary_field) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{dictionary}.{}", row.boundary_field),
            });
        }
        if row.members.is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{dictionary}.{}", row.boundary_field),
                message: "dictionary nesting must claim at least one IDL member".to_owned(),
            });
        }
        for member in &row.members {
            if !claimed_members.insert(member) {
                return Err(ApiPolicyError::Duplicate {
                    entry: format!("{dictionary}.{member}"),
                });
            }
        }
        let boundary_field = boundary_fields
            .iter()
            .find(|field| field.name == row.boundary_field)
            .ok_or_else(|| unknown(&format!("mirror.{boundary_name}.{}", row.boundary_field)))?;
        if boundary_field.ty != row.boundary {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{dictionary}.{}", row.boundary_field),
                message: format!(
                    "dictionary nesting names `{}`, but mirror field declares `{}`",
                    row.boundary, boundary_field.ty
                ),
            });
        }
        let nested_fields = mirror
            .classes
            .get(&row.boundary)
            .ok_or_else(|| unknown(&format!("mirror.{}", row.boundary)))?;
        let actual = nested_fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>();
        let expected = row.members.iter().map(String::as_str).collect::<Vec<_>>();
        if actual != expected {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{dictionary}.{}", row.boundary_field),
                message: format!(
                    "nested mirror fields are {actual:?}, expected policy members {expected:?}"
                ),
            });
        }
        plans.push(NestedBoundaryPlan {
            field_name: row.boundary_field.clone(),
            boundary_name: row.boundary.clone(),
            members: row.members.clone(),
        });
    }
    Ok(plans)
}

/// Checks that an alias dictionary matches its canonical dictionary member for member.
///
/// The names, the kinds, and the J9 classifications must all agree. The alias emits no class of
/// its own, so a script that names it reaches the canonical class.
fn validate_dictionary_aliases(
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
) -> Result<(), ApiPolicyError> {
    for row in &policy.dictionary_aliases {
        let canonical = ordered
            .get(&row.canonical)
            .ok_or_else(|| unknown(&row.canonical))?;
        let alias = ordered
            .get(&row.dictionary)
            .ok_or_else(|| unknown(&row.dictionary))?;
        if canonical.len() != alias.len() {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.dictionary_alias", row.dictionary),
                message: format!(
                    "alias has {} fields, but canonical `{}` has {}",
                    alias.len(),
                    row.canonical,
                    canonical.len()
                ),
            });
        }
        for (canonical_member, alias_member) in canonical.iter().zip(alias) {
            if canonical_member.name != alias_member.name
                || canonical_member.kind != alias_member.kind
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{}.dictionary_alias", row.dictionary),
                    message: format!(
                        "alias field `{}` does not exactly match canonical `{}.{}`",
                        alias_member.name, row.canonical, canonical_member.name
                    ),
                });
            }
            let canonical_class = classified
                .get(&canonical_member.key())
                .ok_or_else(|| unknown(&canonical_member.key()))?;
            let alias_class = classified
                .get(&alias_member.key())
                .ok_or_else(|| unknown(&alias_member.key()))?;
            if classification_shape(canonical_class) != classification_shape(alias_class) {
                return Err(ApiPolicyError::Invalid {
                    entry: alias_member.key(),
                    message: format!(
                        "dictionary alias policy does not match canonical `{}.{}`",
                        row.canonical, canonical_member.name
                    ),
                });
            }
        }
    }
    Ok(())
}

/// A comparable text form of one member's classification, for the alias equality check.
///
/// The text carries the pattern and every deviation control, so two rows compare equal only
/// when they reshape their member the same way.
fn classification_shape(classified: &ClassifiedMember) -> String {
    match &classified.classification {
        Classification::Generate(pattern) => format!("generate:{pattern}"),
        Classification::Exclude => "exclude".to_owned(),
        Classification::Deviation(row) => format!(
            "deviation:{}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}:{:?}",
            row.pattern,
            row.drop_arguments,
            row.nullable_return,
            row.boolean_result,
            row.begin_function,
            row.boundary_arguments,
            row.default_variant,
            row.required_field,
            row.field_default,
            row.absent_boundary_values,
            row.boundary_defaults,
            row.record_entry_api,
            row.record_entry_boundary,
            row.required_limits_api,
            row.required_limits_source,
            row.required_limits_u32_unspecified,
        ),
    }
}

/// The API type and the lowering plan of one descriptor field.
///
/// The join reads the IDL type, the mirror field type, and the pattern together. A pattern that
/// claims no conversion for the mirror type is an error. Direct emission stays restricted to a
/// non-null scalar, boolean, or string field, so every handle, descriptor, array, and record
/// shape needs its own deviation row.
#[allow(clippy::too_many_arguments)]
fn descriptor_field_shape(
    mirror: &MirrorModel,
    policy: &ApiSection,
    member: &IdlMember,
    idl_type: &IdlType,
    mirror_field: &MirrorField,
    descriptors: &[DescriptorPlan],
    enums: &[EnumPlan],
    pattern: &str,
    deviation: Option<&ApiDeviationRow>,
    result_records: &[ResultRecordPlan],
) -> Result<(String, DescriptorFieldConversion), ApiPolicyError> {
    let mirror_nullable = mirror_field.ty.ends_with(" | null");
    let mirror_type = mirror_field.ty.trim_end_matches(" | null");
    if let Some(row) = deviation.filter(|row| row.pattern == "dictionary-required-limits") {
        if !matches!(
            idl_type,
            IdlType::Record { key, value }
                if key == "DOMString" && matches!(value.as_ref(), IdlType::Other)
        ) {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "dictionary-required-limits requires record<DOMString, (GPUSize64 or undefined)>"
                    .to_owned(),
            });
        }
        if !mirror_nullable {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-required-limits requires a nullable mirror aggregate, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let source_name = row.required_limits_source.as_deref().unwrap_or_default();
        let source = result_records
            .iter()
            .find(|record| record.name == source_name)
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-required-limits source `{source_name}` is not a selected result record"
                ),
            })?;
        if source.boundary_name != mirror_type {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "required-limits source `{source_name}` joins `{}`, but the mirror field declares `{}`",
                    source.boundary_name, mirror_field.ty
                ),
            });
        }
        let fields = source
            .fields
            .iter()
            .map(|field| {
                if !matches!(field.conversion, ResultRecordFieldConversion::Direct)
                    || !matches!(field.ty.as_str(), "u32" | "u64")
                {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{source_name}.{}", field.name),
                        message: format!(
                            "required-limits fields must be direct u32 or u64 scalars, found `{}`",
                            field.ty
                        ),
                    });
                }
                Ok(RequiredLimitFieldPlan {
                    name: field.name.clone(),
                    ty: field.ty.clone(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if fields.is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: source_name.to_owned(),
                message: "required-limits source has no public fields".to_owned(),
            });
        }
        let u32_unspecified = row.required_limits_u32_unspecified.unwrap_or_default();
        if u32_unspecified != u32::MAX {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "required-limits u32 unspecified sentinel is `{u32_unspecified}`, expected `{}`",
                    u32::MAX
                ),
            });
        }
        let api_name = row.required_limits_api.as_deref().unwrap_or_default();
        if api_name.is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "required-limits public descriptor name is empty".to_owned(),
            });
        }
        return Ok((
            api_name.to_owned(),
            DescriptorFieldConversion::RequiredLimits {
                api_name: api_name.to_owned(),
                boundary_name: source.boundary_name.clone(),
                fields,
                u32_unspecified,
            },
        ));
    }
    if deviation.is_some_and(|row| row.pattern == "dictionary-union-descriptor") {
        if mirror_nullable {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-union-descriptor requires a non-null mirror aggregate, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let descriptor = descriptors
            .iter()
            .find(|descriptor| descriptor.boundary_name == mirror_type)
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "mirror aggregate `{mirror_type}` has no selected public dictionary branch"
                ),
            })?;
        if !matches!(idl_type, IdlType::Other)
            && !matches!(
                idl_type,
                IdlType::Named {
                    name,
                    nullable: false
                } if descriptor.idl_type == *name
            )
        {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-union-descriptor requires the mapped IDL union type `{}`, found `{idl_type:?}`",
                    descriptor.idl_type
                ),
            });
        }
        return Ok((
            descriptor.name.clone(),
            DescriptorFieldConversion::Descriptor(descriptor.boundary_name.clone()),
        ));
    }
    if deviation.is_some_and(|row| row.pattern == "dictionary-required-handle") {
        if !matches!(
            &member.kind,
            IdlMemberKind::DictionaryField {
                ty: IdlType::Other,
                required: true,
                ..
            }
        ) {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message:
                    "dictionary-required-handle requires a required non-modelled IDL type (union)"
                        .to_owned(),
            });
        }
        if !mirror.handles.contains(mirror_type) {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-required-handle requires a mirror handle, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let api = policy
            .interfaces
            .iter()
            .find(|interface| {
                format!("SubscriptTypegpu{}", interface.trim_start_matches("GPU")) == mirror_type
            })
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!("mirror handle `{mirror_type}` has no selected public wrapper"),
            })?;
        return Ok((
            api.clone(),
            DescriptorFieldConversion::Handle(raw_field_for_api(api, policy)),
        ));
    }
    if deviation.is_some_and(|row| row.pattern == "dictionary-optional-handle") {
        let IdlType::Named {
            name,
            nullable: false,
        } = idl_type
        else {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "dictionary-optional-handle requires a non-null named IDL handle type"
                    .to_owned(),
            });
        };
        if !matches!(
            &member.kind,
            IdlMemberKind::DictionaryField {
                required: false,
                default: None,
                ..
            }
        ) || !mirror_nullable
            || !mirror.handles.contains(mirror_type)
        {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-optional-handle requires an optional IDL field joined to a nullable mirror handle, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let api = policy
            .interfaces
            .iter()
            .find(|interface| {
                format!("SubscriptTypegpu{}", interface.trim_start_matches("GPU")) == mirror_type
            })
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!("mirror handle `{mirror_type}` has no selected public wrapper"),
            })?;
        if api != name {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "IDL handle `{name}` joins public wrapper `{api}`, but the names differ"
                ),
            });
        }
        return Ok((
            format!("{api} | null"),
            DescriptorFieldConversion::NullableHandle {
                boundary_name: mirror_type.to_owned(),
                api_name: api.clone(),
                raw_field: raw_field_for_api(api, policy),
            },
        ));
    }
    if deviation.is_some_and(|row| row.pattern == "dictionary-nullable-handle") {
        if !matches!(idl_type, IdlType::Other) {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "dictionary-nullable-handle requires a non-modelled IDL type (union)"
                    .to_owned(),
            });
        }
        if !mirror_nullable || !mirror.handles.contains(mirror_type) {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-nullable-handle requires a nullable mirror handle, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let api = policy
            .interfaces
            .iter()
            .find(|interface| {
                format!("SubscriptTypegpu{}", interface.trim_start_matches("GPU")) == mirror_type
            })
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!("mirror handle `{mirror_type}` has no selected public wrapper"),
            })?;
        return Ok((
            format!("{api} | null"),
            DescriptorFieldConversion::NullableHandle {
                boundary_name: mirror_type.to_owned(),
                api_name: api.clone(),
                raw_field: raw_field_for_api(api, policy),
            },
        ));
    }
    if deviation.is_some_and(|row| row.pattern == "dictionary-required-optional-bool") {
        if !matches!(idl_type, IdlType::Boolean)
            || mirror_field.ty != "SubscriptTypegpuOptionalBool"
        {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "dictionary-required-optional-bool requires an IDL boolean joined to SubscriptTypegpuOptionalBool, found `{}`",
                    mirror_field.ty
                ),
            });
        }
        let optional_bool = mirror
            .enums
            .get("SubscriptTypegpuOptionalBool")
            .ok_or_else(|| unknown("mirror.SubscriptTypegpuOptionalBool"))?;
        for constant in [
            "SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_FALSE",
            "SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_TRUE",
        ] {
            if !optional_bool.members.contains_key(constant) {
                return Err(unknown(&format!(
                    "mirror.SubscriptTypegpuOptionalBool.{constant}"
                )));
            }
        }
        return Ok((
            "boolean".to_owned(),
            DescriptorFieldConversion::RequiredOptionalBool,
        ));
    }
    match idl_type {
        IdlType::Named { name, .. } => {
            if let Some(enum_plan) = enums.iter().find(|plan| plan.name == *name) {
                if mirror_nullable {
                    return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                }
                if !matches!(pattern, "dictionary-field" | "dictionary-required") {
                    return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                }
                if mirror_type != enum_plan.mirror_name {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "IDL enum `{name}` joins `{}`, but the mirror field declares `{}`",
                            enum_plan.mirror_name, mirror_field.ty
                        ),
                    });
                }
                let absence_capable = matches!(
                    &member.kind,
                    IdlMemberKind::DictionaryField {
                        required: false,
                        default: None,
                        ..
                    }
                );
                if absence_capable {
                    if pattern != "dictionary-field" {
                        return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                    }
                    let undefined_member = facade_enum_member(&enum_plan.mirror_name, "undefined");
                    let mirror_enum = mirror
                        .enums
                        .get(&enum_plan.mirror_name)
                        .ok_or_else(|| unknown(&format!("mirror.{}", enum_plan.mirror_name)))?;
                    if !mirror_enum.members.contains_key(&undefined_member) {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "absence-capable IDL enum `{name}` requires mirror constant `{undefined_member}`"
                            ),
                        });
                    }
                    if !policy
                        .enum_exclusions
                        .iter()
                        .any(|row| row.enum_name == *name && row.mirror == undefined_member)
                    {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "absence-capable IDL enum `{name}` requires `{undefined_member}` to be a boundary-only enum exclusion"
                            ),
                        });
                    }
                    return Ok((
                        name.clone(),
                        DescriptorFieldConversion::OptionalEnum {
                            public_name: enum_plan.name.clone(),
                            undefined_key: enum_plan
                                .exclusions
                                .iter()
                                .find(|member| member.mirror_name == undefined_member)
                                .map(|member| member.idl_name.clone())
                                .ok_or_else(|| ApiPolicyError::Invalid {
                                    entry: member.key(),
                                    message: format!(
                                        "absence-capable IDL enum `{name}` has no generated alias member for `{undefined_member}`"
                                    ),
                                })?,
                        },
                    ));
                }
                return Ok((name.clone(), DescriptorFieldConversion::Enum));
            }
            if let Some(descriptor) = descriptors
                .iter()
                .find(|descriptor| descriptor_matches_idl_type(descriptor, name))
            {
                if descriptor.public_only {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "public-only dictionary `{name}` has no standalone boundary aggregate"
                        ),
                    });
                }
                if mirror_type != descriptor.boundary_name {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "IDL dictionary type `{name}` joins `{}`, but the mirror field declares `{}`",
                            descriptor.boundary_name, mirror_field.ty
                        ),
                    });
                }
                if deviation.is_some_and(|row| row.pattern == "dictionary-nullable-descriptor") {
                    if !mirror_nullable {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "dictionary-nullable-descriptor requires a nullable mirror class, found `{}`",
                                mirror_field.ty
                            ),
                        });
                    }
                    return Ok((
                        format!("{} | null", descriptor.name),
                        DescriptorFieldConversion::NullableDescriptor {
                            boundary_name: descriptor.boundary_name.clone(),
                        },
                    ));
                }
                if mirror_nullable {
                    return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                }
                if deviation.is_some_and(|row| row.pattern == "dictionary-optional-descriptor") {
                    let absent_values: Vec<String> = deviation
                        .map(|row| {
                            row.absent_boundary_values
                                .iter()
                                .map(|value| cenum_boundary_value(value, enums))
                                .collect()
                        })
                        .unwrap_or_default();
                    if absent_values.len()
                        != mirror
                            .classes
                            .get(&descriptor.boundary_name)
                            .map_or(0, Vec::len)
                    {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "absent boundary constructor has {} values, expected {}",
                                absent_values.len(),
                                mirror
                                    .classes
                                    .get(&descriptor.boundary_name)
                                    .map_or(0, Vec::len)
                            ),
                        });
                    }
                    return Ok((
                        format!("{} | null", descriptor.name),
                        DescriptorFieldConversion::OptionalDescriptor {
                            boundary_name: descriptor.boundary_name.clone(),
                            absent_values,
                        },
                    ));
                }
                if pattern != "dictionary-field" {
                    return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                }
                return Ok((
                    descriptor.name.clone(),
                    DescriptorFieldConversion::Descriptor(descriptor.boundary_name.clone()),
                ));
            }
            if mirror.handles.contains(mirror_type) {
                if mirror_nullable {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "nullable mirror handle `{}` requires an explicit nullable-handle conversion plan; unconditional handle reads are forbidden",
                            mirror_field.ty
                        ),
                    });
                }
                if pattern != "dictionary-field" {
                    return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                }
                let api = policy
                    .interfaces
                    .iter()
                    .find(|interface| {
                        format!("SubscriptTypegpu{}", interface.trim_start_matches("GPU"))
                            == mirror_type
                    })
                    .ok_or_else(|| ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "mirror handle `{mirror_type}` has no selected public wrapper"
                        ),
                    })?;
                if api != name {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "IDL handle `{name}` joins public wrapper `{api}`, but the names differ"
                        ),
                    });
                }
                return Ok((
                    api.clone(),
                    DescriptorFieldConversion::Handle(raw_field_for_api(api, policy)),
                ));
            }
        }
        IdlType::Sequence(inner) => {
            if let IdlType::Named { name, nullable } = inner.as_ref() {
                if let Some(enum_plan) = enums.iter().find(|plan| plan.name == *name) {
                    let nullable_array_claim =
                        deviation.is_some_and(|row| row.pattern == "dictionary-enum-array");
                    if nullable_array_claim && !*nullable {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: "dictionary-enum-array requires nullable IDL enum elements"
                                .to_owned(),
                        });
                    }
                    if (*nullable && !nullable_array_claim)
                        || (!*nullable && pattern != "dictionary-field")
                    {
                        return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                    }
                    let expected = format!("{}[]", enum_plan.mirror_name);
                    if mirror_type != expected {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "IDL enum sequence `{name}` joins `{expected}`, but the mirror field declares `{}`",
                                mirror_field.ty
                            ),
                        });
                    }
                    return Ok((format!("{name}[]"), DescriptorFieldConversion::EnumArray));
                }
                if let Some(descriptor) = descriptors
                    .iter()
                    .find(|descriptor| descriptor_matches_idl_type(descriptor, name))
                {
                    if *nullable
                        && deviation.is_none_or(|row| row.pattern != "dictionary-descriptor-array")
                    {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: "nullable dictionary-element arrays require an explicit dictionary-descriptor-array policy row"
                                .to_owned(),
                        });
                    }
                    if !*nullable && pattern != "dictionary-field" {
                        return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
                    }
                    if descriptor.public_only {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "public-only dictionary `{name}` has no standalone boundary aggregate"
                            ),
                        });
                    }
                    let expected = format!("{}[]", descriptor.boundary_name);
                    if mirror_type != expected {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "IDL dictionary sequence `{name}` joins `{expected}`, but the mirror field declares `{}`",
                                mirror_field.ty
                            ),
                        });
                    }
                    return Ok((
                        format!("{}[]", descriptor.name),
                        DescriptorFieldConversion::DescriptorArray(
                            descriptor.boundary_name.clone(),
                        ),
                    ));
                }
                let expected_handle = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
                if mirror.handles.contains(&expected_handle) {
                    let expected = format!("{expected_handle}[]");
                    if mirror_type != expected {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "IDL handle sequence `{name}` joins `{expected}`, but the mirror field declares `{}`",
                                mirror_field.ty
                            ),
                        });
                    }
                    if deviation.is_none_or(|row| row.pattern != "dictionary-handle-array") {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: "handle-element dictionary arrays require an explicit dictionary-handle-array policy row"
                                .to_owned(),
                        });
                    }
                    let api = policy
                        .interfaces
                        .iter()
                        .find(|interface| *interface == name)
                        .ok_or_else(|| ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "mirror handle `{expected_handle}` has no selected public wrapper"
                            ),
                        })?;
                    return Ok((
                        format!("{api}[]"),
                        DescriptorFieldConversion::HandleArray {
                            boundary_name: expected_handle,
                            api_name: api.clone(),
                            raw_field: raw_field_for_api(api, policy),
                        },
                    ));
                }
            }
        }
        IdlType::Record { key, value } => {
            let Some(row) = deviation.filter(|row| row.pattern == "dictionary-record-entries")
            else {
                return Err(unclaimed_dictionary_field(member, pattern, mirror_field));
            };
            let value_name = match value.as_ref() {
                IdlType::Named {
                    name,
                    nullable: false,
                } => name.as_str(),
                _ => "",
            };
            if key != "USVString" || value_name != "GPUPipelineConstantValue" {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "dictionary-record-entries requires record<USVString, GPUPipelineConstantValue>, found record<{key}, {value_name}>"
                    ),
                });
            }
            let api_name = row.record_entry_api.as_deref().unwrap_or_default();
            let boundary_name = row.record_entry_boundary.as_deref().unwrap_or_default();
            if mirror_type != format!("{boundary_name}[]") || mirror_nullable {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "record entry array joins `{boundary_name}[]`, but the mirror field declares `{}`",
                        mirror_field.ty
                    ),
                });
            }
            let fields = mirror
                .classes
                .get(boundary_name)
                .ok_or_else(|| unknown(&format!("mirror.{boundary_name}")))?;
            if fields
                != &[
                    MirrorField {
                        name: "key".to_owned(),
                        ty: "string".to_owned(),
                    },
                    MirrorField {
                        name: "value".to_owned(),
                        ty: "f64".to_owned(),
                    },
                ]
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{boundary_name}"),
                    message:
                        "record entry aggregate must declare exactly key: string and value: f64"
                            .to_owned(),
                });
            }
            return Ok((
                format!("{api_name}[]"),
                DescriptorFieldConversion::RecordEntries {
                    api_name: api_name.to_owned(),
                    boundary_name: boundary_name.to_owned(),
                },
            ));
        }
        _ => {}
    }
    // Nothing above claimed the field. Direct emission is the last resort, and it covers only a
    // non-null scalar, boolean, or string. Every other shape needs a policy row.
    let direct_pattern = matches!(
        pattern,
        "dictionary-field"
            | "dictionary-required"
            | "dictionary-default"
            | "dictionary-boundary-default"
    );
    let direct_type = api_type_from_mirror(mirror, mirror_type)?;
    let direct_scalar = matches!(
        direct_type.as_str(),
        "boolean"
            | "string"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "f32"
            | "f64"
    );
    if direct_pattern && direct_scalar && !mirror_nullable {
        return Ok((direct_type, DescriptorFieldConversion::Direct));
    }
    Err(unclaimed_dictionary_field(member, pattern, mirror_field))
}

/// Rewrites a `<boundary enum>.<constant>` policy value as the public string member.
///
/// A value in any other form passes through unchanged.
fn cenum_boundary_value(value: &str, enums: &[EnumPlan]) -> String {
    let Some((boundary_name, member_name)) = value.split_once('.') else {
        return value.to_owned();
    };
    enums
        .iter()
        .find(|enum_plan| enum_plan.mirror_name == boundary_name)
        .and_then(|enum_plan| {
            enum_plan
                .members
                .iter()
                .chain(&enum_plan.exclusions)
                .find(|member| member.mirror_name == member_name)
        })
        .map_or_else(
            || value.to_owned(),
            |member| format!("{:?}", member.idl_name),
        )
}

/// Reports whether one descriptor plan answers to this IDL type name, alias names included.
fn descriptor_matches_idl_type(descriptor: &DescriptorPlan, name: &str) -> bool {
    descriptor.idl_type == name
        || descriptor.idl_name == name
        || descriptor.idl_aliases.iter().any(|alias| alias == name)
}

/// Builds the error for a dictionary field that its pattern gives no conversion plan.
fn unclaimed_dictionary_field(
    member: &IdlMember,
    pattern: &str,
    mirror_field: &MirrorField,
) -> ApiPolicyError {
    ApiPolicyError::Invalid {
        entry: member.key(),
        message: format!(
            "pattern `{pattern}` has no public dictionary conversion plan for mirror type `{}`; direct emission is restricted to non-null scalar, boolean, and string fields",
            mirror_field.ty
        ),
    }
}

/// Builds one namespace plan per selected IDL namespace.
///
/// subscript has no user-defined namespace, so each namespace becomes a class of `static readonly` constants.
/// The value type comes from the mirror alias that the `[[namespace_mappings]]` row names.
fn build_namespaces(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
) -> Result<Vec<NamespacePlan>, ApiPolicyError> {
    for row in &policy.namespace_mappings {
        if !policy.namespaces.contains(&row.namespace) {
            return Err(unknown(&format!("{}.namespace_mapping", row.namespace)));
        }
        if !mirror.aliases.contains_key(&row.boundary) {
            return Err(unknown(&format!("mirror.{}", row.boundary)));
        }
    }
    let mut plans = Vec::new();
    for name in &policy.namespaces {
        let alias = policy
            .namespace_mappings
            .iter()
            .find(|row| row.namespace == *name)
            .map_or_else(
                || format!("SubscriptTypegpu{}", name.trim_start_matches("GPU")),
                |row| row.boundary.clone(),
            );
        let value_type = mirror
            .aliases
            .get(&alias)
            .ok_or_else(|| unknown(&format!("mirror.{alias}")))?
            .clone();
        let mut constants = Vec::new();
        for member in ordered.get(name).ok_or_else(|| unknown(name))? {
            let classified_member = classified
                .get(&member.key())
                .ok_or_else(|| unknown(&member.key()))?;
            if matches!(classified_member.classification, Classification::Exclude) {
                continue;
            }
            let IdlMemberKind::NamespaceConstant { value } = member.kind else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "selected namespace contains a non-constant member".to_owned(),
                });
            };
            constants.push((member.name.clone(), value));
        }
        plans.push(NamespacePlan {
            name: name.clone(),
            value_type: api_type_from_mirror(mirror, &value_type)?,
            constants,
        });
    }
    Ok(plans)
}

/// The `SUBSCRIPT_TYPEGPU_<ENUM>_` prefix that every constant of one mirror enum carries.
fn facade_enum_prefix(mirror_name: &str) -> String {
    let suffix = mirror_name
        .strip_prefix("SubscriptTypegpu")
        .unwrap_or(mirror_name);
    format!(
        "SUBSCRIPT_TYPEGPU_{}_",
        naming::snake(suffix).to_ascii_uppercase()
    )
}

/// The mirror constant name of one enum member, from the enum name and the member name.
fn facade_enum_member(mirror_name: &str, member: &str) -> String {
    format!(
        "{}{}",
        facade_enum_prefix(mirror_name),
        naming::snake(member).to_ascii_uppercase()
    )
}

/// Builds one enum plan per selected IDL enum, joined to its mirror constant set.
///
/// Each IDL member maps to a mirror constant through an `[[enum_mappings]]` row, through the
/// derived spelling, or through a unique normalized match. A mirror constant with no IDL member
/// needs an `[[enum_exclusions]]` row, which becomes a boundary-only alias member. The join is
/// total in both directions, so no constant and no member stays unaccounted.
fn build_enums(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
) -> Result<Vec<EnumPlan>, ApiPolicyError> {
    let mut plans = Vec::new();
    let mut consumed_mappings = BTreeSet::new();
    let mut consumed_exclusions = BTreeSet::new();
    for name in &policy.enums {
        let mirror_name = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
        let mirror_enum = mirror
            .enums
            .get(&mirror_name)
            .ok_or_else(|| unknown(&format!("mirror.{mirror_name}")))?;
        let mut members = Vec::new();
        let mut exclusions = Vec::new();
        for member in ordered.get(name).ok_or_else(|| unknown(name))? {
            let classification = classified
                .get(&member.key())
                .ok_or_else(|| unknown(&member.key()))?;
            if !matches!(
                classification.classification,
                Classification::Generate(ref pattern) if pattern == "enum-value"
            ) {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message:
                        "selected Q32 enums require every member to use the enum-value pattern"
                            .to_owned(),
                });
            }
            let mapping = policy
                .enum_mappings
                .iter()
                .find(|row| row.enum_name == *name && row.member == member.name);
            let derived = facade_enum_member(&mirror_name, &member.name);
            let mirror_member = if let Some(row) = mapping {
                row.mirror.clone()
            } else if mirror_enum.members.contains_key(&derived) {
                derived
            } else {
                // Neither a mapping row nor the derived spelling matched. The IDL spelling and
                // the constant spelling can differ only in case and punctuation, so a unique
                // normalized match resolves the member.
                let normalized_idl = normalize_enum_spelling(&member.name);
                let candidates = mirror_enum
                    .members
                    .keys()
                    .filter(|constant| {
                        constant
                            .strip_prefix(&facade_enum_prefix(&mirror_name))
                            .is_some_and(|suffix| normalize_enum_spelling(suffix) == normalized_idl)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                match candidates.as_slice() {
                    [only] => only.clone(),
                    _ => derived,
                }
            };
            if let Some(row) = mapping {
                consumed_mappings.insert(format!("{}.{}", row.enum_name, row.member));
            }
            let wire_value = *mirror_enum.members.get(&mirror_member).ok_or_else(|| {
                ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "mirror enum `{mirror_name}` has no constant `{mirror_member}`"
                    ),
                }
            })?;
            members.push(EnumMemberPlan {
                idl_name: member.name.clone(),
                wire_value,
                mirror_name: mirror_member,
            });
        }
        for exclusion in policy
            .enum_exclusions
            .iter()
            .filter(|row| row.enum_name == *name)
        {
            let wire_value = *mirror_enum
                .members
                .get(&exclusion.mirror)
                .ok_or_else(|| unknown(&format!("mirror.{}.{}", mirror_name, exclusion.mirror)))?;
            if let Some(mapped) = members
                .iter()
                .find(|member| member.mirror_name == exclusion.mirror)
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{}.{}", name, exclusion.mirror),
                    message: format!(
                        "enum exclusion names mirror constant already mapped from IDL member `{}.{}`",
                        name, mapped.idl_name
                    ),
                });
            }
            let suffix = exclusion
                .mirror
                .strip_prefix(&facade_enum_prefix(&mirror_name))
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("{}.{}", name, exclusion.mirror),
                    message: "enum exclusion does not use the selected mirror enum prefix"
                        .to_owned(),
                })?;
            let idl_name = cenum_boundary_member_name(suffix);
            if let Some(mapped) = members.iter().find(|member| member.idl_name == idl_name) {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{}.{}", name, exclusion.mirror),
                    message: format!(
                        "boundary-only alias member collides with IDL member `{}.{}`",
                        name, mapped.idl_name
                    ),
                });
            }
            exclusions.push(EnumMemberPlan {
                idl_name,
                wire_value,
                mirror_name: exclusion.mirror.clone(),
            });
            consumed_exclusions.insert(format!("{}.{}", name, exclusion.mirror));
        }
        if let Some(extra) = mirror_enum.members.keys().find(|constant| {
            !members
                .iter()
                .any(|member| member.mirror_name.as_str() == constant.as_str())
                && !policy
                    .enum_exclusions
                    .iter()
                    .any(|row| row.enum_name == *name && row.mirror.as_str() == constant.as_str())
        }) {
            return Err(ApiPolicyError::Invalid {
                entry: format!("mirror.{mirror_name}.{extra}"),
                message: format!(
                    "mirror enum constant has no member in selected IDL enum `{name}`"
                ),
            });
        }
        plans.push(EnumPlan {
            name: name.clone(),
            mirror_name,
            members,
            exclusions,
        });
    }
    if let Some(row) = policy
        .enum_mappings
        .iter()
        .find(|row| !consumed_mappings.contains(&format!("{}.{}", row.enum_name, row.member)))
    {
        return Err(unknown(&format!("{}.{}", row.enum_name, row.member)));
    }
    if let Some(row) = policy
        .enum_exclusions
        .iter()
        .find(|row| !consumed_exclusions.contains(&format!("{}.{}", row.enum_name, row.mirror)))
    {
        let mirror_name = format!(
            "SubscriptTypegpu{}",
            row.enum_name.trim_start_matches("GPU")
        );
        let mirror_enum = mirror
            .enums
            .get(&mirror_name)
            .ok_or_else(|| unknown(&format!("mirror.{mirror_name}")))?;
        if !mirror_enum.members.contains_key(&row.mirror) {
            return Err(unknown(&format!("mirror.{}.{}", mirror_name, row.mirror)));
        }
        return Err(ApiPolicyError::Dead {
            entry: format!("{}.{}", row.enum_name, row.mirror),
        });
    }
    Ok(plans)
}

/// Reduces a name to lowercase alphanumerics, for the fallback enum match.
///
/// The IDL spells a member `rgba8unorm-srgb` where the facade constant spells it
/// `RGBA8_UNORM_SRGB`. The reduction makes the two comparable.
fn normalize_enum_spelling(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The public string member name of a boundary-only enum constant.
///
/// An all-uppercase suffix lowercases, and its underscores become hyphens. A mixed-case suffix
/// gains a hyphen before each uppercase letter.
fn cenum_boundary_member_name(value: &str) -> String {
    if !value
        .chars()
        .any(|character| character.is_ascii_lowercase())
    {
        return value.to_ascii_lowercase().replace('_', "-");
    }
    let mut out = String::new();
    for (index, character) in value.chars().enumerate() {
        if character == '_' {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            if index > 0 && character.is_ascii_uppercase() && !out.ends_with('-') {
                out.push('-');
            }
            out.push(character.to_ascii_lowercase());
        }
    }
    out
}

/// Checks each `[[flattened_interfaces]]` row against the IDL and the result-record plans.
///
/// A flattened error subclass must target a selected result record, must name that target as
/// its IDL parent, and must declare its constructor alone. That constructor must carry an
/// exclusion row, because the subclass itself never reaches the emitted source.
fn validate_flattened_interfaces(
    policy: &ApiSection,
    flattened: &BTreeMap<String, Vec<IdlMember>>,
) -> Result<(), ApiPolicyError> {
    for row in &policy.flattened_interfaces {
        if !policy
            .result_records
            .iter()
            .any(|record| record.interface == row.target)
        {
            return Err(ApiPolicyError::Invalid {
                entry: row.interface.clone(),
                message: format!(
                    "flattened interface target `{}` is not a selected result record",
                    row.target
                ),
            });
        }
        let parent = policy
            .interface_parents
            .iter()
            .find(|parent| parent.interface == row.interface)
            .ok_or_else(|| unknown(&format!("{}.parent", row.interface)))?;
        if parent.parent != row.target {
            return Err(ApiPolicyError::Invalid {
                entry: row.interface.clone(),
                message: format!(
                    "flattened interface target `{}` does not match its IDL parent `{}`",
                    row.target, parent.parent
                ),
            });
        }
        let members = flattened
            .get(&row.interface)
            .ok_or_else(|| unknown(&row.interface))?;
        if members.len() != 1
            || members.first().is_none_or(|member| {
                member.name != "@constructor" || !matches!(member.kind, IdlMemberKind::Special)
            })
        {
            return Err(ApiPolicyError::Invalid {
                entry: row.interface.clone(),
                message: "flattened error subclasses must contain exactly their IDL constructor"
                    .to_owned(),
            });
        }
        let member = members.first().ok_or_else(|| {
            internal(
                "api::validate_flattened_interfaces",
                "missing validated constructor",
            )
        })?;
        if !policy
            .exclude
            .iter()
            .any(|exclude| exclude.member == member.key())
        {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "a flattened error-subclass constructor must be excluded".to_owned(),
            });
        }
    }
    Ok(())
}

/// Builds one result-record class plan per `[[api.result_records]]` row.
///
/// The mirror boundary class fixes the field order, which is also the constructor order and the
/// seed order. A synthetic field adds an enum that the mirror carries and the IDL does not.
/// A policy can map unknown constants to a public enum member. Excluded constants lower to
/// `null`. The selected IDL attributes and the synthetic field must cover the public fields.
/// Extension accounting applies only to synthetic enums with a fallback or an extension row.
fn build_result_records(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
    enums: &[EnumPlan],
) -> Result<Vec<ResultRecordPlan>, ApiPolicyError> {
    let mut records = Vec::new();
    for row in &policy.result_records {
        let boundary_fields = mirror
            .classes
            .get(&row.boundary)
            .ok_or_else(|| unknown(&format!("mirror.{}", row.boundary)))?;
        let members = ordered
            .get(&row.interface)
            .ok_or_else(|| unknown(&row.interface))?;
        let mut boundary_exclusions = BTreeSet::new();
        for exclusion in &row.boundary_field_exclusions {
            if !boundary_exclusions.insert(exclusion.as_str()) {
                return Err(ApiPolicyError::Duplicate {
                    entry: format!("{}.boundary_field_exclusions.{exclusion}", row.interface),
                });
            }
            if !boundary_fields.iter().any(|field| field.name == *exclusion) {
                return Err(unknown(&format!("mirror.{}.{}", row.boundary, exclusion)));
            }
            if let Some(member) = members.iter().find(|member| member.name == *exclusion) {
                let classification = classified
                    .get(&member.key())
                    .ok_or_else(|| unknown(&member.key()))?;
                if !matches!(classification.classification, Classification::Exclude) {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.boundary_field_exclusions.{exclusion}", row.interface),
                        message: "boundary-field exclusion names a selected IDL result attribute"
                            .to_owned(),
                    });
                }
            }
        }
        let synthetic = match (
            row.synthetic_field.as_deref(),
            row.synthetic_enum.as_deref(),
            row.synthetic_boundary_enum.as_deref(),
        ) {
            (None, None, None) => {
                if !row.synthetic_enum_mappings.is_empty()
                    || !row.synthetic_enum_exclusions.is_empty()
                    || row.synthetic_enum_fallback.is_some()
                {
                    return Err(ApiPolicyError::Invalid {
                        entry: row.interface.clone(),
                        message: "synthetic enum mappings require all synthetic field controls"
                            .to_owned(),
                    });
                }
                None
            }
            (Some(field), Some(name), Some(boundary_name)) => {
                let mirror_enum = mirror
                    .enums
                    .get(boundary_name)
                    .ok_or_else(|| unknown(&format!("mirror.{boundary_name}")))?;
                let mut public_members = BTreeSet::new();
                let mut mirror_members = BTreeSet::new();
                let mut members = Vec::new();
                for mapping in &row.synthetic_enum_mappings {
                    let (public, mirror_member) =
                        mapping
                            .split_once('=')
                            .ok_or_else(|| ApiPolicyError::Invalid {
                                entry: format!("{}.synthetic_enum_mappings", row.interface),
                                message: format!("malformed synthetic enum mapping `{mapping}`"),
                            })?;
                    if public.is_empty() || mirror_member.is_empty() {
                        return Err(ApiPolicyError::Invalid {
                            entry: format!("{}.synthetic_enum_mappings", row.interface),
                            message: format!("malformed synthetic enum mapping `{mapping}`"),
                        });
                    }
                    if !public_members.insert(public) || !mirror_members.insert(mirror_member) {
                        return Err(ApiPolicyError::Duplicate {
                            entry: format!("{}.synthetic_enum.{mapping}", row.interface),
                        });
                    }
                    if !mirror_enum.members.contains_key(mirror_member) {
                        return Err(unknown(&format!("mirror.{boundary_name}.{mirror_member}")));
                    }
                    members.push(EnumMemberPlan {
                        idl_name: public.to_owned(),
                        mirror_name: mirror_member.to_owned(),
                        wire_value: *mirror_enum.members.get(mirror_member).ok_or_else(|| {
                            unknown(&format!("mirror.{boundary_name}.{mirror_member}"))
                        })?,
                    });
                }
                let mut exclusions = BTreeSet::new();
                for exclusion in &row.synthetic_enum_exclusions {
                    if !exclusions.insert(exclusion.as_str()) {
                        return Err(ApiPolicyError::Duplicate {
                            entry: format!("{}.synthetic_enum.{exclusion}", row.interface),
                        });
                    }
                    if mirror_members.contains(exclusion.as_str()) {
                        return Err(ApiPolicyError::Invalid {
                            entry: format!("{}.synthetic_enum.{exclusion}", row.interface),
                            message: "synthetic enum exclusion names an already-mapped constant"
                                .to_owned(),
                        });
                    }
                    if !mirror_enum.members.contains_key(exclusion) {
                        return Err(unknown(&format!("mirror.{boundary_name}.{exclusion}")));
                    }
                }
                if let Some(unaccounted) = mirror_enum.members.keys().find(|constant| {
                    !mirror_members.contains(constant.as_str())
                        && !exclusions.contains(constant.as_str())
                }) {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("mirror.{boundary_name}.{unaccounted}"),
                        message: format!(
                            "mirror enum constant is unaccounted by synthetic result enum `{name}`"
                        ),
                    });
                }
                if let Some(fallback) = &row.synthetic_enum_fallback {
                    if !public_members.contains(fallback.as_str()) || row.nullable {
                        return Err(ApiPolicyError::Invalid {
                            entry: format!("{}.synthetic_enum_fallback", row.interface),
                            message: "synthetic enum fallback requires a mapped public member and a non-nullable result".to_owned(),
                        });
                    }
                }
                let boundary_field = boundary_fields
                    .iter()
                    .find(|candidate| candidate.name == field)
                    .ok_or_else(|| ApiPolicyError::Invalid {
                        entry: format!("{}.{}", row.interface, field),
                        message: format!(
                            "synthetic result field has no mirror field in `{}`",
                            row.boundary
                        ),
                    })?;
                if boundary_field.ty != boundary_name {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.{}", row.interface, field),
                        message: format!(
                            "synthetic result field mirror type is `{}`, expected `{boundary_name}`",
                            boundary_field.ty
                        ),
                    });
                }
                Some((
                    field.to_owned(),
                    SyntheticEnumPlan {
                        name: name.to_owned(),
                        mirror_name: boundary_name.to_owned(),
                        members,
                        exclusions: row.synthetic_enum_exclusions.clone(),
                        fallback: row.synthetic_enum_fallback.clone(),
                    },
                ))
            }
            _ => {
                return Err(ApiPolicyError::Invalid {
                    entry: row.interface.clone(),
                    message:
                        "synthetic field, public enum, and boundary enum must be stated together"
                            .to_owned(),
                })
            }
        };
        if row.nullable == row.synthetic_enum_exclusions.is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: row.interface.clone(),
                message: "result-record nullable must exactly match its null-producing synthetic enum exclusions"
                    .to_owned(),
            });
        }
        let mut extensions = BTreeSet::new();
        if let Some((field, plan)) = &synthetic {
            if plan.fallback.is_some() || !row.extensions.is_empty() {
                extensions.insert(format!("{}.{field}", row.interface));
                extensions.insert(plan.name.clone());
            }
        }
        let mut seen = BTreeSet::new();
        for extension in &row.extensions {
            if !seen.insert(&extension.name) {
                return Err(ApiPolicyError::Duplicate {
                    entry: extension.name.clone(),
                });
            }
            if !extensions.remove(&extension.name) {
                return Err(unknown(&extension.name));
            }
        }
        if let Some(construct) = extensions.into_iter().next() {
            return Err(ApiPolicyError::Unpoliced { construct });
        }

        let mut fields = Vec::new();
        let mut seed_values = Vec::new();
        for boundary_field in boundary_fields {
            if boundary_exclusions.contains(boundary_field.name.as_str()) {
                seed_values.push(result_record_boundary_seed(mirror, boundary_field)?);
                continue;
            }
            if let Some((synthetic_field, synthetic_enum)) = &synthetic {
                if boundary_field.name == *synthetic_field {
                    fields.push(ResultRecordFieldPlan {
                        name: synthetic_field.clone(),
                        ty: synthetic_enum.name.clone(),
                        conversion: ResultRecordFieldConversion::SyntheticEnum,
                    });
                    let seed = row
                        .synthetic_enum_exclusions
                        .first()
                        .map(String::as_str)
                        .or_else(|| {
                            synthetic_enum
                                .members
                                .first()
                                .map(|member| member.mirror_name.as_str())
                        })
                        .ok_or_else(|| ApiPolicyError::Invalid {
                            entry: row.interface.clone(),
                            message: "synthetic result enum has no seed constant".to_owned(),
                        })?;
                    seed_values.push(format!("{}.{seed}", synthetic_enum.mirror_name));
                    continue;
                }
            }
            let member = members
                .iter()
                .find(|member| member.name == boundary_field.name)
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("mirror.{}.{}", row.boundary, boundary_field.name),
                    message: format!(
                        "result record field has no selected IDL attribute on `{}`",
                        row.interface
                    ),
                })?;
            let classification = classified
                .get(&member.key())
                .ok_or_else(|| unknown(&member.key()))?;
            let pattern = match &classification.classification {
                Classification::Generate(pattern) => Some(pattern.as_str()),
                Classification::Deviation(row) => Some(row.pattern.as_str()),
                Classification::Exclude => None,
            };
            if pattern != Some("result-record-field") {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "result-record attributes require the result-record-field pattern"
                        .to_owned(),
                });
            }
            let IdlMemberKind::Attribute { ty } = &member.kind else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "result-record-field requires a read-only IDL attribute".to_owned(),
                });
            };
            let (public_type, conversion) = match ty {
                IdlType::String if boundary_field.ty == "string" => {
                    seed_values.push("\"\"".to_owned());
                    ("string".to_owned(), ResultRecordFieldConversion::Direct)
                }
                IdlType::Named {
                    name,
                    nullable: false,
                } => {
                    let enum_plan =
                        enums
                            .iter()
                            .find(|plan| plan.name == *name)
                            .ok_or_else(|| ApiPolicyError::Invalid {
                                entry: member.key(),
                                message: format!(
                                    "result-record named field `{name}` is not a selected Q32 enum"
                                ),
                            })?;
                    if boundary_field.ty != enum_plan.mirror_name {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "IDL enum `{name}` joins `{}`, but result record field is `{}`",
                                enum_plan.mirror_name, boundary_field.ty
                            ),
                        });
                    }
                    let seed =
                        enum_plan
                            .members
                            .first()
                            .ok_or_else(|| ApiPolicyError::Invalid {
                                entry: member.key(),
                                message: "result-record enum has no public members".to_owned(),
                            })?;
                    seed_values.push(format!("{:?}", seed.idl_name));
                    (name.clone(), ResultRecordFieldConversion::Enum)
                }
                IdlType::Scalar(scalar) => {
                    if boundary_field.ty != *scalar {
                        return Err(ApiPolicyError::Invalid {
                            entry: member.key(),
                            message: format!(
                                "IDL result scalar `{scalar}` does not match mirror field `{}`",
                                boundary_field.ty
                            ),
                        });
                    }
                    seed_values.push("0".to_owned());
                    (scalar.clone(), ResultRecordFieldConversion::Direct)
                }
                IdlType::Boolean if boundary_field.ty == "boolean" => {
                    seed_values.push("false".to_owned());
                    ("boolean".to_owned(), ResultRecordFieldConversion::Direct)
                }
                _ => {
                    return Err(ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: format!(
                            "unsupported result-record field join from IDL `{ty:?}` to mirror `{}`",
                            boundary_field.ty
                        ),
                    })
                }
            };
            fields.push(ResultRecordFieldPlan {
                name: member.name.clone(),
                ty: public_type,
                conversion,
            });
        }
        let selected_members = members
            .iter()
            .filter(|member| {
                classified.get(&member.key()).is_some_and(|classification| {
                    !matches!(classification.classification, Classification::Exclude)
                })
            })
            .count();
        if fields.len() != selected_members + usize::from(synthetic.is_some()) {
            return Err(ApiPolicyError::Invalid {
                entry: row.interface.clone(),
                message: "selected result-record attributes do not exactly cover mirror fields"
                    .to_owned(),
            });
        }
        records.push(ResultRecordPlan {
            name: row.interface.clone(),
            boundary_name: row.boundary.clone(),
            fields,
            synthetic_enum: synthetic.map(|(_, plan)| plan),
            nullable: row.nullable,
            seed_values,
        });
    }
    Ok(records)
}

/// The seed literal for one boundary field that no public field reads.
///
/// A script constructs the record before the fill call, so every boundary field needs a value.
/// An enum field seeds with its lowest constant, ordered by value and then by name.
fn result_record_boundary_seed(
    mirror: &MirrorModel,
    field: &crate::api_model::MirrorField,
) -> Result<String, ApiPolicyError> {
    match field.ty.as_str() {
        "string" => Ok("\"\"".to_owned()),
        "boolean" => Ok("false".to_owned()),
        "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "i64" | "u64" | "f32" | "f64" => {
            Ok("0".to_owned())
        }
        ty => {
            let enum_shape = mirror
                .enums
                .get(ty)
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("mirror.seed.{}", field.name),
                    message: format!(
                        "excluded result-record boundary field has unsupported type `{ty}`"
                    ),
                })?;
            let (member, _) = enum_shape
                .members
                .iter()
                .min_by(|(left_name, left_value), (right_name, right_value)| {
                    left_value
                        .cmp(right_value)
                        .then_with(|| left_name.cmp(right_name))
                })
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("mirror.seed.{}", field.name),
                    message: format!("excluded result-record boundary enum `{ty}` has no members"),
                })?;
            Ok(format!("{ty}.{member}"))
        }
    }
}

fn validate_handle(mirror: &MirrorModel, boundary: &str) -> Result<(), ApiPolicyError> {
    let handle = format!("SubscriptTypegpu{boundary}");
    if !mirror.handles.contains(&handle) {
        return Err(unknown(&format!("mirror.{handle}")));
    }
    let release = format!("subscript_typegpu_{}_release", naming::snake(boundary));
    if !mirror.functions.contains_key(&release) {
        return Err(unknown(&format!("mirror.{release}")));
    }
    let null_export = format!("subscript_typegpu_{}_null", naming::snake(boundary));
    let null = mirror
        .functions
        .get(&null_export)
        .ok_or_else(|| unknown(&format!("mirror.{null_export}")))?;
    validate_parameter_types(null, &[])?;
    if null.return_type != handle {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{null_export}"),
            message: format!(
                "null export returns `{}`, expected `{handle}`",
                null.return_type
            ),
        });
    }
    Ok(())
}

/// Builds one class plan per selected IDL interface.
///
/// The boundary name comes from the interface name, except for the singleton, which the policy
/// names. Each classified member contributes one method, and a typed f32 deviation adds its
/// synthetic method beside the anchor member (S3).
fn build_interfaces(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ordered: &BTreeMap<String, Vec<IdlMember>>,
    classified: &BTreeMap<String, ClassifiedMember>,
    descriptors: &[DescriptorPlan],
    enums: &[EnumPlan],
    result_records: &[ResultRecordPlan],
) -> Result<Vec<InterfacePlan>, ApiPolicyError> {
    let mut plans = Vec::new();
    for interface in &policy.interfaces {
        let boundary = if interface == &policy.singleton_interface {
            policy.singleton_boundary.clone()
        } else {
            interface
                .strip_prefix("GPU")
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: interface.clone(),
                    message: "API wrapper names must have the GPU prefix".to_owned(),
                })?
                .to_owned()
        };
        validate_handle(mirror, &boundary)?;
        let mut methods = Vec::new();
        for member in ordered.get(interface).ok_or_else(|| unknown(interface))? {
            let member_key = member.key();
            let classified_member = classified
                .get(&member_key)
                .ok_or_else(|| unknown(&member_key))?;
            match &classified_member.classification {
                Classification::Exclude => {}
                Classification::Generate(pattern) => methods.push(build_method(
                    mirror,
                    policy,
                    &boundary,
                    member,
                    pattern,
                    None,
                    descriptors,
                    enums,
                    result_records,
                )?),
                Classification::Deviation(row) => methods.push(build_method(
                    mirror,
                    policy,
                    &boundary,
                    member,
                    &row.pattern,
                    Some(row),
                    descriptors,
                    enums,
                    result_records,
                )?),
            }
            for row in policy
                .deviations
                .iter()
                .filter(|row| synthetic_anchor(row) == Some(member_key.as_str()))
            {
                let method = if row.pattern == "tiled-discovery" {
                    build_tiled_method(mirror, row)?
                } else {
                    build_synthetic_typed_method(mirror, row, &boundary)?
                };
                methods.push(method);
            }
        }
        let borrowed_constructor = match interface.as_str() {
            "GPUDevice" => Some(GPU_DEVICE_CONSTRUCTOR),
            "GPUAdapter" => Some(GPU_ADAPTER_CONSTRUCTOR),
            _ => None,
        };
        plans.push(InterfacePlan {
            name: interface.clone(),
            raw_field: lower_first(&boundary),
            boundary,
            methods,
            needs_instance: false,
            supports_borrow: borrowed_constructor.is_some_and(|constructor| {
                policy
                    .deviations
                    .iter()
                    .any(|row| row.member == constructor)
            }),
        });
    }
    Ok(plans)
}

/// Joins each vendor member to its L16 mirror signature.
fn build_tiled_method(
    mirror: &MirrorModel,
    row: &ApiDeviationRow,
) -> Result<MethodPlan, ApiPolicyError> {
    let query = TiledQuery::ALL
        .into_iter()
        .find(|q| q.member() == row.member)
        .ok_or_else(|| unknown(&row.member))?;
    let name = query.export();
    let function = mirror
        .functions
        .get(name)
        .ok_or_else(|| unknown(&format!("mirror.{name}")))?;
    let params: &[&str] = match query {
        TiledQuery::Available => &[],
        TiledQuery::AdapterFeature => &["SubscriptTypegpuAdapter"],
        TiledQuery::DeviceFeature => &["SubscriptTypegpuDevice"],
        TiledQuery::Capabilities => &[
            "SubscriptTypegpuAdapter",
            "SubscriptTypegpuTiledCapabilities | null",
        ],
    };
    if function.return_type != "i32"
        || !function
            .params
            .iter()
            .map(|p| p.ty.as_str())
            .eq(params.iter().copied())
    {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{name}"),
            message: "unexpected tiled discovery signature".into(),
        });
    }
    if query == TiledQuery::Capabilities {
        let record = "SubscriptTypegpuTiledCapabilities";
        let fields = mirror.classes.get(record).ok_or_else(|| unknown(record))?;
        if !fields
            .iter()
            .map(|f| (f.name.as_str(), f.ty.as_str()))
            .eq(tiled::FIELDS.map(|name| (name, "u32")))
        {
            return Err(ApiPolicyError::Invalid {
                entry: record.into(),
                message: "expected the four L16 capability fields".into(),
            });
        }
    }
    Ok(MethodPlan::Tiled(query))
}

/// Builds the method plan of one typed f32 deviation (S3).
///
/// The two members are fixed, and each one pins its mirror export's parameter types and its
/// result. A row on any other receiver is an invalid row.
fn build_synthetic_typed_method(
    mirror: &MirrorModel,
    row: &ApiDeviationRow,
    boundary: &str,
) -> Result<MethodPlan, ApiPolicyError> {
    match (row.member.as_str(), row.pattern.as_str(), boundary) {
        (GPU_QUEUE_WRITE_BUFFER_F32, TYPED_WRITE_F32_PATTERN, "Queue") => {
            let function = "subscript_typegpu_queue_write_buffer_f32";
            let declaration = mirror
                .functions
                .get(function)
                .ok_or_else(|| unknown(&format!("mirror.{function}")))?;
            validate_parameter_types(
                declaration,
                &[
                    "SubscriptTypegpuQueue".to_owned(),
                    "SubscriptTypegpuBuffer".to_owned(),
                    "u64".to_owned(),
                    "f32[]".to_owned(),
                ],
            )?;
            if declaration.return_type != "void" {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{function}"),
                    message: "typed queue write must return void".to_owned(),
                });
            }
            Ok(MethodPlan::TypedWriteF32 {
                function: function.to_owned(),
            })
        }
        (GPU_BUFFER_READ_MAPPED_RANGE_F32, TYPED_READ_F32_PATTERN, "Buffer") => {
            let function = "subscript_typegpu_buffer_read_mapped_range_f32";
            let declaration = mirror
                .functions
                .get(function)
                .ok_or_else(|| unknown(&format!("mirror.{function}")))?;
            validate_parameter_types(
                declaration,
                &[
                    "SubscriptTypegpuBuffer".to_owned(),
                    "u64".to_owned(),
                    "f32[]".to_owned(),
                ],
            )?;
            if declaration.return_type != "i32" {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{function}"),
                    message: "typed mapped read must return i32 status".to_owned(),
                });
            }
            Ok(MethodPlan::TypedReadF32 {
                function: function.to_owned(),
            })
        }
        _ => Err(ApiPolicyError::Invalid {
            entry: row.member.clone(),
            message: format!("typed f32 deviation does not match receiver `GPU{boundary}`"),
        }),
    }
}

/// Builds one method plan from a classified interface member.
///
/// `pattern` selects the builder. A deviation row moves the call to another boundary handle
/// through `boundary_receiver`, and the mirror must declare that handle.
#[allow(clippy::too_many_arguments)]
fn build_method(
    mirror: &MirrorModel,
    policy: &ApiSection,
    boundary: &str,
    member: &IdlMember,
    pattern: &str,
    deviation: Option<&ApiDeviationRow>,
    descriptors: &[DescriptorPlan],
    enums: &[EnumPlan],
    result_records: &[ResultRecordPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let receiver = deviation
        .and_then(|row| row.boundary_receiver.as_deref())
        .unwrap_or(boundary);
    if receiver != boundary {
        let handle = format!("SubscriptTypegpu{receiver}");
        if !mirror.handles.contains(&handle) {
            return Err(unknown(&format!("mirror.{handle}")));
        }
    }
    match pattern {
        "async-request" => build_async_method(
            mirror,
            policy,
            member,
            receiver,
            deviation,
            descriptors,
            enums,
        ),
        "attribute-accessor" => build_attribute_accessor(mirror, policy, member, receiver, enums),
        "operation" => build_operation_method(
            mirror,
            policy,
            member,
            receiver,
            deviation,
            descriptors,
            enums,
        ),
        "write-buffer-range" => build_write_buffer_range(mirror, member),
        "mapped-range" => build_mapped_range_method(mirror, member, receiver),
        "label-method" => build_label_method(mirror, member, receiver),
        "error-scope-pop" => build_error_scope_pop_method(mirror, member, receiver, result_records),
        "device-lost-poll" | "uncaptured-error-drain" => {
            build_record_drain_method(mirror, member, receiver, result_records, pattern)
        }
        "feature-probe" => build_feature_probe_method(mirror, member, receiver, enums),
        "result-record-fill" => {
            build_result_record_fill_method(mirror, member, receiver, result_records)
        }
        _ => Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!("unsupported interface pattern `{pattern}`"),
        }),
    }
}

/// Builds the feature-probe method of one plural IDL attribute.
///
/// The attribute `features` becomes the method `hasFeature` over the `GPUFeatureName` enum. The
/// mirror export must take the receiver and the enum, and must return a boolean.
fn build_feature_probe_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
    enums: &[EnumPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Attribute {
        ty: IdlType::Named {
            name: result_name,
            nullable: false,
        },
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "feature-probe requires a non-null named IDL attribute".to_owned(),
        });
    };
    let expected_result = format!("GPUSupported{}", naming::pascal(&member.name));
    if result_name != &expected_result {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!(
                "feature-probe attribute type is `{result_name}`, expected `{expected_result}`"
            ),
        });
    }
    let singular = member
        .name
        .strip_suffix('s')
        .ok_or_else(|| ApiPolicyError::Invalid {
            entry: member.key(),
            message: "feature-probe attribute name must be plural".to_owned(),
        })?;
    let enum_name = format!("GPU{}Name", naming::pascal(singular));
    let enum_plan = enums
        .iter()
        .find(|enum_plan| enum_plan.name == enum_name)
        .ok_or_else(|| ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!("feature-probe requires the selected `{enum_name}` Q32 enum"),
        })?;
    let method_name = format!("has{}", naming::pascal(singular));
    let function_name = format!(
        "subscript_typegpu_{}_{}",
        naming::snake(receiver),
        naming::snake(&method_name)
    );
    let function = mirror
        .functions
        .get(&function_name)
        .ok_or_else(|| unknown(&format!("mirror.{function_name}")))?;
    validate_parameter_types(
        function,
        &[
            format!("SubscriptTypegpu{receiver}"),
            enum_plan.mirror_name.clone(),
        ],
    )?;
    if function.return_type != "boolean" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{function_name}"),
            message: "feature probe must return boolean".to_owned(),
        });
    }
    Ok(MethodPlan::Operation {
        name: method_name,
        function: function_name,
        params: vec![MethodParamPlan {
            name: "name".to_owned(),
            api_type: enum_name,
            expression: "name".to_owned(),
            default: None,
            helper: None,
        }],
        return_type: "boolean".to_owned(),
        result_class: None,
        call_args: vec!["name".to_owned()],
        default_variant: None,
    })
}

/// Builds a method that reads one record through an out-parameter fill (F11 Rev 1).
///
/// The mirror export takes the receiver and a nullable record. It reports success as a boolean
/// or as the status value 1.
fn build_result_record_fill_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
    result_records: &[ResultRecordPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Attribute {
        ty: IdlType::Named {
            name: result_name,
            nullable: false,
        },
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "result-record-fill requires a non-null named IDL attribute".to_owned(),
        });
    };
    let record = result_records
        .iter()
        .find(|record| record.name == *result_name)
        .ok_or_else(|| ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!("result-record-fill requires the `{result_name}` result-record plan"),
        })?;
    let function_name = format!(
        "subscript_typegpu_{}_get_{}",
        naming::snake(receiver),
        naming::snake(&member.name)
    );
    let function = mirror
        .functions
        .get(&function_name)
        .ok_or_else(|| unknown(&format!("mirror.{function_name}")))?;
    validate_parameter_types(
        function,
        &[
            format!("SubscriptTypegpu{receiver}"),
            format!("{} | null", record.boundary_name),
        ],
    )?;
    let success = match function.return_type.as_str() {
        "boolean" => RecordFillSuccess::Boolean,
        "i32" => RecordFillSuccess::StatusOne,
        other => {
            return Err(ApiPolicyError::Invalid {
                entry: format!("mirror.{function_name}"),
                message: format!(
                    "result-record fill returns `{other}`, expected boolean or i32 status"
                ),
            })
        }
    };
    Ok(MethodPlan::RecordFill {
        name: member.name.clone(),
        function: function_name,
        record: record.boundary_name.clone(),
        result_class: record.name.clone(),
        conversion: format!("from{}", record.boundary_name),
        seed_values: record.seed_values.clone(),
        success,
    })
}

/// Builds the label setter of the IDL `label` attribute.
///
/// The facade exposes no label getter, so the member stays a method and never becomes an
/// accessor (J14).
fn build_label_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
) -> Result<MethodPlan, ApiPolicyError> {
    if !matches!(
        &member.kind,
        IdlMemberKind::Attribute {
            ty: IdlType::String
        }
    ) || member.name != "label"
    {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "label-method requires the IDL DOMString label attribute".to_owned(),
        });
    }
    let function_name = format!("subscript_typegpu_{}_set_label", naming::snake(receiver));
    let function = mirror
        .functions
        .get(&function_name)
        .ok_or_else(|| unknown(&format!("mirror.{function_name}")))?;
    validate_parameter_types(
        function,
        &[format!("SubscriptTypegpu{receiver}"), "string".to_owned()],
    )?;
    if function.return_type != "void" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{function_name}"),
            message: "label setter must return void".to_owned(),
        });
    }
    Ok(MethodPlan::Operation {
        name: "label".to_owned(),
        function: function_name,
        params: vec![MethodParamPlan {
            name: "value".to_owned(),
            api_type: "string".to_owned(),
            expression: "value".to_owned(),
            default: None,
            helper: None,
        }],
        return_type: "void".to_owned(),
        result_class: None,
        call_args: vec!["value".to_owned()],
        default_variant: None,
    })
}

/// Builds the error-scope pop method (G2).
///
/// The operation takes no argument and its promise result is nullable. The begin export returns
/// a future id, and the take export fills the record and returns a boolean. The delivery status
/// and the captured error stay separate axes.
fn build_error_scope_pop_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
    result_records: &[ResultRecordPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Operation {
        return_type,
        arguments,
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "error-scope-pop requires an IDL operation".to_owned(),
        });
    };
    let IdlType::Promise(inner) = return_type else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "error-scope-pop requires a promise result".to_owned(),
        });
    };
    let IdlType::Named {
        name: result_name,
        nullable,
    } = inner.as_ref()
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "error-scope-pop requires a named nullable result".to_owned(),
        });
    };
    if receiver != "Device" || !arguments.is_empty() || !nullable {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "error-scope-pop requires a zero-argument GPUDevice operation with a nullable named result"
                .to_owned(),
        });
    }
    let record = result_records
        .iter()
        .find(|record| record.name == *result_name)
        .ok_or_else(|| ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!("error-scope-pop requires the `{result_name}` result-record plan"),
        })?;
    if record.nullable != *nullable {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!(
                "IDL result nullability does not match the `{result_name}` result-record plan"
            ),
        });
    }
    let begin = format!(
        "subscript_typegpu_{}_{}",
        naming::snake(receiver),
        naming::snake(&member.name)
    );
    let begin_fn = mirror
        .functions
        .get(&begin)
        .ok_or_else(|| unknown(&format!("mirror.{begin}")))?;
    validate_parameter_types(begin_fn, &["SubscriptTypegpuDevice".to_owned()])?;
    if begin_fn.return_type != "SubscriptTypegpuFutureId" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{begin}"),
            message: "error-scope begin must return SubscriptTypegpuFutureId".to_owned(),
        });
    }
    let take = format!("subscript_typegpu_{}_take", naming::snake(&member.name));
    let take_fn = mirror
        .functions
        .get(&take)
        .ok_or_else(|| unknown(&format!("mirror.{take}")))?;
    validate_parameter_types(
        take_fn,
        &[
            "SubscriptTypegpuInstance".to_owned(),
            "SubscriptTypegpuFutureId".to_owned(),
            format!("{} | null", record.boundary_name),
        ],
    )?;
    if take_fn.return_type != "boolean" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{take}"),
            message: "error-scope fill take must return boolean".to_owned(),
        });
    }
    Ok(MethodPlan::ErrorScopePop {
        name: member.name.clone(),
        begin,
        take,
        record: record.boundary_name.clone(),
        result_class: record.name.clone(),
        nullable: *nullable,
        conversion: format!("from{}", record.boundary_name),
        seed_values: record.seed_values.clone(),
    })
}

/// Builds one device-event drain method.
///
/// `device-lost-poll` reads the lost record and pumps first, because the loss arrives through a
/// future callback (G4). `uncaptured-error-drain` reads the next queued record and never pumps
/// (G3). Both return `null` when no record is present.
fn build_record_drain_method(
    mirror: &MirrorModel,
    member: &IdlMember,
    receiver: &str,
    result_records: &[ResultRecordPlan],
    pattern: &str,
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Attribute { ty } = &member.kind else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "fill-record drains require an IDL attribute".to_owned(),
        });
    };
    if receiver != "Device" {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "fill-record drains require a GPUDevice attribute".to_owned(),
        });
    }
    let (method_name, function_name, record, pump) = match pattern {
        "device-lost-poll" => {
            let IdlType::Promise(inner) = ty else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "device-lost-poll requires a promise attribute".to_owned(),
                });
            };
            let IdlType::Named {
                name: result_name,
                nullable: false,
            } = inner.as_ref()
            else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "device-lost-poll requires a non-null named promise result".to_owned(),
                });
            };
            let record = result_records
                .iter()
                .find(|record| record.name == *result_name)
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "fill-record drain requires the `{result_name}` result-record plan"
                    ),
                })?;
            let boundary_suffix = result_name
                .strip_prefix(&format!("GPU{receiver}"))
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "device-lost result `{result_name}` does not derive from receiver `GPU{receiver}`"
                    ),
                })?;
            (
                lower_first(result_name.trim_start_matches("GPU")),
                format!(
                    "subscript_typegpu_{}_{}",
                    naming::snake(receiver),
                    naming::snake(boundary_suffix)
                ),
                record,
                true,
            )
        }
        "uncaptured-error-drain" => {
            if !matches!(
                ty,
                IdlType::Named {
                    name,
                    nullable: false
                } if name == "EventHandler"
            ) {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "uncaptured-error-drain requires an EventHandler attribute".to_owned(),
                });
            }
            let event_name =
                member
                    .name
                    .strip_prefix("on")
                    .ok_or_else(|| ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: "event drains require an IDL on... attribute".to_owned(),
                    })?;
            let mut record_matches = Vec::new();
            for record in result_records {
                let suffix = record.name.trim_start_matches("GPU");
                let lower_suffix = suffix.to_ascii_lowercase();
                if let Some(stem) = event_name.strip_suffix(&lower_suffix) {
                    record_matches.push((record, stem.to_owned(), suffix.to_owned()));
                }
            }
            let [(record, event_stem, result_suffix)] = record_matches.as_slice() else {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: format!(
                        "event name `{event_name}` selects {} result-record plans, expected exactly one",
                        record_matches.len()
                    ),
                });
            };
            let method_name = format!("next{}{}", naming::pascal(event_stem), result_suffix);
            let function_name = format!(
                "subscript_typegpu_{}_{}",
                naming::snake(receiver),
                naming::snake(&method_name)
            );
            (method_name, function_name, *record, false)
        }
        _ => {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!("unsupported fill-record drain pattern `{pattern}`"),
            })
        }
    };
    let function = mirror
        .functions
        .get(&function_name)
        .ok_or_else(|| unknown(&format!("mirror.{function_name}")))?;
    validate_parameter_types(
        function,
        &[
            "SubscriptTypegpuDevice".to_owned(),
            format!("{} | null", record.boundary_name),
        ],
    )?;
    if function.return_type != "boolean" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{function_name}"),
            message: "fill-record drain must return boolean".to_owned(),
        });
    }
    Ok(MethodPlan::RecordDrain {
        name: method_name,
        function: function_name,
        record: record.boundary_name.clone(),
        result_class: record.name.clone(),
        conversion: format!("from{}", record.boundary_name),
        seed_values: record.seed_values.clone(),
        pump,
    })
}

/// Builds one async method plan (F6).
///
/// The begin export takes the instance and then the receiver, unless the receiver is the
/// instance itself. A deviation row drops IDL arguments, renames the begin export, and reshapes
/// the result into a boolean or a nullable wrapper.
fn build_async_method(
    mirror: &MirrorModel,
    policy: &ApiSection,
    member: &IdlMember,
    receiver: &str,
    deviation: Option<&ApiDeviationRow>,
    descriptors: &[DescriptorPlan],
    enums: &[EnumPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Operation {
        return_type,
        arguments,
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "async-request requires an IDL operation".to_owned(),
        });
    };
    let dropped: BTreeSet<&str> = deviation
        .map(|row| row.drop_arguments.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let kept = arguments
        .iter()
        .filter(|argument| !dropped.contains(argument.name.as_str()))
        .collect::<Vec<_>>();
    let begin = deviation
        .and_then(|row| row.begin_function.clone())
        .unwrap_or_else(|| {
            format!(
                "subscript_typegpu_{}_{}",
                naming::snake(receiver),
                naming::snake(&member.name)
            )
        });
    let begin_fn = mirror
        .functions
        .get(&begin)
        .ok_or_else(|| unknown(&format!("mirror.{begin}")))?;
    let receiver_types = if receiver == "Instance" {
        vec!["SubscriptTypegpuInstance".to_owned()]
    } else {
        vec![
            "SubscriptTypegpuInstance".to_owned(),
            format!("SubscriptTypegpu{receiver}"),
        ]
    };
    let receiver_only_types = [format!("SubscriptTypegpu{receiver}")];
    let (mirror_arguments, mut begin_args) = if begin_fn
        .params
        .iter()
        .map(|param| param.ty.as_str())
        .take(receiver_types.len())
        .eq(receiver_types.iter().map(String::as_str))
    {
        let args = if receiver == "Instance" {
            vec!["this.instance".to_owned()]
        } else {
            vec![
                "this.instance".to_owned(),
                format!("this.{}", lower_first(receiver)),
            ]
        };
        (
            begin_fn.params.get(receiver_types.len()..).ok_or_else(|| {
                internal(
                    "api::build_async_method",
                    "missing validated receiver prefix",
                )
            })?,
            args,
        )
    } else if receiver != "Instance"
        && begin_fn
            .params
            .iter()
            .map(|param| param.ty.as_str())
            .take(1)
            .eq(receiver_only_types.iter().map(String::as_str))
    {
        (
            begin_fn.params.get(1..).ok_or_else(|| {
                internal(
                    "api::build_async_method",
                    "missing validated receiver prefix",
                )
            })?,
            vec![format!("this.{}", lower_first(receiver))],
        )
    } else {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{begin}"),
            message: format!(
                "async begin receiver prefix does not match `{receiver}` future protocol"
            ),
        });
    };
    if mirror_arguments.len() != kept.len() {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!(
                "async begin exposes {} arguments but policy keeps {} IDL arguments",
                mirror_arguments.len(),
                kept.len()
            ),
        });
    }
    validate_argument_names(member, &kept, mirror_arguments)?;
    let params = kept
        .iter()
        .zip(mirror_arguments)
        .map(|(argument, parameter)| {
            let base_type = parameter.ty.trim_end_matches(" | null");
            if let Some(plan) = descriptors
                .iter()
                .find(|descriptor| descriptor.boundary_name == base_type)
            {
                let IdlType::Named {
                    name,
                    nullable: false,
                } = &argument.ty
                else {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.argument.{}", member.key(), argument.name),
                        message: format!(
                            "async descriptor argument must be the non-null IDL type `{}`",
                            plan.idl_type
                        ),
                    });
                };
                if name != &plan.idl_type && name != &plan.idl_name {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.argument.{}", member.key(), argument.name),
                        message: format!(
                            "IDL descriptor `{name}` does not join mirror descriptor `{base_type}`"
                        ),
                    });
                }
                if argument.optional && !parameter.ty.ends_with(" | null") {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.argument.{}", member.key(), argument.name),
                        message: format!(
                            "optional async descriptor `{name}` requires nullable mirror parameter `{}`",
                            parameter.ty
                        ),
                    });
                }
                if argument.optional && argument.default.as_deref() != Some("{}") {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.argument.{}", member.key(), argument.name),
                        message:
                            "optional async descriptors require the pinned empty-dictionary default"
                                .to_owned(),
                    });
                }
                return Ok(MethodParamPlan {
                    name: argument.name.clone(),
                    api_type: plan.name.clone(),
                    expression: format!("to{}({})", plan.boundary_name, argument.name),
                    default: argument.default.clone(),
                    helper: None,
                });
            }
            method_param_from_mirror(
                mirror,
                policy,
                &member.key(),
                argument,
                parameter,
                enums,
                deviation.is_some(),
                deviation.is_some(),
                false,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    begin_args.extend(params.iter().map(|param| param.expression.clone()));
    if begin_fn.return_type != "SubscriptTypegpuFutureId" {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{begin}"),
            message: "async begin must return SubscriptTypegpuFutureId".to_owned(),
        });
    }
    let inner = match return_type {
        IdlType::Promise(inner) => inner.as_ref(),
        _ => {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: "async-request requires an IDL Promise result".to_owned(),
            })
        }
    };
    let nullable_override = deviation.is_some_and(|row| row.nullable_return);
    let boolean_result = deviation.is_some_and(|row| row.boolean_result);
    match inner {
        IdlType::Named { name, nullable } => {
            if boolean_result {
                return Err(ApiPolicyError::Invalid {
                    entry: member.key(),
                    message: "handle-returning promise cannot use boolean_result".to_owned(),
                });
            }
            let take = format!("subscript_typegpu_{}_take", naming::snake(&member.name));
            let take_fn = mirror
                .functions
                .get(&take)
                .ok_or_else(|| unknown(&format!("mirror.{take}")))?;
            validate_parameter_types(
                take_fn,
                &[
                    "SubscriptTypegpuInstance".to_owned(),
                    "SubscriptTypegpuFutureId".to_owned(),
                ],
            )?;
            let expected = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
            if take_fn.return_type != expected {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{take}"),
                    message: format!(
                        "take result is `{}`, expected `{expected}`",
                        take_fn.return_type
                    ),
                });
            }
            Ok(MethodPlan::Async {
                name: member.name.clone(),
                begin,
                params,
                begin_args,
                take: Some(take),
                result_class: Some(name.clone()),
                nullable: *nullable || nullable_override,
                boolean_result: false,
            })
        }
        IdlType::Undefined if boolean_result => Ok(MethodPlan::Async {
            name: member.name.clone(),
            begin,
            params,
            begin_args,
            take: None,
            result_class: None,
            nullable: false,
            boolean_result: true,
        }),
        _ => Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "unsupported async result in the selected API slice".to_owned(),
        }),
    }
}

/// Builds one read accessor from an IDL attribute (J14).
///
/// The getter export derives from the receiver and the attribute name, and it takes the
/// receiver alone. An enum attribute must join the mirror enum that its IDL enum maps to.
fn build_attribute_accessor(
    mirror: &MirrorModel,
    policy: &ApiSection,
    member: &IdlMember,
    receiver: &str,
    enums: &[EnumPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Attribute { ty } = &member.kind else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "attribute-accessor requires an IDL attribute".to_owned(),
        });
    };
    let getter = format!(
        "subscript_typegpu_{}_get_{}",
        naming::snake(receiver),
        naming::snake(member.name.as_str())
    );
    let function = mirror
        .functions
        .get(&getter)
        .ok_or_else(|| unknown(&format!("mirror.{getter}")))?;
    validate_parameter_types(function, &[format!("SubscriptTypegpu{receiver}")])?;
    let enum_plan = match ty {
        IdlType::Named {
            name,
            nullable: false,
        } => enums.iter().find(|plan| plan.name == *name),
        _ => None,
    };
    let (return_type, result_class) = if let Some(enum_plan) = enum_plan {
        if function.return_type != enum_plan.mirror_name {
            return Err(ApiPolicyError::Invalid {
                entry: member.key(),
                message: format!(
                    "IDL enum `{}` joins `{}`, but the mirror getter returns `{}`",
                    enum_plan.name, enum_plan.mirror_name, function.return_type
                ),
            });
        }
        (enum_plan.name.clone(), None)
    } else {
        api_return_from_mirror(mirror, policy, &function.return_type)?
    };
    Ok(MethodPlan::Attribute {
        name: member.name.clone(),
        getter,
        return_type,
        result_class,
    })
}

/// Builds one synchronous operation method.
///
/// The mirror export leads with the receiver, and its remaining parameters join the kept IDL
/// arguments one for one. A descriptor argument lowers through its `to<Boundary>` helper. A
/// `default_variant` row adds a second method that passes a null descriptor.
fn build_operation_method(
    mirror: &MirrorModel,
    policy: &ApiSection,
    member: &IdlMember,
    receiver: &str,
    deviation: Option<&ApiDeviationRow>,
    descriptors: &[DescriptorPlan],
    enums: &[EnumPlan],
) -> Result<MethodPlan, ApiPolicyError> {
    let IdlMemberKind::Operation {
        return_type,
        arguments,
    } = &member.kind
    else {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "operation pattern requires an IDL operation".to_owned(),
        });
    };
    if matches!(return_type, IdlType::Promise(_)) {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: "Promise operations require async-request".to_owned(),
        });
    }
    let function_name = format!(
        "subscript_typegpu_{}_{}",
        naming::snake(receiver),
        naming::snake(&member.name)
    );
    let function = mirror
        .functions
        .get(&function_name)
        .ok_or_else(|| unknown(&format!("mirror.{function_name}")))?;
    let receiver_type = format!("SubscriptTypegpu{receiver}");
    let first = function
        .params
        .first()
        .ok_or_else(|| ApiPolicyError::Invalid {
            entry: format!("mirror.{function_name}"),
            message: "method boundary has no receiver parameter".to_owned(),
        })?;
    if first.ty != receiver_type {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{function_name}"),
            message: format!("receiver is `{}`, expected `{receiver_type}`", first.ty),
        });
    }
    let dropped = deviation.map_or(&[][..], |row| row.drop_arguments.as_slice());
    let kept = arguments
        .iter()
        .filter(|argument| !dropped.contains(&argument.name))
        .collect::<Vec<_>>();
    let mirror_params = function.params.get(1..).ok_or_else(|| {
        internal(
            "api::build_operation_method",
            "missing validated receiver prefix",
        )
    })?;
    if mirror_params.len() != kept.len() {
        return Err(ApiPolicyError::Invalid {
            entry: member.key(),
            message: format!(
                "mirror exposes {} non-receiver parameters but the policy keeps {} IDL arguments",
                mirror_params.len(),
                kept.len()
            ),
        });
    }
    let joined = join_operation_arguments(member, &kept, mirror_params, deviation)?;
    let mut plans_by_name = BTreeMap::new();
    let mut call_args = Vec::new();
    let mut default_descriptor_expression = None;
    for (argument, parameter) in joined {
        let base_type = parameter.ty.trim_end_matches(" | null");
        if let Some(plan) = descriptors
            .iter()
            .find(|descriptor| descriptor.boundary_name == base_type)
        {
            let default_variant = deviation.and_then(|row| row.default_variant.as_deref());
            if default_variant.is_some()
                && (!argument.optional || argument.default.as_deref() != Some("{}"))
            {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{}.argument.{}", member.key(), argument.name),
                    message: "default_variant requires an optional IDL descriptor defaulted to {}"
                        .to_owned(),
                });
            }
            let expression = format!("to{}({})", plan.boundary_name, argument.name);
            if default_variant.is_some() {
                default_descriptor_expression = Some(expression.clone());
            }
            if argument.optional && argument.default.as_deref() == Some("{}") {
                if !parameter.ty.ends_with(" | null") {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{}.argument.{}", member.key(), argument.name),
                        message: format!(
                            "optional operation descriptor `{}` requires nullable mirror parameter `{}`",
                            plan.idl_type, parameter.ty
                        ),
                    });
                }
                let expression = format!("to{}({})", plan.boundary_name, argument.name);
                let param = MethodParamPlan {
                    name: argument.name.clone(),
                    api_type: format!("{} | null", plan.name),
                    expression: expression.clone(),
                    default: Some("null".to_owned()),
                    helper: Some(MethodParamHelper::NullableDescriptor {
                        boundary_name: plan.boundary_name.clone(),
                        api_name: plan.name.clone(),
                    }),
                };
                call_args.push(expression);
                plans_by_name.insert(argument.name.clone(), param);
                continue;
            }
            let param = MethodParamPlan {
                name: argument.name.clone(),
                api_type: plan.name.clone(),
                expression: expression.clone(),
                default: None,
                helper: None,
            };
            call_args.push(expression);
            plans_by_name.insert(argument.name.clone(), param);
        } else {
            let (allow_named_deviation, allow_scalar_deviation) = deviation
                .map_or((false, false), |row| {
                    operation_argument_deviation(row, &argument.name)
                });
            let param = method_param_from_mirror(
                mirror,
                policy,
                &member.key(),
                argument,
                parameter,
                enums,
                allow_named_deviation,
                allow_scalar_deviation,
                deviation.is_some_and(|row| row.required_arguments.contains(&argument.name)),
            )?;
            call_args.push(param.expression.clone());
            plans_by_name.insert(argument.name.clone(), param);
        }
    }
    let params = kept
        .iter()
        .map(|argument| {
            plans_by_name
                .remove(&argument.name)
                .ok_or_else(|| unknown(&format!("{}.argument.{}", member.key(), argument.name)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (api_return, result_class) = api_return_from_mirror(mirror, policy, &function.return_type)?;
    let return_type = if function.return_type == "void" {
        "void".to_owned()
    } else {
        api_return
    };
    Ok(MethodPlan::Operation {
        name: member.name.clone(),
        function: function_name,
        params,
        return_type,
        result_class,
        call_args,
        default_variant: deviation
            .and_then(|row| row.default_variant.clone())
            .map(|name| {
                default_descriptor_expression
                    .clone()
                    .map(|descriptor_expression| DefaultVariantPlan {
                        name,
                        descriptor_expression,
                    })
                    .ok_or_else(|| ApiPolicyError::Invalid {
                        entry: member.key(),
                        message: "default_variant has no descriptor argument".to_owned(),
                    })
            })
            .transpose()?,
    })
}

/// Reports whether a deviation row relaxes the type join of one argument.
///
/// The two flags admit a named mismatch and a scalar mismatch. A dropped argument and a
/// `boundary_arguments` mapping each relax both.
fn operation_argument_deviation(row: &ApiDeviationRow, argument: &str) -> (bool, bool) {
    if row.drop_arguments.iter().any(|name| name == argument) {
        return (true, true);
    }
    let mapping = row.boundary_arguments.iter().find_map(|mapping| {
        let (idl_name, mirror_name) = mapping.split_once('=')?;
        (idl_name == argument).then_some((idl_name, mirror_name))
    });
    match mapping {
        Some(_) => (true, true),
        None => (false, false),
    }
}

/// Pairs each kept IDL argument with its mirror parameter.
///
/// Without a `boundary_arguments` mapping, the names must match in order. With one, each
/// mapping names an IDL argument and a mirror parameter, and every remaining pair joins by
/// equal names. An argument or a parameter that joins nothing is an error.
fn join_operation_arguments<'a>(
    member: &IdlMember,
    arguments: &[&'a IdlArgument],
    parameters: &'a [MirrorParam],
    deviation: Option<&ApiDeviationRow>,
) -> Result<Vec<(&'a IdlArgument, &'a MirrorParam)>, ApiPolicyError> {
    let mappings = deviation.map_or(&[][..], |row| row.boundary_arguments.as_slice());
    if mappings.is_empty() {
        validate_argument_names(member, arguments, parameters)?;
        return Ok(arguments.iter().copied().zip(parameters.iter()).collect());
    }
    let mut mapped_arguments = BTreeMap::new();
    let mut mapped_parameters = BTreeSet::new();
    for mapping in mappings {
        let (idl_name, mirror_name) =
            mapping
                .split_once('=')
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("{}.arguments", member.key()),
                    message: format!("malformed boundary argument mapping `{mapping}`"),
                })?;
        if mapped_arguments.contains_key(idl_name) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.argument.{idl_name}", member.key()),
            });
        }
        if !mapped_parameters.insert(mirror_name) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("mirror.{}.parameter.{mirror_name}", member.key()),
            });
        }
        let argument = arguments
            .iter()
            .find(|argument| argument.name == idl_name)
            .copied()
            .ok_or_else(|| unknown(&format!("{}.argument.{idl_name}", member.key())))?;
        if !parameters
            .iter()
            .any(|parameter| parameter.name == mirror_name)
        {
            return Err(unknown(&format!(
                "mirror.{}.parameter.{mirror_name}",
                member.key()
            )));
        }
        mapped_arguments.insert(idl_name, (mirror_name, argument));
    }
    let mut consumed_arguments = BTreeSet::new();
    let mut joined = Vec::new();
    for parameter in parameters {
        let argument = mapped_arguments
            .values()
            .find_map(|(mirror_name, argument)| {
                (mirror_name == &parameter.name).then_some(*argument)
            })
            .or_else(|| {
                arguments
                    .iter()
                    .find(|argument| argument.name == parameter.name)
                    .copied()
            })
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: format!("{}.arguments", member.key()),
                message: format!(
                    "mirror parameter `{}` has no explicit or same-named IDL argument join",
                    parameter.name
                ),
            })?;
        if !consumed_arguments.insert(argument.name.as_str()) {
            return Err(ApiPolicyError::Duplicate {
                entry: format!("{}.argument.{}", member.key(), argument.name),
            });
        }
        joined.push((argument, parameter));
    }
    if consumed_arguments.len() != arguments.len() {
        let unjoined = arguments
            .iter()
            .find(|argument| !consumed_arguments.contains(argument.name.as_str()))
            .ok_or_else(|| unknown(&format!("{}.arguments", member.key())))?;
        return Err(ApiPolicyError::Invalid {
            entry: format!("{}.argument.{}", member.key(), unjoined.name),
            message: "IDL argument has no explicit or same-named mirror parameter join".to_owned(),
        });
    }
    Ok(joined)
}

/// Checks that the kept IDL argument names equal the mirror parameter names, in order.
fn validate_argument_names(
    member: &IdlMember,
    arguments: &[&IdlArgument],
    parameters: &[MirrorParam],
) -> Result<(), ApiPolicyError> {
    let idl_names = arguments
        .iter()
        .map(|argument| argument.name.as_str())
        .collect::<Vec<_>>();
    let mirror_names = parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect::<Vec<_>>();
    if idl_names == mirror_names {
        Ok(())
    } else {
        Err(ApiPolicyError::Invalid {
            entry: format!("{}.arguments", member.key()),
            message: format!(
                "kept IDL argument names {idl_names:?} do not match mirror parameter names {mirror_names:?} in order"
            ),
        })
    }
}

/// Builds one method parameter plan from an IDL argument and its mirror parameter.
///
/// A scalar, a boolean, a string, and a scalar sequence pass through. A handle lowers through
/// its raw field, and a handle array and a nullable handle lower through emitted helpers. The
/// two deviation flags admit a mismatch that a policy row already justified. `keep_required`
/// drops the IDL default, so the emitted parameter stays required.
#[allow(clippy::too_many_arguments)]
fn method_param_from_mirror(
    mirror: &MirrorModel,
    policy: &ApiSection,
    member_key: &str,
    argument: &IdlArgument,
    parameter: &MirrorParam,
    enums: &[EnumPlan],
    allow_named_deviation: bool,
    allow_scalar_deviation: bool,
    keep_required: bool,
) -> Result<MethodParamPlan, ApiPolicyError> {
    let parameter_nullable = parameter.ty.ends_with(" | null");
    let base_type = parameter.ty.trim_end_matches(" | null");
    if let IdlType::Scalar(expected) = &argument.ty {
        if parameter_nullable || base_type != expected {
            if !allow_scalar_deviation {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!(
                        "IDL scalar `{expected}` does not match mirror parameter `{}`",
                        parameter.ty
                    ),
                });
            }
        } else {
            return Ok(MethodParamPlan {
                name: argument.name.clone(),
                api_type: expected.clone(),
                expression: argument.name.clone(),
                default: (!keep_required).then(|| argument.default.clone()).flatten(),
                helper: None,
            });
        }
    }
    if matches!(argument.ty, IdlType::Boolean | IdlType::String) {
        let expected = if matches!(argument.ty, IdlType::Boolean) {
            "boolean"
        } else {
            "string"
        };
        if parameter_nullable || base_type != expected {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{member_key}.argument.{}", argument.name),
                message: format!(
                    "IDL `{expected}` does not match mirror parameter `{}`",
                    parameter.ty
                ),
            });
        }
        return Ok(MethodParamPlan {
            name: argument.name.clone(),
            api_type: expected.to_owned(),
            expression: argument.name.clone(),
            default: (!keep_required).then(|| argument.default.clone()).flatten(),
            helper: None,
        });
    }
    if let IdlType::Sequence(inner) = &argument.ty {
        if let IdlType::Scalar(element) = inner.as_ref() {
            let expected = format!("{element}[]");
            if parameter.ty != expected {
                if !allow_scalar_deviation {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{member_key}.argument.{}", argument.name),
                        message: format!(
                            "IDL scalar sequence `{expected}` does not match mirror parameter `{}`",
                            parameter.ty
                        ),
                    });
                }
            } else {
                return Ok(MethodParamPlan {
                    name: argument.name.clone(),
                    api_type: expected,
                    expression: argument.name.clone(),
                    default: (!keep_required).then(|| argument.default.clone()).flatten(),
                    helper: None,
                });
            }
        }
        if let IdlType::Named { name, nullable } = inner.as_ref() {
            let boundary_name = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
            if mirror.handles.contains(&boundary_name) {
                if *nullable {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{member_key}.argument.{}", argument.name),
                        message:
                            "parameter-position handle arrays cannot contain nullable elements"
                                .to_owned(),
                    });
                }
                let expected = format!("{boundary_name}[]");
                if parameter.ty != expected {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("{member_key}.argument.{}", argument.name),
                        message: format!(
                            "IDL handle sequence `{name}` joins `{expected}`, but the mirror parameter declares `{}`",
                            parameter.ty
                        ),
                    });
                }
                let api = policy
                    .interfaces
                    .iter()
                    .find(|interface| *interface == name)
                    .ok_or_else(|| ApiPolicyError::Invalid {
                        entry: format!("{member_key}.argument.{}", argument.name),
                        message: format!(
                            "mirror handle `{boundary_name}` has no selected public wrapper"
                        ),
                    })?;
                let raw_field = raw_field_for_api(api, policy);
                return Ok(MethodParamPlan {
                    name: argument.name.clone(),
                    api_type: format!("{api}[]"),
                    expression: format!("to{boundary_name}Array({})", argument.name),
                    default: (!keep_required).then(|| argument.default.clone()).flatten(),
                    helper: Some(MethodParamHelper::HandleArray {
                        boundary_name,
                        api_name: api.clone(),
                        raw_field,
                    }),
                });
            }
        }
    }
    if let IdlType::Named { name, nullable } = &argument.ty {
        if let Some(enum_plan) = enums.iter().find(|plan| plan.name == *name) {
            if base_type != enum_plan.mirror_name {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!(
                        "IDL enum `{name}` joins `{}`, but the mirror declares `{}`",
                        enum_plan.mirror_name, parameter.ty
                    ),
                });
            }
            return Ok(MethodParamPlan {
                name: argument.name.clone(),
                api_type: name.clone(),
                expression: argument.name.clone(),
                default: (!keep_required).then(|| argument.default.clone()).flatten(),
                helper: None,
            });
        }
        if mirror.handles.contains(base_type) {
            let expected = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
            if !allow_named_deviation && base_type != expected {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!(
                        "IDL named type `{name}` joins `{expected}`, but the mirror declares `{}`",
                        parameter.ty
                    ),
                });
            }
            let api = policy
                .interfaces
                .iter()
                .find(|interface| {
                    format!("SubscriptTypegpu{}", interface.trim_start_matches("GPU")) == base_type
                })
                .ok_or_else(|| ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!("mirror handle `{base_type}` has no selected public wrapper"),
                })?;
            if parameter_nullable != *nullable {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!(
                        "IDL handle nullability `{nullable}` does not match mirror parameter `{}`",
                        parameter.ty
                    ),
                });
            }
            let raw_field = raw_field_for_api(api, policy);
            if parameter_nullable {
                return Ok(MethodParamPlan {
                    name: argument.name.clone(),
                    api_type: format!("{api} | null"),
                    expression: format!("toNullable{base_type}({})", argument.name),
                    default: (!keep_required).then(|| argument.default.clone()).flatten(),
                    helper: Some(MethodParamHelper::NullableHandle {
                        boundary_name: base_type.to_owned(),
                        api_name: api.clone(),
                        raw_field,
                    }),
                });
            }
            return Ok(MethodParamPlan {
                name: argument.name.clone(),
                api_type: api.clone(),
                expression: format!("{}.{}", argument.name, raw_field),
                default: (!keep_required).then(|| argument.default.clone()).flatten(),
                helper: None,
            });
        }
        if !allow_named_deviation {
            let expected = format!("SubscriptTypegpu{}", name.trim_start_matches("GPU"));
            if base_type != expected {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{member_key}.argument.{}", argument.name),
                    message: format!(
                        "IDL named type `{name}` joins `{expected}`, but the mirror declares `{}`",
                        parameter.ty
                    ),
                });
            }
        }
    }
    let (api_type, wrapper) = api_return_from_mirror(mirror, policy, base_type)?;
    let expression = wrapper.map_or_else(
        || argument.name.clone(),
        |wrapper| format!("{}.{}", argument.name, raw_field_for_api(&wrapper, policy)),
    );
    Ok(MethodParamPlan {
        name: argument.name.clone(),
        api_type,
        expression,
        default: (!keep_required).then(|| argument.default.clone()).flatten(),
        helper: None,
    })
}

/// The API return type of one mirror type, plus the wrapper class the caller constructs.
///
/// A mirror handle gives its public wrapper name twice: once as the type, once as the class.
/// Every other type resolves through the mirror aliases and needs no wrapper.
fn api_return_from_mirror(
    mirror: &MirrorModel,
    policy: &ApiSection,
    ty: &str,
) -> Result<(String, Option<String>), ApiPolicyError> {
    if let Some(boundary) = ty.strip_prefix("SubscriptTypegpu") {
        if mirror.handles.contains(ty) {
            let api = policy
                .interfaces
                .iter()
                .find(|interface| {
                    if *interface == &policy.singleton_interface {
                        policy.singleton_boundary == boundary
                    } else {
                        interface.trim_start_matches("GPU") == boundary
                    }
                })
                .cloned()
                .unwrap_or_else(|| format!("GPU{boundary}"));
            return Ok((api.clone(), Some(api)));
        }
    }
    Ok((api_type_from_mirror(mirror, ty)?, None))
}

/// Resolves one mirror type through the alias chain to its final spelling.
///
/// An alias cycle returns an invalid error that names the chain.
fn api_type_from_mirror(mirror: &MirrorModel, ty: &str) -> Result<String, ApiPolicyError> {
    let mut chain = Vec::new();
    let mut current = ty;
    while let Some(next) = mirror.aliases.get(current) {
        if chain.iter().any(|seen| seen == current) {
            chain.push(current.to_owned());
            return Err(ApiPolicyError::Invalid {
                entry: format!("mirror.alias.{ty}"),
                message: format!("type-alias cycle detected: {}", chain.join(" -> ")),
            });
        }
        chain.push(current.to_owned());
        current = next;
    }
    Ok(current.to_owned())
}

/// Marks each class that must hold the instance handle.
///
/// The singleton needs it. So does a class with an async method or with the error-scope pop,
/// because both poll futures on the instance (F6). A class that constructs such a class needs
/// it too, so the pass repeats until nothing changes.
fn compute_instance_needs(interfaces: &mut [InterfacePlan], singleton: &str) {
    for interface in interfaces.iter_mut() {
        interface.needs_instance = interface.name == singleton
            || interface.supports_borrow
            || interface.methods.iter().any(|method| {
                matches!(
                    method,
                    MethodPlan::Async { .. } | MethodPlan::ErrorScopePop { .. }
                )
            });
    }
    // A class that constructs an instance-holding class needs the instance too. The pass repeats
    // until it adds nothing, because such a chain can run several classes deep.
    loop {
        let needs: BTreeSet<String> = interfaces
            .iter()
            .filter(|interface| interface.needs_instance)
            .map(|interface| interface.name.clone())
            .collect();
        let mut changed = false;
        for interface in interfaces.iter_mut() {
            if !interface.needs_instance
                && interface.methods.iter().any(|method| {
                    method
                        .result_class()
                        .is_some_and(|result| needs.contains(result))
                })
            {
                interface.needs_instance = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// Renders the whole `lib/webgpu.ts` text from the plan.
///
/// The banner lists every policy deviation with its reason (J9). The declarations follow in
/// dependency order: the result records, the record entries, the required limits, the
/// descriptors, the shared helpers, the descriptor conversions, the namespaces, the default
/// helpers, and the classes. The singleton export comes last.
fn render(plan: &ApiPlan) -> Result<String, ApiPolicyError> {
    let default_helpers = collect_default_helpers(&plan.descriptors, &plan.policy)?;
    let mut out = String::from(
        "// GENERATED FILE — DO NOT EDIT.\n\
         // The API layer is emitted from pinned GPUWeb IDL, the subscript-typegpu.h mirror, and API policy.\n\
         // Boundary handles and future polling are implementation details.\n//\n",
    );
    out.push_str("// API policy deviations:");
    out.push('\n');
    out.push_str(&format!(
        "// - *.dispose: {}\n",
        plan.policy.manual_dispose_reason
    ));
    out.push_str(&format!(
        "// - {}: {}\n",
        plan.policy.singleton_name, plan.policy.singleton_reason
    ));
    for row in &plan.policy.deviations {
        out.push_str(&format!("// - {}: {}\n", row.member, row.reason));
    }
    for row in &plan.policy.subpass {
        out.push_str(&format!("// - {}: {}\n", row.name, row.reason));
    }
    for namespace in &plan.policy.namespaces {
        out.push_str(&format!(
            "// - {namespace}: {}\n",
            plan.policy.namespace_reason
        ));
    }
    for row in &plan.policy.dictionary_mappings {
        out.push_str(&format!("// - {}: {}\n", row.idl_type, row.reason));
    }
    for row in &plan.policy.dictionary_aliases {
        out.push_str(&format!("// - {}: {}\n", row.dictionary, row.reason));
    }
    for row in &plan.policy.public_only_dictionaries {
        out.push_str(&format!("// - {}: {}\n", row.dictionary, row.reason));
    }
    for row in &plan.policy.enum_exclusions {
        let enum_plan = plan
            .enums
            .iter()
            .find(|enum_plan| enum_plan.name == row.enum_name)
            .ok_or_else(|| unknown(&format!("{}.{}", row.enum_name, row.mirror)))?;
        let member = enum_plan
            .exclusions
            .iter()
            .find(|member| member.mirror_name == row.mirror)
            .ok_or_else(|| unknown(&format!("{}.{}", row.enum_name, row.mirror)))?;
        out.push_str(&format!(
            "// - {}.{:?}: the generated CEnum alias exposes boundary-only string member {:?} for facade wire value {}; the pinned WebIDL enum does not declare it\n",
            row.enum_name, member.idl_name, member.idl_name, member.wire_value
        ));
    }
    for row in &plan.policy.result_records {
        out.push_str(&format!("// - {}: {}\n", row.interface, row.reason));
        for extension in &row.extensions {
            out.push_str(&format!("// - {}: {}\n", extension.name, extension.reason));
        }
    }
    for row in &plan.policy.flattened_interfaces {
        out.push_str(&format!("// - {}: {}\n", row.interface, row.reason));
    }
    out.push('\n');

    for record in &plan.result_records {
        render_result_record(&mut out, record)?;
    }
    if plan.has_tiled_capabilities {
        let params = tiled::FIELDS.map(|name| format!("readonly {name}: u32"));
        out.push_str(&format!(
            "@ValueType\nexport class GPUTiledCapabilities {{\n  constructor({}) {{}}\n}}\n\n",
            params.join(", ")
        ));
    }
    if !plan.policy.subpass.is_empty() {
        out.push_str(subpass::DEPENDENCY_TYPE);
    }
    render_record_entries(&mut out, &plan.descriptors)?;
    render_required_limits(&mut out, &plan.descriptors)?;
    for descriptor in &plan.descriptors {
        render_descriptor(&mut out, descriptor)?;
    }
    render_descriptor_helpers(&mut out, &plan.descriptors);
    render_method_param_helpers(&mut out, &plan.descriptors, &plan.interfaces);
    for descriptor in &plan.descriptors {
        if !descriptor.public_only {
            render_descriptor_conversion(&mut out, descriptor, &plan.policy)?;
        }
    }
    for namespace in &plan.namespaces {
        render_namespace(&mut out, namespace);
    }
    if !default_helpers.is_empty() {
        out.push_str(
            "// TypeScript reads Q33 optional fields as `T | undefined`, while subscript\n\
             // applies descriptor defaults before reads; default parameters bridge both.\n",
        );
        for helper in &default_helpers {
            out.push_str(&format!(
                "function default{}(value: {} = {}): {} {{\n  return value;\n}}\n\n",
                helper.name, helper.ty, helper.default, helper.ty,
            ));
        }
    }
    let needs: BTreeMap<&str, bool> = plan
        .interfaces
        .iter()
        .map(|interface| (interface.name.as_str(), interface.needs_instance))
        .collect();
    let checks = UsageChecks::new(plan);
    checks.render_helpers(&mut out, plan);
    for interface in &plan.interfaces {
        render_interface(
            &mut out,
            interface,
            &needs,
            &checks,
            &plan.policy.singleton_interface,
        )?;
    }
    out.push_str(&format!(
        "export const {}: {} = new {}(subscript_typegpu_create_{}());\n",
        plan.policy.singleton_name,
        plan.policy.singleton_interface,
        plan.policy.singleton_interface,
        naming::snake(&plan.policy.singleton_boundary),
    ));
    Ok(out)
}

/// Renders one result-record class and the function that builds it from its boundary struct.
///
/// A synthetic enum with a fallback uses a converter that returns a public enum member.
/// For a nullable result, each mapped constant builds the class and each exclusion returns `null`.
fn render_result_record(out: &mut String, record: &ResultRecordPlan) -> Result<(), ApiPolicyError> {
    let mut synthetic_converter = None;
    if let Some(enum_plan) = &record.synthetic_enum {
        out.push_str(&format!(
            "export type {} = {};\n\n",
            enum_plan.name,
            enum_plan
                .members
                .iter()
                .map(|member| format!("{:?}", member.idl_name))
                .collect::<Vec<_>>()
                .join(" | ")
        ));
        if let Some(fallback) = &enum_plan.fallback {
            let converter = format!("from{}", enum_plan.mirror_name);
            out.push_str(&format!(
                "function {converter}(value: {}): {} {{\n  switch (value) {{\n",
                enum_plan.mirror_name, enum_plan.name
            ));
            for member in &enum_plan.members {
                out.push_str(&format!(
                    "    case {}.{}:\n      return {:?};\n",
                    enum_plan.mirror_name, member.mirror_name, member.idl_name
                ));
            }
            out.push_str(&format!("  }}\n  return {fallback:?};\n}}\n\n"));
            synthetic_converter = Some(converter);
        }
    }
    out.push_str(&format!("export class {} {{\n", record.name));
    out.push_str("  constructor(");
    out.push_str(
        &record
            .fields
            .iter()
            .map(|field| format!("readonly {}: {}", field.name, field.ty))
            .collect::<Vec<_>>()
            .join(", "),
    );
    out.push_str(") {}\n}\n\n");

    out.push_str(&format!(
        "function from{}(value: {}): {}{} {{\n",
        record.boundary_name,
        record.boundary_name,
        record.name,
        if record.nullable { " | null" } else { "" }
    ));
    if let Some(enum_plan) = record
        .synthetic_enum
        .as_ref()
        .filter(|plan| plan.fallback.is_none())
    {
        let synthetic_field = record
            .fields
            .iter()
            .find(|field| matches!(field.conversion, ResultRecordFieldConversion::SyntheticEnum))
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: record.name.clone(),
                message: "synthetic result enum has no synthetic result field".to_owned(),
            })?;
        out.push_str(&format!("  switch (value.{}) {{\n", synthetic_field.name));
        for member in &enum_plan.members {
            out.push_str(&format!(
                "    case {}.{}:\n      return new {}(\n",
                enum_plan.mirror_name, member.mirror_name, record.name
            ));
            for field in &record.fields {
                let expression = if field.name == synthetic_field.name {
                    format!("{:?}", member.idl_name)
                } else {
                    result_record_field_expression(field, None)?
                };
                out.push_str(&format!("        {expression},\n"));
            }
            out.push_str("      );\n");
        }
        for exclusion in &enum_plan.exclusions {
            out.push_str(&format!(
                "    case {}.{}:\n      return null;\n",
                enum_plan.mirror_name, exclusion
            ));
        }
        out.push_str(&format!(
            "  }}\n  print(\"from{}: unexpected result enum\");\n  unreachable();\n",
            record.boundary_name,
        ));
    } else {
        out.push_str(&format!("  return new {}(\n", record.name));
        for field in &record.fields {
            out.push_str(&format!(
                "    {},\n",
                result_record_field_expression(field, synthetic_converter.as_deref())?
            ));
        }
        out.push_str("  );\n");
    }
    out.push_str("}\n\n");
    Ok(())
}

/// The expression that reads one result-record field from the boundary value.
///
/// A synthetic enum uses its converter or gets its value from the caller's switch arm.
fn result_record_field_expression(
    field: &ResultRecordFieldPlan,
    synthetic_converter: Option<&str>,
) -> Result<String, ApiPolicyError> {
    Ok(match &field.conversion {
        ResultRecordFieldConversion::Direct | ResultRecordFieldConversion::Enum => {
            format!("value.{}", field.name)
        }
        ResultRecordFieldConversion::SyntheticEnum => synthetic_converter
            .map(|converter| format!("{converter}(value.{})", field.name))
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: field.name.clone(),
                message: "synthetic result field requires a selected switch arm".to_owned(),
            })?,
    })
}

/// Renders the handle-array and nullable-handle helpers that method parameters need.
///
/// A helper that the descriptor conversions already emit is skipped, so each name appears once.
fn render_method_param_helpers(
    out: &mut String,
    descriptors: &[DescriptorPlan],
    interfaces: &[InterfacePlan],
) {
    let mut emitted = BTreeSet::new();
    for field in descriptors
        .iter()
        .flat_map(|descriptor| descriptor.fields.iter())
    {
        match &field.conversion {
            DescriptorFieldConversion::HandleArray { boundary_name, .. } => {
                emitted.insert(format!("handle-array:{boundary_name}"));
            }
            DescriptorFieldConversion::NullableHandle { boundary_name, .. } => {
                emitted.insert(format!("nullable-handle:{boundary_name}"));
            }
            _ => {}
        }
    }
    for helper in interfaces
        .iter()
        .flat_map(|interface| interface.methods.iter())
        .flat_map(method_params)
        .filter_map(|parameter| parameter.helper.as_ref())
    {
        match helper {
            MethodParamHelper::HandleArray {
                boundary_name,
                api_name,
                raw_field,
            } => {
                if emitted.insert(format!("handle-array:{boundary_name}")) {
                    out.push_str(&format!(
                        "function to{boundary_name}Array(values: {api_name}[]): {boundary_name}[] {{\n  const lowered: {boundary_name}[] = [];\n  let index: i32 = 0;\n  while (index < values.length) {{\n    lowered.push(values[index].{raw_field});\n    index += 1;\n  }}\n  return lowered;\n}}\n\n"
                    ));
                }
            }
            MethodParamHelper::NullableHandle {
                boundary_name,
                api_name,
                raw_field,
            } => {
                if emitted.insert(format!("nullable-handle:{boundary_name}")) {
                    out.push_str(&format!(
                        "function toNullable{boundary_name}(value: {api_name} | null): {boundary_name} | null {{\n  if (value == null) {{\n    return null;\n  }}\n  return value.{raw_field};\n}}\n\n"
                    ));
                }
            }
            MethodParamHelper::NullableDescriptor { .. } => {}
        }
    }
}

/// The parameter plans of one method, or an empty slice for a method that takes none.
fn method_params(method: &MethodPlan) -> &[MethodParamPlan] {
    match method {
        MethodPlan::Async { params, .. } | MethodPlan::Operation { params, .. } => params,
        MethodPlan::Attribute { .. }
        | MethodPlan::MappedRange { .. }
        | MethodPlan::Tiled(_)
        | MethodPlan::WriteBufferRange
        | MethodPlan::TypedWriteF32 { .. }
        | MethodPlan::TypedReadF32 { .. }
        | MethodPlan::ErrorScopePop { .. }
        | MethodPlan::RecordDrain { .. }
        | MethodPlan::RecordFill { .. } => &[],
    }
}

/// Renders the public class of each record-entry aggregate.
///
/// One boundary aggregate that maps to two API names is an error, so the emitted class stays
/// unambiguous.
fn render_record_entries(
    out: &mut String,
    descriptors: &[DescriptorPlan],
) -> Result<(), ApiPolicyError> {
    let mut entries = BTreeMap::new();
    for field in descriptors
        .iter()
        .flat_map(|descriptor| descriptor.fields.iter())
    {
        let DescriptorFieldConversion::RecordEntries {
            api_name,
            boundary_name,
        } = &field.conversion
        else {
            continue;
        };
        if let Some(previous) = entries.insert(boundary_name, api_name) {
            if previous != api_name {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{boundary_name}"),
                    message: format!(
                        "record entry aggregate maps to both `{previous}` and `{api_name}`"
                    ),
                });
            }
        }
    }
    for api_name in entries.values() {
        out.push_str(&format!(
            "@Descriptor\nexport class {api_name} {{\n  key!: string;\n  value!: f64;\n}}\n\n"
        ));
    }
    Ok(())
}

/// Renders the required-limits public class, its lowering, and its emptiness probe (H2).
///
/// A field value of 0 means unspecified. A u32 limit lowers 0 to the undefined constant, and a
/// u64 limit passes 0 through. An all-zero value makes the whole aggregate absent.
fn render_required_limits(
    out: &mut String,
    descriptors: &[DescriptorPlan],
) -> Result<(), ApiPolicyError> {
    let mut plans = BTreeMap::new();
    for field in descriptors
        .iter()
        .flat_map(|descriptor| descriptor.fields.iter())
    {
        let DescriptorFieldConversion::RequiredLimits {
            api_name,
            boundary_name,
            fields,
            u32_unspecified,
        } = &field.conversion
        else {
            continue;
        };
        let shape = (boundary_name.clone(), fields.clone(), *u32_unspecified);
        if let Some(previous) = plans.insert(api_name.clone(), shape.clone()) {
            if previous != shape {
                return Err(ApiPolicyError::Invalid {
                    entry: api_name.clone(),
                    message: "required-limits public descriptor has conflicting plans".to_owned(),
                });
            }
        }
    }
    if plans.is_empty() {
        return Ok(());
    }
    out.push_str(
        "function defaultRequiredLimitU32(value: u32 = 0): u32 {\n  return value;\n}\n\nfunction defaultRequiredLimitU64(value: u64 = 0): u64 {\n  return value;\n}\n\nfunction toRequiredLimitU32(value: u32): u32 {\n  if (value == 0) {\n    return 4294967295;\n  }\n  return value;\n}\n\n",
    );
    for (api_name, (boundary_name, fields, _)) in plans {
        out.push_str(&format!("@Descriptor\nexport class {api_name} {{\n"));
        for field in &fields {
            out.push_str(&format!("  {}?: {} = 0;\n", field.name, field.ty));
        }
        out.push_str("}\n\n");
        out.push_str(&format!(
            "function to{boundary_name}(value: {api_name}): {boundary_name} {{\n  return new {boundary_name}(\n"
        ));
        for field in &fields {
            if field.ty == "u32" {
                out.push_str(&format!(
                    "    toRequiredLimitU32(defaultRequiredLimitU32(value.{})),\n",
                    field.name
                ));
            } else {
                out.push_str(&format!(
                    "    defaultRequiredLimitU64(value.{}),\n",
                    field.name
                ));
            }
        }
        out.push_str("  );\n}\n\n");
        out.push_str(&format!(
            "function is{api_name}Empty(value: {api_name}): boolean {{\n"
        ));
        for (index, field) in fields.iter().enumerate() {
            let default_helper = if field.ty == "u32" {
                "defaultRequiredLimitU32"
            } else {
                "defaultRequiredLimitU64"
            };
            let conjunction = if index == 0 { "  return " } else { "    && " };
            let terminator = if index + 1 == fields.len() { ";" } else { "" };
            out.push_str(&format!(
                "{conjunction}{default_helper}(value.{}) == 0{terminator}\n",
                field.name,
            ));
        }
        out.push_str("}\n\n");
    }
    Ok(())
}

/// Renders the ambient `CEnum` aliases that map each public enum member to its wire value.
///
/// The boundary-only members follow the IDL members. A script never names them, and the wire
/// mapping still covers every mirror constant.
fn render_wire_enum_aliases(plan: &ApiPlan) -> Result<String, ApiPolicyError> {
    let mut out = String::from(
        "// GENERATED FILE — DO NOT EDIT.\n\
         // Ambient CEnum aliases emitted from the API enum join and subscript_typegpu mirror values.\n\
         // These aliases supply function-position wire mappings to generated mirrors.\n\n",
    );
    for enum_plan in &plan.enums {
        out.push_str(&format!("type {} = CEnum<{{\n", enum_plan.name));
        for member in enum_plan.members.iter().chain(&enum_plan.exclusions) {
            out.push_str(&format!(
                "  {:?}: {},\n",
                member.idl_name, member.wire_value
            ));
        }
        out.push_str("}>;\n\n");
    }
    Ok(out)
}

/// Collects one default helper per distinct defaulted descriptor field.
///
/// Two fields that share a helper name must share the type and the default. A
/// `[[default_helper_renames]]` row resolves a collision, and a row that no defaulted field
/// reaches is `Dead`.
fn collect_default_helpers(
    descriptors: &[DescriptorPlan],
    policy: &ApiSection,
) -> Result<Vec<DefaultHelperPlan>, ApiPolicyError> {
    let mut helpers = Vec::new();
    let mut seen = BTreeMap::new();
    for descriptor in descriptors {
        for field in &descriptor.fields {
            let Some(default) = &field.default else {
                continue;
            };
            let member = format!("{}.{}", descriptor.idl_name, field.name);
            let name = policy
                .default_helper_renames
                .iter()
                .find(|row| row.member == member)
                .map_or_else(|| naming::pascal(&field.name), |row| row.helper.clone());
            let shape = (field.ty.clone(), default.clone());
            if let Some(previous) = seen.get(&name) {
                if previous != &shape {
                    return Err(ApiPolicyError::Invalid {
                        entry: format!("default{name}"),
                        message: format!(
                            "default-helper collision: {:?} does not match {:?}",
                            shape, previous
                        ),
                    });
                }
                continue;
            }
            seen.insert(name.clone(), shape);
            helpers.push(DefaultHelperPlan {
                name,
                ty: field.ty.clone(),
                default: default.clone(),
            });
        }
    }
    if let Some(row) = policy.default_helper_renames.iter().find(|row| {
        !descriptors.iter().any(|descriptor| {
            descriptor.fields.iter().any(|field| {
                field.default.is_some()
                    && format!("{}.{}", descriptor.idl_name, field.name) == row.member
            })
        })
    }) {
        return Err(ApiPolicyError::Dead {
            entry: format!("{}.default_helper", row.member),
        });
    }
    Ok(helpers)
}

/// Renders one public descriptor class.
///
/// A defaulted field is optional with its default, a required field is definite, and an
/// absence-capable enum field is optional without a default. Any other combination is an error.
fn render_descriptor(out: &mut String, descriptor: &DescriptorPlan) -> Result<(), ApiPolicyError> {
    out.push_str("@Descriptor\n");
    out.push_str(&format!("export class {} {{\n", descriptor.name));
    for field in &descriptor.fields {
        match (&field.default, field.required, &field.conversion) {
            (Some(default), false, _) => {
                out.push_str(&format!("  {}?: {} = {};\n", field.name, field.ty, default))
            }
            (None, true, _) => out.push_str(&format!("  {}!: {};\n", field.name, field.ty)),
            (None, false, DescriptorFieldConversion::OptionalEnum { .. }) => {
                out.push_str(&format!("  {}?: {};\n", field.name, field.ty))
            }
            _ => {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("{}.{}", descriptor.name, field.name),
                    message: "Q33 optional fields without defaults are restricted to absence-capable Q32 enum members"
                        .to_owned(),
                })
            }
        }
    }
    out.push_str("}\n\n");
    Ok(())
}

/// Renders the `to<Boundary>` conversion function of one descriptor.
///
/// An absence-capable enum field gains a resolver function first. A nullable aggregate and a
/// required-limits aggregate bind to a local, because each constructor argument is a
/// conditional expression.
fn render_descriptor_conversion(
    out: &mut String,
    descriptor: &DescriptorPlan,
    policy: &ApiSection,
) -> Result<(), ApiPolicyError> {
    for field in &descriptor.fields {
        let DescriptorFieldConversion::OptionalEnum {
            public_name,
            undefined_key,
        } = &field.conversion
        else {
            continue;
        };
        let helper = optional_enum_helper_name(descriptor, field, public_name);
        out.push_str(&format!(
            "function {helper}(value: {}): {public_name} {{\n  if (value.{} != undefined) {{\n    return value.{};\n  }}\n  return {undefined_key:?};\n}}\n\n",
            descriptor.name, field.name, field.name
        ));
    }
    out.push_str(&format!(
        "function to{}(value: {}): {} {{\n",
        descriptor.boundary_name, descriptor.name, descriptor.boundary_name,
    ));
    let mut optional_aggregate_arguments = BTreeMap::new();
    for field in &descriptor.fields {
        let local = format!("nullable{}", naming::pascal(&field.name));
        let argument = match &field.conversion {
            DescriptorFieldConversion::NullableDescriptor { boundary_name, .. } => {
                format!("{local} != null ? to{boundary_name}({local}) : null")
            }
            DescriptorFieldConversion::RequiredLimits {
                api_name,
                boundary_name,
                ..
            } => format!("is{api_name}Empty({local}) ? null : to{boundary_name}({local})"),
            _ => continue,
        };
        out.push_str(&format!(
            "  const {local}: {} = {};\n",
            field.ty,
            descriptor_raw_expression(field, descriptor, policy)
        ));
        optional_aggregate_arguments.insert(field.name.clone(), argument);
    }
    render_descriptor_constructor(out, descriptor, policy, &optional_aggregate_arguments, "  ")?;
    out.push_str("}\n\n");
    Ok(())
}

/// The expression that reads one field from the public descriptor value.
///
/// A defaulted field reads through its default helper, so an absent field still lowers.
fn descriptor_raw_expression(
    field: &DescriptorFieldPlan,
    descriptor: &DescriptorPlan,
    policy: &ApiSection,
) -> String {
    if field.default.is_some() {
        format!(
            "default{}(value.{})",
            policy
                .default_helper_renames
                .iter()
                .find(|row| row.member == format!("{}.{}", descriptor.idl_name, field.name))
                .map_or_else(|| naming::pascal(&field.name), |row| row.helper.clone()),
            field.name
        )
    } else {
        format!("value.{}", field.name)
    }
}

/// Renders the boundary constructor call of one descriptor.
///
/// The arguments follow the mirror field order exactly. A boundary default supplies its
/// literal, a nesting row builds its nested class in place, and every other field lowers its
/// IDL member.
fn render_descriptor_constructor(
    out: &mut String,
    descriptor: &DescriptorPlan,
    policy: &ApiSection,
    overrides: &BTreeMap<String, String>,
    indent: &str,
) -> Result<(), ApiPolicyError> {
    out.push_str(&format!(
        "{indent}return new {}(\n",
        descriptor.boundary_name
    ));
    for boundary_field in &descriptor.boundary_fields {
        if let Some(value) = descriptor.boundary_defaults.get(&boundary_field.name) {
            out.push_str(&format!("{indent}  {value},\n"));
            continue;
        }
        if let Some(nested) = descriptor
            .nested_boundaries
            .iter()
            .find(|nested| nested.field_name == boundary_field.name)
        {
            out.push_str(&format!("{indent}  new {}(\n", nested.boundary_name));
            for member in &nested.members {
                let field = descriptor
                    .fields
                    .iter()
                    .find(|field| &field.name == member)
                    .ok_or_else(|| unknown(&format!("{}.{}", descriptor.name, member)))?;
                let expression = descriptor_field_expression(field, descriptor, policy, overrides)?;
                out.push_str(&format!("{indent}    {expression},\n"));
            }
            out.push_str(&format!("{indent}  ),\n"));
            continue;
        }
        let field = descriptor
            .fields
            .iter()
            .find(|field| field.name == boundary_field.name)
            .ok_or_else(|| unknown(&format!("{}.{}", descriptor.name, boundary_field.name)))?;
        let expression = descriptor_field_expression(field, descriptor, policy, overrides)?;
        out.push_str(&format!("{indent}  {expression},\n"));
    }
    out.push_str(&format!("{indent});\n"));
    Ok(())
}

/// The lowering expression of one descriptor field, by conversion.
///
/// `overrides` carries the conditional expressions that `render_descriptor_conversion` bound to
/// locals. A conversion that needs one and finds none is a generator defect.
fn descriptor_field_expression(
    field: &DescriptorFieldPlan,
    descriptor: &DescriptorPlan,
    policy: &ApiSection,
    overrides: &BTreeMap<String, String>,
) -> Result<String, ApiPolicyError> {
    let raw = descriptor_raw_expression(field, descriptor, policy);
    Ok(match &field.conversion {
        DescriptorFieldConversion::DependencyType => format!("toSubpassDependencyType({raw})"),
        DescriptorFieldConversion::Direct => raw,
        DescriptorFieldConversion::Enum => raw,
        DescriptorFieldConversion::OptionalEnum { public_name, .. } => {
            format!(
                "{}(value)",
                optional_enum_helper_name(descriptor, field, public_name)
            )
        }
        DescriptorFieldConversion::RequiredOptionalBool => {
            format!("toSubscriptTypegpuOptionalBool({raw})")
        }
        DescriptorFieldConversion::EnumArray => raw,
        DescriptorFieldConversion::Descriptor(boundary_name) => {
            format!("to{boundary_name}({raw})")
        }
        DescriptorFieldConversion::DescriptorArray(boundary_name) => {
            format!("to{boundary_name}Array({raw})")
        }
        DescriptorFieldConversion::RecordEntries { boundary_name, .. } => {
            format!("to{boundary_name}Array({raw})")
        }
        DescriptorFieldConversion::RequiredLimits { .. } => overrides
            .get(&field.name)
            .cloned()
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: format!("{}.{}", descriptor.name, field.name),
                message: "required-limits optional aggregate conditional argument was not emitted"
                    .to_owned(),
            })?,
        DescriptorFieldConversion::OptionalDescriptor { boundary_name, .. } => {
            format!("toOptional{boundary_name}({raw})")
        }
        DescriptorFieldConversion::NullableDescriptor { .. } => overrides
            .get(&field.name)
            .cloned()
            .ok_or_else(|| ApiPolicyError::Invalid {
                entry: format!("{}.{}", descriptor.name, field.name),
                message:
                    "nullable descriptor optional aggregate conditional argument was not emitted"
                        .to_owned(),
            })?,
        DescriptorFieldConversion::Handle(raw_field) => format!("{raw}.{raw_field}"),
        DescriptorFieldConversion::HandleArray { boundary_name, .. } => {
            format!("to{boundary_name}Array({raw})")
        }
        DescriptorFieldConversion::NullableHandle { boundary_name, .. } => {
            format!("toNullable{boundary_name}({raw})")
        }
    })
}

/// The name of the resolver that lowers one absence-capable enum field.
///
/// The name carries the descriptor and the field, so two fields never share a resolver.
fn optional_enum_helper_name(
    descriptor: &DescriptorPlan,
    field: &DescriptorFieldPlan,
    public_name: &str,
) -> String {
    format!(
        "resolve{public_name}For{}{}",
        descriptor.name,
        naming::pascal(&field.name)
    )
}

/// Renders the shared lowering helpers that descriptor fields need.
///
/// Each helper emits once, keyed by its boundary class, so two descriptors that need one helper
/// share it.
fn render_descriptor_helpers(out: &mut String, descriptors: &[DescriptorPlan]) {
    let mut emitted = BTreeSet::new();
    for descriptor in descriptors {
        for field in &descriptor.fields {
            match &field.conversion {
                DescriptorFieldConversion::RequiredOptionalBool
                    if emitted.insert("required-optional-bool".to_owned()) =>
                {
                    out.push_str(
                        "function toSubscriptTypegpuOptionalBool(value: boolean): SubscriptTypegpuOptionalBool {\n  if (value) {\n    return SubscriptTypegpuOptionalBool.SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_TRUE;\n  }\n  return SubscriptTypegpuOptionalBool.SUBSCRIPT_TYPEGPU_OPTIONAL_BOOL_FALSE;\n}\n\n",
                    );
                }
                DescriptorFieldConversion::DescriptorArray(boundary_name)
                    if emitted.insert(format!("descriptor-array:{boundary_name}")) =>
                {
                    let api_name = descriptors
                        .iter()
                        .find(|candidate| candidate.boundary_name == *boundary_name)
                        .map(|candidate| candidate.name.as_str())
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "function to{boundary_name}Array(values: {api_name}[]): {boundary_name}[] {{\n  const lowered: {boundary_name}[] = [];\n  let index: i32 = 0;\n  while (index < values.length) {{\n    lowered.push(to{boundary_name}(values[index]));\n    index += 1;\n  }}\n  return lowered;\n}}\n\n"
                    ));
                }
                DescriptorFieldConversion::RecordEntries {
                    api_name,
                    boundary_name,
                } if emitted.insert(format!("record-entry:{boundary_name}")) => {
                    out.push_str(&format!(
                        "function to{boundary_name}(value: {api_name}): {boundary_name} {{\n  return new {boundary_name}(value.key, value.value);\n}}\n\nfunction to{boundary_name}Array(values: {api_name}[]): {boundary_name}[] {{\n  const lowered: {boundary_name}[] = [];\n  let index: i32 = 0;\n  while (index < values.length) {{\n    lowered.push(to{boundary_name}(values[index]));\n    index += 1;\n  }}\n  return lowered;\n}}\n\n"
                    ));
                }
                DescriptorFieldConversion::HandleArray {
                    boundary_name,
                    api_name,
                    raw_field,
                } if emitted.insert(format!("handle-array:{boundary_name}")) => {
                    out.push_str(&format!(
                        "function to{boundary_name}Array(values: {api_name}[]): {boundary_name}[] {{\n  const lowered: {boundary_name}[] = [];\n  let index: i32 = 0;\n  while (index < values.length) {{\n    lowered.push(values[index].{raw_field});\n    index += 1;\n  }}\n  return lowered;\n}}\n\n"
                    ));
                }
                DescriptorFieldConversion::OptionalDescriptor {
                    boundary_name,
                    absent_values,
                } if emitted.insert(format!("optional:{boundary_name}")) => {
                    let api_name = descriptors
                        .iter()
                        .find(|candidate| candidate.boundary_name == *boundary_name)
                        .map(|candidate| candidate.name.as_str())
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "function toOptional{boundary_name}(value: {api_name} | null): {boundary_name} {{\n  if (value == null) {{\n    return new {boundary_name}({});\n  }}\n  return to{boundary_name}(value);\n}}\n\n",
                        absent_values.join(", ")
                    ));
                }
                DescriptorFieldConversion::NullableHandle {
                    boundary_name,
                    api_name,
                    raw_field,
                } if emitted.insert(format!("nullable-handle:{boundary_name}")) => {
                    out.push_str(&format!(
                        "function toNullable{boundary_name}(value: {api_name} | null): {boundary_name} | null {{\n  if (value == null) {{\n    return null;\n  }}\n  return value.{raw_field};\n}}\n\n"
                    ));
                }
                _ => {}
            }
        }
    }
}

/// Renders one IDL namespace as a class of static constants.
fn render_namespace(out: &mut String, namespace: &NamespacePlan) {
    out.push_str(&format!("export class {} {{\n", namespace.name));
    for (name, value) in &namespace.constants {
        out.push_str(&format!(
            "  static readonly {name}: {} = 0x{value:04X};\n",
            namespace.value_type
        ));
    }
    out.push_str("}\n\n");
}

/// The wrapper types and descriptor types that need a J16 preflight.
struct UsageChecks<'a> {
    enums: &'a [EnumPlan],
    wrappers: BTreeMap<&'a str, &'a InterfacePlan>,
    descriptors: BTreeSet<&'a str>,
}

fn element_type(ty: &str) -> &str {
    ty.trim_end_matches(" | null").trim_end_matches("[]")
}

impl<'a> UsageChecks<'a> {
    fn new(plan: &'a ApiPlan) -> Self {
        let mut checks = Self {
            enums: &plan.enums,
            wrappers: plan
                .interfaces
                .iter()
                .map(|interface| (interface.name.as_str(), interface))
                .collect(),
            descriptors: BTreeSet::new(),
        };
        loop {
            let before = checks.descriptors.len();
            for descriptor in &plan.descriptors {
                if !descriptor.public_only
                    && descriptor
                        .fields
                        .iter()
                        .any(|field| checks.required(&field.ty))
                {
                    checks.descriptors.insert(&descriptor.name);
                }
            }
            if before == checks.descriptors.len() {
                return checks;
            }
        }
    }

    fn required(&self, ty: &str) -> bool {
        let name = element_type(ty);
        self.wrappers.contains_key(name) || self.descriptors.contains(name)
    }

    fn render_helpers(&self, out: &mut String, plan: &ApiPlan) {
        out.push_str("const usageErrors: string[] = [];\n\n");
        out.push_str("function recordUsageError(message: string): void {\n  if (usageErrors.length == 64) usageErrors.shift();\n  usageErrors.push(message);\n}\n\n");
        for interface in &plan.interfaces {
            let boundary = &interface.boundary;
            out.push_str(&format!(
                "const null{boundary}: SubscriptTypegpu{boundary} = subscript_typegpu_{}_null();\n",
                naming::snake(boundary)
            ));
        }
        out.push('\n');
        for descriptor in &plan.descriptors {
            if !self.descriptors.contains(descriptor.name.as_str()) {
                continue;
            }
            out.push_str(&format!(
                "function check{}(value: {}, member: string): boolean {{\n",
                descriptor.name, descriptor.name
            ));
            for field in &descriptor.fields {
                if self.required(&field.ty) {
                    let expr = descriptor_raw_expression(field, descriptor, &plan.policy);
                    let local = &field.name;
                    out.push_str(&format!("  const {local}: {} = {expr};\n", field.ty));
                    self.render_value(out, &field.ty, local, "member", "return false;", "  ");
                }
            }
            out.push_str("  return true;\n}\n\n");
        }
    }

    fn render_value(
        &self,
        out: &mut String,
        ty: &str,
        value: &str,
        member: &str,
        failure: &str,
        indent: &str,
    ) {
        if !self.required(ty) {
            return;
        }
        if let Some(inner) = ty.strip_suffix(" | null") {
            out.push_str(&format!("{indent}if ({value} != null) {{\n"));
            self.render_value(out, inner, value, member, failure, &format!("{indent}  "));
            out.push_str(&format!("{indent}}}\n"));
            return;
        }
        if let Some(element) = ty.strip_suffix("[]") {
            let item = format!("{value}Item");
            out.push_str(&format!("{indent}for (const {item} of {value}) {{\n"));
            self.render_value(out, element, &item, member, failure, &format!("{indent}  "));
            out.push_str(&format!("{indent}}}\n"));
            return;
        }
        if self.wrappers.contains_key(ty) {
            out.push_str(&format!("{indent}if ({value}.disposed) {{\n{indent}  recordUsageError({member} + \": {ty} is disposed\");\n{indent}  {failure}\n{indent}}}\n"));
        } else {
            out.push_str(&format!(
                "{indent}if (!check{ty}({value}, {member})) {{\n{indent}  {failure}\n{indent}}}\n"
            ));
        }
    }
}

struct MethodGuard<'a> {
    class: &'a str,
    checks: &'a UsageChecks<'a>,
}

impl MethodGuard<'_> {
    fn emit<'p>(
        &self,
        out: &mut String,
        name: &str,
        params: impl IntoIterator<Item = (&'p str, &'p str)>,
        failure: &str,
    ) {
        let class = self.class;
        let member = format!("\"{class}.{name}\"");
        out.push_str(&format!("    if (this.disposedValue) {{\n      recordUsageError(\"{class}.{name}: {class} is disposed\");\n      {failure}\n    }}\n"));
        for (value, ty) in params {
            self.checks
                .render_value(out, ty, value, &member, failure, "    ");
        }
    }

    fn emit_tiled(&self, out: &mut String, member: &str, failure: &str) {
        let class = self.class;
        out.push_str(&format!(
            r#"    if (subscript_typegpu_tiled_available() == 0) {{
      recordUsageError("{class}.{member}: the backend has no tiled extension");
      {failure}
    }}
"#
        ));
    }

    fn failure(&self, return_type: &str) -> String {
        if let Some(result) = self.checks.wrappers.get(return_type) {
            let args = if result.needs_instance {
                "this.instance"
            } else {
                ""
            };
            return format!("return {return_type}.disposedResult({args});");
        }
        if let Some(first) = self
            .checks
            .enums
            .iter()
            .find(|e| e.name == return_type)
            .and_then(|e| e.members.first())
        {
            return format!("return {:?};", first.idl_name);
        }
        match return_type {
            "string" => "return \"\";".into(),
            "void" => "return;".into(),
            "boolean" => "return false;".into(),
            ty if ty.ends_with(" | null") => "return null;".into(),
            ty if ty.ends_with("[]") => "return [];".into(),
            _ => "return 0;".into(),
        }
    }
}

fn guard_params(params: &[MethodParamPlan]) -> impl Iterator<Item = (&str, &str)> {
    params
        .iter()
        .map(|param| (param.name.as_str(), param.api_type.as_str()))
}

/// Renders one public class. An attribute with a wrapper result caches it in a field.
fn render_interface(
    out: &mut String,
    interface: &InterfacePlan,
    needs: &BTreeMap<&str, bool>,
    checks: &UsageChecks,
    singleton: &str,
) -> Result<(), ApiPolicyError> {
    let class_name = interface.name.as_str();
    let borrowed_device = interface.supports_borrow && class_name == "GPUDevice";
    out.push_str(&format!("export class {class_name} {{\n"));
    let parameter_properties = !interface.methods.iter().any(|method| {
        matches!(
            method,
            MethodPlan::Attribute {
                result_class: Some(_),
                ..
            }
        )
    });
    let field_visibility = if borrowed_device {
        "private "
    } else {
        "public "
    };
    let shared_instance_field = interface.needs_instance && interface.raw_field == "instance";
    if !parameter_properties {
        if interface.needs_instance {
            if borrowed_device {
                out.push_str("  private instance: SubscriptTypegpuInstance;\n");
            } else {
                out.push_str("  instance: SubscriptTypegpuInstance;\n");
            }
        }
        if !shared_instance_field {
            out.push_str(&format!(
                "  {}{}: SubscriptTypegpu{};\n",
                if borrowed_device { "private " } else { "" },
                interface.raw_field,
                interface.boundary
            ));
        }
    }
    out.push_str("  private disposedValue: boolean = false;\n");
    if interface.supports_borrow {
        out.push_str("  private borrowed: boolean = false;\n");
    }
    for method in &interface.methods {
        if let MethodPlan::Attribute {
            name,
            result_class: Some(result),
            ..
        } = method
        {
            let visibility = if borrowed_device && name == "queue" {
                "private "
            } else {
                ""
            };
            out.push_str(&format!("  {visibility}{name}Value: {result};\n"));
        }
    }
    out.push('\n');
    let mut constructor_params = Vec::new();
    let parameter_visibility = if parameter_properties {
        field_visibility
    } else {
        ""
    };
    if interface.needs_instance {
        constructor_params.push(format!(
            "{parameter_visibility}instance: SubscriptTypegpuInstance"
        ));
    }
    if !shared_instance_field {
        constructor_params.push(format!(
            "{parameter_visibility}{}: SubscriptTypegpu{}",
            interface.raw_field, interface.boundary
        ));
    }
    out.push_str(&format!(
        "  constructor({}) {{",
        constructor_params.join(", ")
    ));
    if !parameter_properties {
        out.push('\n');
        if interface.needs_instance {
            out.push_str("    this.instance = instance;\n");
        }
        if !shared_instance_field {
            out.push_str(&format!("    this.{0} = {0};\n", interface.raw_field));
        }
    }
    for method in &interface.methods {
        if let MethodPlan::Attribute {
            name,
            getter,
            result_class: Some(result),
            ..
        } = method
        {
            let constructor = if needs.get(result.as_str()).copied().unwrap_or(false) {
                format!(
                    "new {result}(this.instance, {getter}(this.{}))",
                    interface.raw_field
                )
            } else {
                format!("new {result}({getter}(this.{}))", interface.raw_field)
            };
            out.push_str(&format!("    this.{name}Value = {constructor};\n"));
        }
    }
    out.push_str(if parameter_properties {
        "}\n\n"
    } else {
        "  }\n\n"
    });
    if interface.supports_borrow {
        let field = &interface.raw_field;
        let boundary = &interface.boundary;
        let queue_reference = if borrowed_device {
            " and acquires one queue reference"
        } else {
            ""
        };
        out.push_str(&format!(
            "  /** Borrows a host {field}{queue_reference}. */\n  static borrow(instance: SubscriptTypegpuInstance, {field}: SubscriptTypegpu{boundary}): {class_name} {{\n    const wrapper = new {class_name}(instance, {field});\n    wrapper.borrowed = true;\n    return wrapper;\n  }}\n\n"
        ));
    }

    let guard = MethodGuard {
        class: class_name,
        checks,
    };
    out.push_str("  get disposed(): boolean {\n    return this.disposedValue;\n  }\n\n");
    if class_name == singleton {
        out.push_str("  nextUsageError(): string | null {\n    const error = usageErrors.shift();\n    if (error == undefined) return null;\n    return error;\n  }\n\n");
    }
    if checks.wrappers.values().flat_map(|i| &i.methods).any(
        |m| matches!(m, MethodPlan::Operation { result_class: Some(r), .. } if r == class_name),
    ) {
        let (params, args) = if interface.needs_instance {
            ("instance: SubscriptTypegpuInstance", "instance, ")
        } else {
            ("", "")
        };
        out.push_str(&format!("  static disposedResult({params}): {class_name} {{\n    const result = new {class_name}({args}null{});\n    result.disposedValue = true;\n    return result;\n  }}\n\n", interface.boundary));
    }
    for method in &interface.methods {
        match method {
            MethodPlan::Async {
                name,
                begin,
                params,
                begin_args,
                take,
                result_class,
                nullable,
                boolean_result,
            } => render_async_method(
                out,
                &guard,
                name,
                begin,
                params,
                begin_args,
                take.as_deref(),
                result_class.as_deref(),
                *nullable,
                *boolean_result,
                needs,
            ),
            MethodPlan::Attribute {
                name,
                getter,
                return_type,
                result_class,
            } => {
                out.push_str(&format!("  get {name}(): {return_type} {{\n"));
                if result_class.is_some() {
                    out.push_str(&format!("    return this.{name}Value;\n"));
                } else {
                    guard.emit(out, name, [], &guard.failure(return_type));
                    out.push_str(&format!(
                        "    return {getter}(this.{});\n",
                        interface.raw_field
                    ));
                }
                out.push_str("  }\n\n");
            }
            MethodPlan::Operation {
                name,
                function,
                params,
                return_type,
                result_class,
                call_args,
                default_variant,
            } => render_operation_method(
                out,
                &guard,
                interface,
                name,
                function,
                params,
                return_type,
                result_class.as_deref(),
                call_args,
                default_variant.as_ref(),
                needs,
            )?,
            MethodPlan::MappedRange { read, write } => {
                render_mapped_range_methods(out, &guard, interface, read, write)
            }
            MethodPlan::Tiled(query) => {
                render_tiled_method(out, &guard, *query, &interface.raw_field)
            }
            MethodPlan::WriteBufferRange => {
                out.push_str("  writeBuffer(buffer: GPUBuffer, bufferOffset: u64, data: u8[], dataOffset?: u64, size?: u64): boolean {\n");
                guard.emit(
                    out,
                    "writeBuffer",
                    [("buffer", "GPUBuffer")],
                    "return false;",
                );
                out.push_str(WRITE_BUFFER_RANGE_BODY);
            }
            MethodPlan::TypedWriteF32 { function } => {
                render_typed_write_f32(out, &guard, interface, function)
            }
            MethodPlan::TypedReadF32 { function } => {
                render_typed_read_f32(out, &guard, interface, function)
            }
            MethodPlan::ErrorScopePop {
                name,
                begin,
                take,
                record,
                result_class,
                nullable,
                conversion,
                seed_values,
            } => {
                let mut render_pop = |method_name: &str, synchronous| {
                    render_error_scope_pop_method(
                        out,
                        &guard,
                        interface,
                        method_name,
                        begin,
                        take,
                        record,
                        result_class,
                        *nullable,
                        conversion,
                        seed_values,
                        synchronous,
                    );
                };
                render_pop(name, false);
                if borrowed_device {
                    render_pop("popErrorScopeSync", true);
                }
            }
            MethodPlan::RecordDrain {
                name,
                function,
                record,
                result_class,
                conversion,
                seed_values,
                pump,
            } => render_record_drain_method(
                out,
                &guard,
                interface,
                name,
                function,
                record,
                result_class,
                conversion,
                seed_values,
                *pump,
            ),
            MethodPlan::RecordFill {
                name,
                function,
                record,
                result_class,
                conversion,
                seed_values,
                success,
            } => render_result_record_fill_method(
                out,
                &guard,
                interface,
                name,
                function,
                record,
                result_class,
                conversion,
                seed_values,
                success,
            ),
        }
    }
    let field = &interface.raw_field;
    let boundary = &interface.boundary;
    out.push_str("  dispose(): void {\n    if (this.disposedValue) return;\n");
    if matches!(
        boundary.as_str(),
        "SubpassPassLayout" | "SubpassRenderPassEncoder"
    ) {
        guard.emit_tiled(out, "dispose", "return;");
    }
    if borrowed_device {
        out.push_str("    this.queueValue.dispose();\n");
    }
    out.push_str(if interface.supports_borrow {
        "    if (!this.borrowed) "
    } else {
        "    "
    });
    out.push_str(&format!(
        "subscript_typegpu_{}_release(this.{field});\n",
        naming::snake(boundary)
    ));
    out.push_str(&format!(
        "    this.{field} = null{boundary};\n    this.disposedValue = true;\n  }}\n"
    ));
    out.push_str("\n  [Symbol.dispose](): void {\n    this.dispose();\n  }\n");
    out.push_str("}\n\n");
    Ok(())
}

/// Emits the J16 receiver guard before any L16 call, including the availability probe.
fn render_tiled_method(out: &mut String, guard: &MethodGuard<'_>, query: TiledQuery, field: &str) {
    let function = query.export();
    match query {
        TiledQuery::Available => {
            out.push_str("  get tiled(): boolean {\n");
            guard.emit(out, "tiled", [], "return false;");
            out.push_str(&format!("    return {function}() == 1;\n"));
        }
        TiledQuery::AdapterFeature | TiledQuery::DeviceFeature => {
            out.push_str("  hasMultiSubpass(): boolean {\n");
            guard.emit(out, "hasMultiSubpass", [], "return false;");
            out.push_str(&format!("    return {function}(this.{field}) == 1;\n"));
        }
        TiledQuery::Capabilities => {
            out.push_str("  tiledCapabilities(): GPUTiledCapabilities | null {\n");
            guard.emit(out, "tiledCapabilities", [], "return null;");
            out.push_str(&format!(
                r#"    const caps = new SubscriptTypegpuTiledCapabilities(0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF);
    if ({function}(this.{field}, caps) != 1) {{
      if (subscript_typegpu_tiled_available() == 0) {{
        recordUsageError("GPUAdapter.tiledCapabilities: the backend has no tiled extension");
      }}
      return null;
    }}
    return new GPUTiledCapabilities({args});
"#,
                args = tiled::FIELDS.map(|name| format!("caps.{name}")).join(", ")
            ));
        }
    }
    out.push_str("  }\n\n");
}

/// Renders one async method: begin, pump, poll, then take (F6, L8).
///
/// The loop suspends the script between pumps. A boolean result reports the status alone. Every
/// other result drops the future and returns `null` when the status is not success.
#[allow(clippy::too_many_arguments)]
fn render_async_method(
    out: &mut String,
    guard: &MethodGuard,
    name: &str,
    begin: &str,
    params: &[MethodParamPlan],
    begin_args: &[String],
    take: Option<&str>,
    result_class: Option<&str>,
    nullable: bool,
    boolean_result: bool,
    needs: &BTreeMap<&str, bool>,
) {
    let return_type = if boolean_result {
        "boolean".to_owned()
    } else {
        let result = result_class.unwrap_or("void");
        if nullable {
            format!("{result} | null")
        } else {
            result.to_owned()
        }
    };
    out.push_str(&format!(
        "  async {name}({}): Promise<{return_type}> {{\n",
        params
            .iter()
            .map(render_method_param)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    guard.emit(
        out,
        name,
        guard_params(params),
        &guard.failure(&return_type),
    );
    out.push_str(&format!(
        "    const future: SubscriptTypegpuFutureId = {begin}({});\n",
        begin_args.join(", ")
    ));
    out.push_str("    let status: i32 = subscript_typegpu_future_status(this.instance, future);\n");
    out.push_str("    while (status == 0) {\n");
    out.push_str("      subscript_typegpu_instance_process_events(this.instance);\n");
    out.push_str("      status = subscript_typegpu_future_status(this.instance, future);\n");
    out.push_str("      if (status == 0) {\n");
    out.push_str("        await Context.suspend();\n");
    out.push_str("      }\n");
    out.push_str("    }\n");
    if boolean_result {
        out.push_str(
            "    subscript_typegpu_future_drop(this.instance, future);\n    return status == 1;\n",
        );
    } else {
        out.push_str(
            "    if (status != 1) {\n      subscript_typegpu_future_drop(this.instance, future);\n      return null;\n    }\n",
        );
        let result = result_class.unwrap_or("void");
        let take = take.unwrap_or_default();
        let handle = format!("{take}(this.instance, future)");
        let constructed = if needs.get(result).copied().unwrap_or(false) {
            format!("new {result}(this.instance, {handle})")
        } else {
            format!("new {result}({handle})")
        };
        out.push_str(&format!("    return {constructed};\n"));
    }
    out.push_str("  }\n\n");
}

/// Renders the mapped-range read and write methods.
///
/// The read allocates the byte array first, because the facade fills a caller-owned buffer
/// (F20).
fn render_mapped_range_methods(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    read: &str,
    write: &str,
) {
    out.push_str("  readMappedRange(offset: u64, size: u64): u8[] {\n");
    guard.emit(out, "readMappedRange", [], "return [];");
    out.push_str("    const bytes: u8[] = [];\n");
    out.push_str("    let index: u64 = 0;\n");
    out.push_str("    while (index < size) {\n");
    out.push_str("      bytes.push(0);\n");
    out.push_str("      index += 1;\n");
    out.push_str("    }\n");
    out.push_str(&format!(
        "    if ({read}(this.{}, offset, bytes) != 1) {{\n",
        interface.raw_field
    ));
    out.push_str("      return [];\n");
    out.push_str("    }\n");
    out.push_str("    return bytes;\n");
    out.push_str("  }\n\n");
    out.push_str("  writeMappedRange(offset: u64, data: u8[]): boolean {\n");
    guard.emit(out, "writeMappedRange", [], "return false;");
    out.push_str(&format!(
        "    return {write}(this.{}, offset, data) == 1;\n",
        interface.raw_field
    ));
    out.push_str("  }\n\n");
}

/// J15 keeps the caller's byte array intact on both paths.
const WRITE_BUFFER_RANGE_BODY: &str = r#"    if (dataOffset == undefined && size == undefined) {
      subscript_typegpu_queue_write_buffer(this.queue, buffer.buffer, bufferOffset, data);
      return true;
    }
    const length: u64 = data.length as u64;
    const offset: u64 = dataOffset != undefined ? dataOffset : 0;
    if (offset > length) return false;
    const count: u64 = size != undefined ? size : length - offset;
    return subscript_typegpu_queue_write_buffer_range(this.queue, buffer.buffer, bufferOffset, offset, count, data) == 1;
  }

"#;

/// Renders the typed f32 buffer write (S3).
///
/// The offset counts bytes and the data length counts f32 elements.
fn render_typed_write_f32(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    function: &str,
) {
    out.push_str("  // bufferOffset counts bytes; data length counts f32 elements.\n");
    out.push_str("  writeBufferF32(buffer: GPUBuffer, bufferOffset: u64, data: f32[]): void {\n");
    guard.emit(out, "writeBufferF32", [("buffer", "GPUBuffer")], "return;");
    out.push_str(&format!(
        "    {function}(this.{}, buffer.buffer, bufferOffset, data);\n",
        interface.raw_field
    ));
    out.push_str("  }\n\n");
}

/// Renders the typed f32 mapped read (S3).
///
/// The method allocates the element array first, because the facade fills a caller-owned
/// buffer. The offset counts bytes and the count counts f32 elements.
fn render_typed_read_f32(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    function: &str,
) {
    out.push_str("  // offset counts bytes; count counts f32 elements.\n");
    out.push_str("  readMappedRangeF32(offset: u64, count: u64): f32[] {\n");
    guard.emit(out, "readMappedRangeF32", [], "return [];");
    out.push_str("    const values: f32[] = [];\n");
    out.push_str("    let index: u64 = 0;\n");
    out.push_str("    while (index < count) {\n");
    out.push_str("      values.push(0);\n");
    out.push_str("      index += 1;\n");
    out.push_str("    }\n");
    out.push_str(&format!(
        "    if ({function}(this.{}, offset, values) != 1) {{\n",
        interface.raw_field
    ));
    out.push_str("      return [];\n");
    out.push_str("    }\n");
    out.push_str("    return values;\n");
    out.push_str("  }\n\n");
}

/// Renders the error-scope pop method (G2).
///
/// Both forms pump the instance event loop. Only the async form can suspend between pumps.
#[allow(clippy::too_many_arguments)]
fn render_error_scope_pop_method(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    name: &str,
    begin: &str,
    take: &str,
    record: &str,
    result_class: &str,
    nullable: bool,
    conversion: &str,
    seed_values: &[String],
    synchronous: bool,
) {
    let result = format!("{result_class}{}", if nullable { " | null" } else { "" });
    if synchronous {
        out.push_str(&format!("  {name}(): {result} {{\n"));
    } else {
        out.push_str(&format!("  async {name}(): Promise<{result}> {{\n"));
    }
    guard.emit(out, name, [], "return null;");
    out.push_str(&format!(
        "    const future: SubscriptTypegpuFutureId = {begin}(this.{});\n",
        interface.raw_field
    ));
    out.push_str("    let status: i32 = subscript_typegpu_future_status(this.instance, future);\n");
    out.push_str("    while (status == 0) {\n");
    out.push_str("      subscript_typegpu_instance_process_events(this.instance);\n");
    out.push_str("      status = subscript_typegpu_future_status(this.instance, future);\n");
    if !synchronous {
        out.push_str("      if (status == 0) {\n");
        out.push_str("        await Context.suspend();\n");
        out.push_str("      }\n");
    }
    out.push_str("    }\n");
    out.push_str(
        "    if (status != 1) {\n      subscript_typegpu_future_drop(this.instance, future);\n      return null;\n    }\n",
    );
    out.push_str(&format!(
        "    const record: {record} = new {record}({});\n",
        seed_values.join(", ")
    ));
    out.push_str(&format!(
        "    if (!{take}(this.instance, future, record)) {{\n      subscript_typegpu_future_drop(this.instance, future);\n      return null;\n    }}\n"
    ));
    out.push_str(&format!("    return {conversion}(record);\n"));
    out.push_str("  }\n\n");
}

/// Renders one device-event drain method (G3, G4).
///
/// `pump` runs process-events first, which the device-lost poll needs. The method constructs
/// the record from its seed values, then returns `null` when the fill reports no record.
#[allow(clippy::too_many_arguments)]
fn render_record_drain_method(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    name: &str,
    function: &str,
    record: &str,
    result_class: &str,
    conversion: &str,
    seed_values: &[String],
    pump: bool,
) {
    out.push_str(&format!("  {name}(): {result_class} | null {{\n"));
    guard.emit(out, name, [], "return null;");
    if pump {
        out.push_str("    subscript_typegpu_instance_process_events(this.instance);\n");
    }
    out.push_str(&format!(
        "    const record: {record} = new {record}({});\n",
        seed_values.join(", ")
    ));
    out.push_str(&format!(
        "    if (!{function}(this.{}, record)) {{\n      return null;\n    }}\n",
        interface.raw_field
    ));
    out.push_str(&format!("    return {conversion}(record);\n"));
    out.push_str("  }\n\n");
}

/// Renders one record-fill method (F11 Rev 1).
///
/// The success test follows the mirror return: a boolean, or the status value 1.
#[allow(clippy::too_many_arguments)]
fn render_result_record_fill_method(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    name: &str,
    function: &str,
    record: &str,
    result_class: &str,
    conversion: &str,
    seed_values: &[String],
    success: &RecordFillSuccess,
) {
    out.push_str(&format!("  {name}(): {result_class} | null {{\n"));
    guard.emit(out, name, [], "return null;");
    out.push_str(&format!(
        "    const record: {record} = new {record}({});\n",
        seed_values.join(", ")
    ));
    let call = format!("{function}(this.{}, record)", interface.raw_field);
    match success {
        RecordFillSuccess::Boolean => {
            out.push_str(&format!(
                "    if (!{call}) {{\n      return null;\n    }}\n"
            ));
        }
        RecordFillSuccess::StatusOne => {
            out.push_str(&format!(
                "    if ({call} != 1) {{\n      return null;\n    }}\n"
            ));
        }
    }
    out.push_str(&format!("    return {conversion}(record);\n"));
    out.push_str("  }\n\n");
}

/// Renders one synchronous operation method, and its default variant when a row names one.
///
/// A nullable descriptor parameter becomes a branch, so the null case passes a null pointer
/// instead of a converted aggregate.
#[allow(clippy::too_many_arguments)]
fn render_operation_method(
    out: &mut String,
    guard: &MethodGuard,
    interface: &InterfacePlan,
    name: &str,
    function: &str,
    params: &[MethodParamPlan],
    return_type: &str,
    result_class: Option<&str>,
    boundary_args: &[String],
    default_variant: Option<&DefaultVariantPlan>,
    needs: &BTreeMap<&str, bool>,
) -> Result<(), ApiPolicyError> {
    out.push_str(&format!(
        "  {name}({}): {return_type} {{\n",
        params
            .iter()
            .map(render_method_param)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    guard.emit(out, name, guard_params(params), &guard.failure(return_type));
    if interface.name == "GPUSubpassRenderPassEncoder"
        || matches!(
            name,
            "createSubpassPassLayout" | "createSubpassRenderPipeline" | "beginSubpassRenderPass"
        )
    {
        guard.emit_tiled(out, name, &guard.failure(return_type));
    }
    if name == "createBindGroupLayout" && guard.checks.wrappers.contains_key("GPUSubpassPassLayout")
    {
        out.push_str(
            r#"    for (const entry of descriptor.entries) {
      if (entry.inputAttachment != null && subscript_typegpu_tiled_available() == 0) {
        recordUsageError("GPUDevice.createBindGroupLayout: the backend has no tiled extension");
        return GPUBindGroupLayout.disposedResult();
      }
    }
"#,
        );
    }
    if interface.supports_borrow && interface.name == "GPUDevice" && name == "destroy" {
        out.push_str("    if (this.borrowed) {\n      recordUsageError(\"GPUDevice.destroy: GPUDevice is borrowed\");\n      return;\n    }\n");
    }
    let nullable_descriptors = params
        .iter()
        .filter_map(|parameter| {
            let MethodParamHelper::NullableDescriptor {
                boundary_name,
                api_name,
            } = parameter.helper.as_ref()?
            else {
                return None;
            };
            Some((
                parameter.name.clone(),
                parameter.expression.clone(),
                boundary_name.clone(),
                api_name.clone(),
            ))
        })
        .collect::<Vec<_>>();
    let mut lowered_args = boundary_args.to_vec();
    render_operation_nullable_descriptor_branches(
        out,
        interface,
        function,
        return_type,
        result_class,
        needs,
        &nullable_descriptors,
        0,
        &mut lowered_args,
        "    ",
    )?;
    out.push_str("  }\n\n");
    if let Some(default_variant) = default_variant {
        let mut call_args = vec![format!("this.{}", interface.raw_field)];
        call_args.extend(boundary_args.iter().cloned());
        let null_call_args = call_args
            .iter()
            .map(|argument| {
                if argument == &default_variant.descriptor_expression {
                    "null".to_owned()
                } else {
                    argument.clone()
                }
            })
            .collect::<Vec<_>>();
        let null_call = format!("{function}({})", null_call_args.join(", "));
        out.push_str(&format!("  {}(): {return_type} {{\n", default_variant.name));
        guard.emit(out, &default_variant.name, [], &guard.failure(return_type));
        render_operation_result(out, &null_call, return_type, result_class, needs, "    ");
        out.push_str("  }\n\n");
    }
    Ok(())
}

/// Renders the nested null branches of an operation's nullable descriptor parameters.
///
/// The function recurses once per such parameter, so every combination of null and present
/// reaches its own call. Each parameter's expression must match exactly one call argument.
#[allow(clippy::too_many_arguments)]
fn render_operation_nullable_descriptor_branches(
    out: &mut String,
    interface: &InterfacePlan,
    function: &str,
    return_type: &str,
    result_class: Option<&str>,
    needs: &BTreeMap<&str, bool>,
    nullable_descriptors: &[(String, String, String, String)],
    index: usize,
    boundary_args: &mut [String],
    indent: &str,
) -> Result<(), ApiPolicyError> {
    if let Some((name, expression, boundary_name, api_name)) = nullable_descriptors.get(index) {
        let matching = boundary_args
            .iter()
            .enumerate()
            .filter_map(|(index, argument)| (argument == expression).then_some(index))
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return Err(ApiPolicyError::Invalid {
                entry: format!("{}.argument.{name}", interface.name),
                message: format!(
                    "nullable descriptor `{api_name}` lowering to `{boundary_name}` matched {} mirror call arguments, expected one",
                    matching.len()
                ),
            });
        }
        let argument_index = *matching.first().ok_or_else(|| {
            internal(
                "api::render_operation_nullable_descriptor_branches",
                "missing matched argument",
            )
        })?;
        out.push_str(&format!("{indent}if ({name} == null) {{\n"));
        *boundary_args.get_mut(argument_index).ok_or_else(|| {
            internal(
                "api::render_operation_nullable_descriptor_branches",
                "missing boundary argument",
            )
        })? = "null".to_owned();
        render_operation_nullable_descriptor_branches(
            out,
            interface,
            function,
            return_type,
            result_class,
            needs,
            nullable_descriptors,
            index + 1,
            boundary_args,
            &format!("{indent}  "),
        )?;
        out.push_str(&format!("{indent}}}\n"));
        *boundary_args.get_mut(argument_index).ok_or_else(|| {
            internal(
                "api::render_operation_nullable_descriptor_branches",
                "missing boundary argument",
            )
        })? = expression.clone();
        return render_operation_nullable_descriptor_branches(
            out,
            interface,
            function,
            return_type,
            result_class,
            needs,
            nullable_descriptors,
            index + 1,
            boundary_args,
            indent,
        );
    }
    let mut call_args = vec![format!("this.{}", interface.raw_field)];
    call_args.extend(boundary_args.iter().cloned());
    let call = format!("{function}({})", call_args.join(", "));
    render_operation_result(out, &call, return_type, result_class, needs, indent);
    Ok(())
}

/// Renders the return statement of one operation call.
///
/// A wrapper result constructs its class, and passes the instance first when that class needs
/// it. A `void` call inside a branch also returns, so the branch never falls through.
fn render_operation_result(
    out: &mut String,
    call: &str,
    return_type: &str,
    result_class: Option<&str>,
    needs: &BTreeMap<&str, bool>,
    indent: &str,
) {
    if let Some(result) = result_class {
        let constructed = if needs.get(result).copied().unwrap_or(false) {
            format!("new {result}(this.instance, {call})")
        } else {
            format!("new {result}({call})")
        };
        out.push_str(&format!("{indent}return {constructed};\n"));
    } else if return_type == "void" {
        out.push_str(&format!("{indent}{call};\n"));
        if indent != "    " {
            out.push_str(&format!("{indent}return;\n"));
        }
    } else {
        out.push_str(&format!("{indent}return {call};\n"));
    }
}

/// Renders one parameter declaration, with its default when the plan carries one.
fn render_method_param(param: &MethodParamPlan) -> String {
    match &param.default {
        Some(default) => format!("{}: {} = {default}", param.name, param.api_type),
        None => format!("{}: {}", param.name, param.api_type),
    }
}

/// The public field that holds one wrapper's boundary handle (J13).
fn raw_field_for_api(api: &str, policy: &ApiSection) -> String {
    if api == policy.singleton_interface {
        lower_first(&policy.singleton_boundary)
    } else {
        lower_first(api.trim_start_matches("GPU"))
    }
}

fn lower_first(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
    }
}

/// Builds the `internal:` API error that reports a broken generator invariant.
///
/// `site` names the function that found the defect. The error reaches the driver as a policy
/// error, so no generator path panics.
fn internal(site: &str, what: impl std::fmt::Display) -> ApiPolicyError {
    ApiPolicyError::Invalid {
        entry: site.to_owned(),
        message: format!("internal: {site}: {what}"),
    }
}

#[cfg(test)]
mod usage_tests;
