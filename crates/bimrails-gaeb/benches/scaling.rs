//! Native baseline for the Python binding overhead.
use bimrails_gaeb::{Document, Schema};
use std::io::{self, Seek, Write};
use std::time::{Duration, Instant};
use std::{env, fs, hint::black_box};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn time<T>(name: &str, mut operation: impl FnMut() -> Result<T>) -> Result<()> {
    for _ in 0..9 {
        let start = Instant::now();
        let mut calls = 0;
        while calls < 3 || start.elapsed() < Duration::from_millis(40) {
            black_box(operation()?);
            calls += 1;
        }
        let nanos = start.elapsed().as_nanos() / calls;
        writeln!(io::stdout(), "{name} {nanos}")?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let schema = Schema::compile(env::var("GAEB_SCHEMA")?)?;
    let raw = fs::read(env::var("GAEB_INPUT")?)?;
    let doc = Document::read(&raw);
    let other = Document::read(&fs::read(env::var("GAEB_OTHER")?)?);
    let path = env::var("GAEB_OUTPUT")?;
    let mut file = fs::File::create(&path)?;
    time("read", || Ok(Document::read(&raw)))?;
    time("schema", || Ok(schema.validate(&doc)))?;
    time("rules", || Ok(doc.check_rules()?))?;
    time("differences", || Ok(doc.differences(&other)?))?;
    time("to_bytes", || Ok(doc.to_bytes()))?;
    time("write", || {
        file.rewind()?;
        file.write_all(&doc.to_bytes())?;
        Ok(())
    })?;
    drop(file);
    time("save", || Ok(fs::write(&path, doc.to_bytes())?))?;
    Ok(())
}
