//! Generates the version models from the annotations of the model.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The model: this file and all `.rs` files below `MODEL_DIR`.
const MODEL: &str = "src/model.rs";
const MODEL_DIR: &str = "src/model";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo::rerun-if-changed={MODEL}");
    println!("cargo::rerun-if-changed={MODEL_DIR}");
    let mut paths = vec![PathBuf::from(MODEL)];
    collect(Path::new(MODEL_DIR), &mut paths)?;
    paths[1..].sort();
    let mut sources = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path)?;
        sources.push((path.to_string_lossy().into_owned(), text));
    }
    let sources: Vec<(&str, &str)> = sources
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    let code = bimrails_gaeb_codegen::generate(&sources)?;
    let out = PathBuf::from(env::var("OUT_DIR")?).join("generated.rs");
    fs::write(out, code)?;
    Ok(())
}

/// Adds the `.rs` files below `dir` to `paths`.
fn collect(dir: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, paths)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            paths.push(path);
        }
    }
    Ok(())
}
