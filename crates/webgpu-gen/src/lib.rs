//! Byte-stable facade and API generators. The facade stage joins
//! `webgpu.yml` with policy. The API stage joins extracted GPUWeb IDL,
//! the generated facade mirror, and API policy. Both stages enforce
//! two-way policy validation and regeneration gates.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented,
    clippy::indexing_slicing
)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod api;
mod api_model;
mod emit_forward;
mod emit_header;
mod emit_rust;
mod idl;
mod model;
mod naming;
mod native_symbols;
mod patterns;
mod plan;
mod policy;
mod surface;

use std::collections::BTreeSet;
use std::fmt;

pub use api::{generate_api, ApiError, ApiPolicyError, CEnumAlias, GeneratedApi};
pub use idl::{extract_gpuweb_idl, ExtractedIdl, NamespaceConstant};
pub use policy::PolicyError;

/// Pinned GPUWeb source files whose `script type=idl` blocks form the API model.
pub const GPUWEB_IDL_INPUTS: [&str; 2] = [
    "third_party/gpuweb/spec/index.bs",
    "third_party/gpuweb/spec/sections/copies.bs",
];

/// The generated facade artifacts, as exact file bytes.
#[derive(Debug)]
pub struct Generated {
    /// `facade/subscript-typegpu.h` content.
    pub header: String,
    /// `facade/src/generated.rs` content.
    pub rust: String,
    /// Rust-only surface types and dynamically resolved function table.
    pub surface: String,
    /// Harness facade symbol table content.
    pub native_symbols: String,
    /// Harness C facade forwarder content.
    pub forward: String,
    /// Facade export names in declaration order.
    pub export_names: Vec<String>,
    /// CEnum aliases derived directly from policy and yml.
    pub cenum_aliases: Vec<CEnumAlias>,
}

/// Generation failure: an input parse error or a policy error.
#[derive(Debug)]
pub enum Error {
    /// `webgpu.yml` did not parse into the model.
    Yaml(serde_yaml::Error),
    /// `policy.toml` did not parse into the policy schema.
    Toml(toml::de::Error),
    /// The two-way validation failed (F18).
    Policy(PolicyError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Yaml(e) => write!(f, "webgpu.yml: {e}"),
            Error::Toml(e) => write!(f, "policy.toml: {e}"),
            Error::Policy(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<PolicyError> for Error {
    fn from(e: PolicyError) -> Self {
        Error::Policy(e)
    }
}

/// Collects the `[[export_exclude]]` names after it validates each row two ways (F22).
///
/// The function returns `PolicyError::Invalid` for an empty reason, `PolicyError::Unknown` for a
/// name the plan does not export, and `PolicyError::Duplicate` for a repeated name.
fn export_exclusions(
    policy: &policy::Policy,
    plan: &plan::Plan,
) -> Result<BTreeSet<String>, Error> {
    let exports = native_symbols::export_names(plan)
        .into_iter()
        .collect::<BTreeSet<_>>();
    let mut excluded = BTreeSet::new();
    for row in &policy.export_exclude {
        if row.reason.trim().is_empty() {
            return Err(Error::Policy(PolicyError::Invalid {
                entry: row.name.clone(),
                message: "export exclusion requires a reason".to_owned(),
            }));
        }
        if !exports.contains(&row.name) {
            return Err(Error::Policy(PolicyError::Unknown {
                entry: row.name.clone(),
            }));
        }
        if !excluded.insert(row.name.clone()) {
            return Err(Error::Policy(PolicyError::Duplicate {
                entry: row.name.clone(),
            }));
        }
    }
    Ok(excluded)
}

/// Drops the C declaration of every excluded export from the header text (F22).
///
/// The filter matches a declaration by the ` <name>(` spelling. It then collapses each run of
/// blank lines that the removal leaves, so the header stays byte-stable.
fn filter_header_exports(mut header: String, excluded: &BTreeSet<String>) -> String {
    if excluded.is_empty() {
        return header;
    }
    let retained = header
        .lines()
        .filter(|line| {
            !excluded
                .iter()
                .any(|name| line.contains(&format!(" {name}(")))
        })
        .collect::<Vec<_>>();
    let mut lines: Vec<&str> = Vec::with_capacity(retained.len());
    for line in retained {
        if line.is_empty() && lines.last().is_some_and(|previous| previous.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    header = lines.join("\n");
    header.push('\n');
    header
}

/// Finds the byte range of one generated `extern "C"` export inside the Rust output.
///
/// The range starts at the export's first doc-comment line. An export without a doc comment
/// starts at `#[no_mangle]`. The range ends after the closing brace and the blank lines that
/// follow it. The brace scan skips string literals and character literals, so a brace inside a
/// generated string never ends the body. A source without such an export gives `None`.
fn rust_export_range(source: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let marker = format!("pub extern \"C\" fn {name}(");
    let signature = source.find(&marker)?;
    let prefix = source.get(..signature)?;
    let start = prefix
        .rfind("\n///")
        .map_or_else(|| prefix.rfind("#[no_mangle]"), |offset| Some(offset + 1))?;
    let open = source.get(signature..)?.find('{')? + signature;
    let bytes = source.as_bytes();
    let mut depth = 0usize;
    let mut index = open;
    let mut string = false;
    let mut character = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = *bytes.get(index)?;
        if escaped {
            escaped = false;
        } else if string {
            match byte {
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
        } else if character {
            match byte {
                b'\\' => escaped = true,
                b'\'' => character = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => string = true,
                b'\'' => character = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        let mut end = index + 1;
                        while bytes.get(end) == Some(&b'\n') {
                            end += 1;
                        }
                        return Some(start..end);
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    None
}

/// Deletes every excluded export from the generated Rust source (F22).
///
/// The function returns an `internal:` error when an excluded name has no generated function.
/// `export_exclusions` already proved that the name is an export, so absence is a generator bug.
fn filter_rust_exports(mut rust: String, excluded: &BTreeSet<String>) -> Result<String, Error> {
    for name in excluded {
        let range = rust_export_range(&rust, name).ok_or_else(|| {
            Error::Policy(PolicyError::Invalid {
                entry: name.clone(),
                message:
                    "internal: filter_rust_exports: excluded export has no generated Rust function"
                        .to_owned(),
            })
        })?;
        rust.replace_range(range, "");
    }
    Ok(rust)
}

/// Generates the facade artifacts from yml + policy text, byte-stably.
pub fn generate(yml_text: &str, policy_text: &str) -> Result<Generated, Error> {
    let yml: model::Yml = serde_yaml::from_str(yml_text).map_err(Error::Yaml)?;
    let policy: policy::Policy = toml::from_str(policy_text).map_err(Error::Toml)?;
    // F23: the surface family is Rust-only. It never enters the header, the mirror, or the
    // symbol table, so it renders from the yml before the export plan exists.
    let surface = surface::render(&yml, &policy)?;
    let plan = plan::build(&yml, &policy)?;
    let excluded_exports = export_exclusions(&policy, &plan)?;
    // The CEnum alias list comes from policy and yml alone, so the facade stage needs no mirror.
    let cenum_aliases = policy
        .api
        .as_ref()
        .map(|api| {
            api.enums
                .iter()
                .map(|public_name| CEnumAlias {
                    boundary_name: format!(
                        "SubscriptTypegpu{}",
                        public_name.strip_prefix("GPU").unwrap_or(public_name)
                    ),
                    public_name: public_name.clone(),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // A stale `[api] enums` row puts a `@subscript-cenum` directive in the header with no typedef
    // behind it. Each alias must name exactly one emitted enum typedef.
    for alias in &cenum_aliases {
        let matches = plan
            .const_sets
            .iter()
            .filter(|set| {
                matches!(set.kind, plan::ConstKind::Enum)
                    && naming::subscript_typegpu_type(&set.name) == alias.boundary_name
            })
            .count();
        if matches != 1 {
            return Err(Error::Policy(PolicyError::Invalid {
                entry: alias.public_name.clone(),
                message: format!(
                    "CEnum alias `{}` names {matches} emitted enum typedefs",
                    alias.boundary_name
                ),
            }));
        }
    }
    let rust = filter_rust_exports(
        emit_rust::render(&plan, &excluded_exports)?,
        &excluded_exports,
    )?;
    let symbols = native_symbols::render(&plan, &rust, &excluded_exports)?;
    let header = filter_header_exports(
        emit_header::render(&plan, &cenum_aliases)?,
        &excluded_exports,
    );
    let forward = emit_forward::render(&header, &symbols.names)?;
    Ok(Generated {
        header,
        rust,
        surface,
        native_symbols: symbols.source,
        forward,
        export_names: symbols.names,
        cenum_aliases,
    })
}

/// Builds the `internal:` policy error that reports a broken generator invariant.
///
/// `site` names the function that found the defect. `what` states the invariant. The error
/// reaches the driver as a policy error, so no generator path panics.
pub(crate) fn internal(site: &str, what: impl std::fmt::Display) -> policy::PolicyError {
    policy::PolicyError::Invalid {
        entry: site.to_owned(),
        message: format!("internal: {site}: {what}"),
    }
}
