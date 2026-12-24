use std::fs;
use std::path::{Path, PathBuf};

// Resolves the crate-local `src/` directory independent of the test working directory.
fn src_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

// Recursively collects files so source-scan tests cover nested modules.
fn gather_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).expect("must read directory");
    for entry in entries {
        let entry = entry.expect("must read entry");
        let path = entry.path();
        if path.is_dir() {
            files.extend(gather_files(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn source_outside_runner_has_no_spawn_calls() {
    let pattern = ["Command", "::"].concat();
    let exempt_runner = src_dir().join("process/runner.rs");

    for file in gather_files(&src_dir()) {
        if file.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        if file == exempt_runner {
            continue;
        }

        let source = fs::read_to_string(&file).expect("must read source file");
        assert!(
            !source.contains(&pattern),
            "spawn call marker found in {}",
            file.display()
        );
    }
}

#[test]
fn runner_source_has_no_terminal_writes() {
    let forbidden = ["print!", "println!", "eprint!", "eprintln!"];

    for file in gather_files(&src_dir().join("process")) {
        let source = fs::read_to_string(&file).expect("must read runner source file");
        for token in forbidden {
            assert!(
                !source.contains(token),
                "forbidden token found: {token} in {}",
                file.display()
            );
        }
    }
}
