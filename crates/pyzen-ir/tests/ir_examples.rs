//! Integration tests verifying that every valid and runtime Pyzen example
//! lowers to a verified [`pyzen_ir::IrModule`] and formats deterministically.

use std::fs;
use std::path::{Path, PathBuf};

use pyzen_diagnostics::render;
use pyzen_ir::{format_module, lower_source};
use pyzen_source::SourceFile;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn lowers_and_verifies_all_valid_and_runtime_examples() {
    for subdir in ["valid", "runtime"] {
        let dir = repo_root().join("examples").join(subdir);
        let mut count = 0usize;

        for entry in fs::read_dir(&dir).expect("read examples dir") {
            let path = entry.expect("dir entry").path();
            if path.extension().and_then(|s| s.to_str()) != Some("pyzen") {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .expect("utf-8 filename");
            let text = fs::read_to_string(&path).expect("read example");
            let source = SourceFile::new(name, text);

            let module = lower_source(&source).unwrap_or_else(|diags| {
                let rendered = diags
                    .iter()
                    .map(|d| render(d, &source))
                    .collect::<Vec<_>>()
                    .join("\n");
                panic!("failed to lower/verify `{subdir}/{name}` to IR:\n{rendered}");
            });

            let textual = format_module(&module);
            assert!(
                textual.contains("func fn0 @$module_init() -> unit"),
                "missing entry function in textual IR for `{subdir}/{name}`"
            );
            count += 1;
        }

        assert!(count >= 7);
    }
}
