use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use subscript_typegpu_harness::{generated_wgsl, run_on_compiler_stack, run_program_pool};

use crate::{repository_root, wgsl_goldens::pipeline_programs};

fn committed_paths(program: &Path) -> BTreeSet<PathBuf> {
    let root = repository_root();
    let directory = root.join("programs");
    let sources = subscript_typegpu_gen::load_program_files(&root.join("lib"), program)
        .expect("load the program's modules");
    let modules: BTreeSet<_> = sources
        .into_iter()
        .map(|file| directory.join(file.name))
        .collect();
    let directories: BTreeSet<_> = modules.iter().filter_map(|path| path.parent()).collect();
    let mut paths = BTreeSet::new();
    for parent in directories {
        for entry in std::fs::read_dir(parent).expect("read module directory") {
            let path = entry.expect("read module directory entry").path();
            if path.extension().is_some_and(|ext| ext == "wgsl")
                && modules.contains(&path.with_extension("").with_extension("ts"))
            {
                paths.insert(
                    path.strip_prefix(&directory)
                        .expect("relative golden path")
                        .to_owned(),
                );
            }
        }
    }
    paths
}

#[test]
fn every_program_returns_its_committed_goldens() {
    let programs = pipeline_programs();
    assert!(!programs.is_empty());
    let counts = run_program_pool(programs, |program| {
        let program = program.to_owned();
        run_on_compiler_stack(move || {
            let files = generated_wgsl(&program).expect("generate WGSL");
            let expected = committed_paths(&program);
            let paths: BTreeSet<_> = files.iter().map(|(path, _)| path.clone()).collect();
            assert_eq!(paths, expected, "WGSL paths differ. Run tools/regen.sh");
            assert_eq!(paths.len(), files.len(), "duplicate WGSL path");
            for (path, text) in files {
                let golden = repository_root().join("programs").join(path);
                let bytes = std::fs::read(&golden).expect("read WGSL golden");
                assert!(
                    text.as_bytes() == bytes,
                    "{} differs. Run tools/regen.sh",
                    golden.display()
                );
            }
            paths.len()
        })
        .expect("compiler thread")
    })
    .expect("compare generated WGSL");
    let compared: usize = counts.into_iter().map(|(_, count)| count).sum();
    assert!(compared > 0, "no WGSL files compared");
}

#[test]
fn rejected_program_returns_rendered_diagnostic() {
    let fixture =
        repository_root().join("crates/typegpu-gen/tests/fixtures/reject/k1-not-named.ts");
    let source = std::fs::read_to_string(&fixture).expect("read rejection fixture");
    let rule = source
        .lines()
        .find_map(|line| line.strip_prefix("// expected-rule: "))
        .expect("expected-rule header");
    let error = run_on_compiler_stack(move || generated_wgsl(&fixture))
        .expect("compiler thread")
        .expect_err("generator must reject the unnamed kernel");
    assert!(error.contains(&format!(": {rule}:")), "{error}");
}
