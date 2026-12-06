//! J20 adds companion descriptors and operations to the same emission plans as IDL items.
use super::*;
use crate::patterns::subpass::{records, COMMANDS, CREATES, HANDLES};
use crate::plan::DescriptorFieldKind as K;

pub(super) fn validate_policy(policy: &ApiSection) -> Result<(), ApiPolicyError> {
    let mut required = BTreeSet::from([
        "GPUSubpassDependencyType".to_owned(),
        "GPUBindGroupLayoutEntry.inputAttachment".into(),
    ]);
    for record in records() {
        let name = format!("GPU{}", naming::pascal(&record.source));
        required.insert(name.clone());
        required.extend(
            record
                .fields
                .iter()
                .map(|f| format!("{name}.{}", naming::camel(&f.name))),
        );
    }
    for handle in HANDLES {
        let name = format!("GPU{}", naming::pascal(handle));
        required.insert(name.clone());
        required.insert(format!("{name}.dispose"));
        required.insert(format!("{name}.disposed"));
    }
    required.extend(COMMANDS.map(|c| format!("GPUSubpassRenderPassEncoder.{}", naming::camel(c))));
    required.extend(CREATES.map(|(owner, method, _, _)| {
        format!("GPU{}.{}", naming::pascal(owner), naming::camel(method))
    }));
    let mut seen = BTreeSet::new();
    for row in &policy.subpass {
        if !seen.insert(&row.name) {
            return Err(ApiPolicyError::Duplicate {
                entry: row.name.clone(),
            });
        }
        if !required.remove(&row.name) {
            return Err(unknown(&row.name));
        }
        if row.reason.trim().is_empty() {
            return Err(ApiPolicyError::Invalid {
                entry: row.name.clone(),
                message: "empty reason".into(),
            });
        }
    }
    if let Some(construct) = required.into_iter().next() {
        return Err(ApiPolicyError::Unpoliced { construct });
    }
    Ok(())
}

pub(super) fn input_field(
    boundary_fields: &[MirrorField],
) -> Result<DescriptorFieldPlan, ApiPolicyError> {
    let input = boundary_fields
        .iter()
        .find(|field| field.name == "inputAttachment")
        .ok_or_else(|| unknown("mirror.SubscriptTypegpuBindGroupLayoutEntry.inputAttachment"))?;
    if input.ty != "SubscriptTypegpuInputAttachmentBindingLayout | null" {
        return Err(ApiPolicyError::Invalid {
            entry: "mirror.SubscriptTypegpuBindGroupLayoutEntry.inputAttachment".into(),
            message: "expected nullable input attachment layout".into(),
        });
    }
    Ok(DescriptorFieldPlan {
        name: "inputAttachment".into(),
        ty: "GPUInputAttachmentBindingLayout | null".into(),
        required: false,
        default: Some("null".into()),
        conversion: DescriptorFieldConversion::NullableDescriptor {
            boundary_name: "SubscriptTypegpuInputAttachmentBindingLayout".into(),
        },
    })
}

pub(super) fn add_descriptors(
    mirror: &MirrorModel,
    descriptors: &mut Vec<DescriptorPlan>,
) -> Result<(), ApiPolicyError> {
    use DescriptorFieldConversion as C;
    for shape in records() {
        let boundary_name = shape.subscript_typegpu_struct;
        let name = format!("GPU{}", naming::pascal(&shape.source));
        let boundary_fields = mirror
            .classes
            .get(&boundary_name)
            .ok_or_else(|| unknown(&boundary_name))?
            .clone();
        let mut fields = Vec::new();
        for (native, wire) in shape.fields.iter().zip(&boundary_fields) {
            let field = naming::camel(&native.name);
            if wire.name != field {
                return Err(unknown(&format!("mirror.{boundary_name}.{field}")));
            }
            let boundary =
                naming::subscript_typegpu_type(native.named_type.as_deref().unwrap_or_default());
            let expected = match native.kind {
                K::Enum | K::Object if native.nullable => format!("{boundary} | null"),
                K::Enum | K::Object | K::Struct => boundary.clone(),
                K::StructArray => format!("{boundary}[]"),
                K::StructPointer => format!("{boundary} | null"),
                K::StringView => "string".into(),
                K::U32 => "u32".into(),
                K::U32Array => "u32[]".into(),
                K::Bool => "boolean".into(),
                K::F32 => "f32".into(),
                _ => return Err(unknown(&format!("{name}.{field}"))),
            };
            if wire.ty != expected {
                return Err(ApiPolicyError::Invalid {
                    entry: format!("mirror.{boundary_name}.{field}"),
                    message: format!("expected `{expected}`, found `{}`", wire.ty),
                });
            }
            // For common render-pass fields retain their exact API defaults and conversions.
            let ordinary = match shape.source.as_str() {
                "subpass_color_attachment" => Some("GPURenderPassColorAttachment"),
                "subpass_depth_stencil_attachment" => Some("GPURenderPassDepthStencilAttachment"),
                _ => None,
            };
            if let Some(ordinary) = ordinary {
                let standard = descriptors
                    .iter()
                    .find(|d| d.name == ordinary)
                    .and_then(|d| d.fields.iter().find(|f| f.name == field))
                    .ok_or_else(|| unknown(&format!("{ordinary}.{field}")))?;
                fields.push(standard.clone());
                continue;
            }
            let suffix = naming::pascal(native.named_type.as_deref().unwrap_or_default());
            let public = format!("GPU{suffix}");
            let (ty, conversion) = match native.kind {
                K::Enum => (public, C::Enum),
                K::Object => (public, C::Handle(lower_first(&suffix))),
                K::Struct => (public, C::Descriptor(boundary)),
                K::StructArray => (format!("{public}[]"), C::DescriptorArray(boundary)),
                K::StructPointer => (
                    format!("{public} | null"),
                    C::NullableDescriptor {
                        boundary_name: boundary,
                    },
                ),
                _ if field == "dependencyType" => {
                    ("GPUSubpassDependencyType".into(), C::DependencyType)
                }
                _ => (wire.ty.clone(), C::Direct),
            };
            let default = match field.as_str() {
                "sampleType" => Some("\"float\""),
                "sampleCount" => Some("1"),
                "multisampled" | "usesDepthStencil" => Some("false"),
                "byRegion" => Some("true"),
                "label" => Some("\"\""),
                "inputAttachments" | "dependencies" => Some("[]"),
                "depthStencilAttachment" => Some("null"),
                _ => None,
            };
            fields.push(DescriptorFieldPlan {
                name: field,
                ty,
                conversion,
                required: default.is_none(),
                default: default.map(str::to_owned),
            });
        }
        if fields.len() != boundary_fields.len() || fields.len() != shape.fields.len() {
            return Err(unknown(&format!("mirror.{boundary_name}.fields")));
        }
        descriptors.push(DescriptorPlan {
            idl_name: name.clone(),
            idl_type: name.clone(),
            idl_aliases: vec![],
            name,
            boundary_name,
            public_only: false,
            fields,
            boundary_fields,
            boundary_defaults: BTreeMap::new(),
            nested_boundaries: vec![],
        });
    }
    Ok(())
}

fn param(name: &str, api_type: String, expression: String) -> MethodParamPlan {
    MethodParamPlan {
        name: name.into(),
        api_type,
        expression,
        default: None,
        helper: None,
    }
}

fn validate_export(
    mirror: &MirrorModel,
    name: &str,
    params: &[String],
    result: &str,
) -> Result<(), ApiPolicyError> {
    let function = mirror
        .functions
        .get(name)
        .ok_or_else(|| unknown(&format!("mirror.{name}")))?;
    validate_parameter_types(function, params)?;
    if function.return_type != result {
        return Err(ApiPolicyError::Invalid {
            entry: format!("mirror.{name}"),
            message: format!("expected return type `{result}`"),
        });
    }
    Ok(())
}

pub(super) fn add_interfaces(
    mirror: &MirrorModel,
    interfaces: &mut Vec<InterfacePlan>,
) -> Result<(), ApiPolicyError> {
    let ordinary = interfaces
        .iter()
        .find(|i| i.name == "GPURenderPassEncoder")
        .ok_or_else(|| unknown("GPURenderPassEncoder"))?;
    let mut commands = Vec::new();
    for command in COMMANDS {
        let name = naming::camel(command);
        let sibling = if command == "next_subpass" {
            "end"
        } else {
            &name
        };
        let mut method = ordinary
            .methods
            .iter()
            .find(|m| matches!(m, MethodPlan::Operation { name, .. } if name == sibling))
            .ok_or_else(|| unknown(sibling))?
            .clone();
        if let MethodPlan::Operation {
            name: target,
            function,
            ..
        } = &mut method
        {
            let standard = mirror
                .functions
                .get(function)
                .ok_or_else(|| unknown(function))?;
            let mut params = vec!["SubscriptTypegpuSubpassRenderPassEncoder".into()];
            params.extend(standard.params.iter().skip(1).map(|p| p.ty.clone()));
            *target = name;
            *function = naming::subscript_typegpu_method("subpass_render_pass_encoder", command);
            validate_export(mirror, function, &params, "void")?;
        }
        commands.push(method);
    }
    for handle in HANDLES {
        let boundary = naming::pascal(handle);
        validate_handle(mirror, &boundary)?;
        interfaces.push(InterfacePlan {
            name: format!("GPU{boundary}"),
            raw_field: lower_first(&boundary),
            boundary,
            methods: if handle == "subpass_render_pass_encoder" {
                std::mem::take(&mut commands)
            } else {
                vec![]
            },
            needs_instance: false,
            supports_borrow: false,
        });
    }
    for (owner, method, descriptor, result) in CREATES {
        let function = naming::subscript_typegpu_method(owner, method);
        let mut expected = vec![
            naming::subscript_typegpu_type(owner),
            format!("{} | null", naming::subscript_typegpu_type(descriptor)),
        ];
        if result == "render_pipeline" {
            expected.extend(["SubscriptTypegpuSubpassPassLayout".into(), "u32".into()]);
        }
        validate_export(
            mirror,
            &function,
            &expected,
            &naming::subscript_typegpu_type(result),
        )?;
        let owner = format!("GPU{}", naming::pascal(owner));
        let interface = interfaces
            .iter_mut()
            .find(|i| i.name == owner)
            .ok_or_else(|| unknown(&owner))?;
        let desc = naming::pascal(descriptor);
        let mut params = vec![param(
            "descriptor",
            format!("GPU{desc}"),
            format!("toSubscriptTypegpu{desc}(descriptor)"),
        )];
        if result == "render_pipeline" {
            params.push(param(
                "passLayout",
                "GPUSubpassPassLayout".into(),
                "passLayout.subpassPassLayout".into(),
            ));
            params.push(param("subpassIndex", "u32".into(), "subpassIndex".into()));
        }
        let result_class = format!("GPU{}", naming::pascal(result));
        interface.methods.push(MethodPlan::Operation {
            name: naming::camel(method),
            function,
            call_args: params.iter().map(|p| p.expression.clone()).collect(),
            params,
            return_type: result_class.clone(),
            result_class: Some(result_class),
            default_variant: None,
        });
    }
    Ok(())
}

pub(super) const DEPENDENCY_TYPE: &str = r#"export type GPUSubpassDependencyType = "color-to-input" | "depth-to-input" | "color-depth-to-input";

function toSubpassDependencyType(value: GPUSubpassDependencyType): u32 {
  if (value == "color-to-input") return 0;
  if (value == "depth-to-input") return 1;
  return 2;
}

"#;
