//! Lists the general skills and kinds of task, so that a new text is only a new file.
use std::{env, fs, path::Path};

fn main() -> std::io::Result<()> {
    let root = env::var("CARGO_MANIFEST_DIR").expect("Cargo sets this");
    let mut code = String::new();
    for (name, folder) in [
        ("SKILLS", "src/templates/skills"),
        ("KINDS", "src/templates/kinds"),
    ] {
        println!("cargo::rerun-if-changed={folder}");
        let files = fs::read_dir(Path::new(&root).join(folder))?;
        let mut files: Vec<_> = files.flatten().map(|f| f.path()).collect();
        files.retain(|f| f.extension().is_some_and(|e| e == "txt"));
        files.sort();
        code += &format!("const {name}: &[(&str, &str)] = &[\n");
        for file in files {
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            code += &format!("    ({stem:?}, include_str!({file:?})),\n");
        }
        code += "];\n";
    }
    let out = env::var("OUT_DIR").expect("Cargo sets this");
    fs::write(Path::new(&out).join("texts.rs"), code)
}
