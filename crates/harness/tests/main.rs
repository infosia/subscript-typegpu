use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod api;
mod authored_spelling;
mod backend;
mod c_layout;
mod coverage;
mod differential;
mod docs;
mod file_module;
#[cfg(unix)]
mod gate;
mod generated_wgsl;
mod library;
mod live;
mod pixel_colors;
mod rejections;
mod runtime;
mod scopes;
mod ship_archives;
mod ship_session;
mod ship_sources;
mod simulate;
mod suite_structure;
mod trap_output;
mod traps;
mod uniformity;
mod wgsl_goldens;
mod window;

// Re-pin with specs/subscript-typegpu-project-plan.md section 5,
// "The substrate generator".
const FACADE_EXPORT_COUNT: usize = 200;

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("harness crate is under the repository root")
        .to_path_buf()
}

fn collect_ts_files(directory: &Path, recursive: bool, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("read {}: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("read source entry").path();
        if recursive && path.is_dir() {
            collect_ts_files(&path, true, files);
        } else if path.is_file() && path.extension() == Some(std::ffi::OsStr::new("ts")) {
            files.push(path);
        }
    }
}

fn generated_exports() -> BTreeSet<String> {
    let path = repository_root().join("crates/facade/src/generated.rs");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let mut names = BTreeSet::new();
    let mut saw_no_mangle = false;
    for line in source.lines() {
        let line = line.trim();
        if line == "#[no_mangle]" {
            saw_no_mangle = true;
            continue;
        }
        if !saw_no_mangle || line.is_empty() {
            continue;
        }
        let Some(signature) = line.strip_prefix("pub extern \"C\" fn ") else {
            saw_no_mangle = false;
            continue;
        };
        saw_no_mangle = false;
        let name = signature
            .split_once('(')
            .map_or(signature, |(name, _)| name)
            .trim();
        if name.starts_with("subscript_typegpu_") {
            names.insert(name.to_owned());
        }
    }
    names
}

#[test]
fn facade_symbol_table_matches_no_mangle_exports() {
    let exports = generated_exports();
    let table = subscript_typegpu_harness::native_symbols_generated::facade_symbols()
        .into_iter()
        .map(|(name, _)| name)
        .collect::<BTreeSet<_>>();
    if let Some(name) = exports.difference(&table).next() {
        panic!("facade export missing from symbol table: {name}");
    }
    if let Some(name) = table.difference(&exports).next() {
        panic!("symbol table name missing from facade exports: {name}");
    }
}
