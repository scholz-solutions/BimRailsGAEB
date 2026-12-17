//! Time reading, checking, comparing and writing one bill through the public API.
//!
//! `verification/test_scaling.py` runs this on official bills and on their
//! 100-fold copies and times the same operations through the Python bindings.
//!
//! ```text
//! cargo run --release --features libxml --example scaling -- \
//!     <xsd> <document> <other> <output> <samples>
//! ```
//!
//! Prints one line per operation: name and median nanoseconds per call.

use bimrails_gaeb::{Document, Schema};
use std::io::{self, Write};
use std::time::Instant;
use std::{env, fs, hint::black_box, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Larger than the last-level cache of current desktop and server CPUs.
const EVICT_BYTES: usize = 256 << 20;
const CACHE_LINE: usize = 64;

/// Median of single calls, each started with cold CPU caches, after one
/// warm-up call. Must match `measure` in `verification/test_scaling.py`.
fn measure<T>(samples: usize, mut operation: impl FnMut() -> Result<T>) -> Result<u128> {
    let mut scratch = vec![0_u8; EVICT_BYTES];
    black_box(operation()?);
    let mut times = Vec::with_capacity(samples);
    for mark in (1..=u8::MAX).cycle().take(samples) {
        // Touch every cache line, so no call profits from data an earlier
        // call left in the cache. Only the small bill would fit there.
        for byte in scratch.iter_mut().step_by(CACHE_LINE) {
            *byte = mark;
        }
        black_box(&scratch);
        let start = Instant::now();
        black_box(operation()?);
        times.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    times
        .get(samples / 2)
        .copied()
        .ok_or_else(|| "at least one sample is required".into())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut next = || {
        args.next()
            .ok_or("usage: <xsd> <document> <other> <output> <samples>")
    };
    let schema = Schema::compile(next()?)?;
    let raw = fs::read(next()?)?;
    let other = Document::read(&fs::read(next()?)?);
    let output = PathBuf::from(next()?);
    let samples: usize = next()?
        .to_str()
        .ok_or("samples must be a number")?
        .parse()?;

    let doc = Document::read(&raw);
    let mut out = io::stdout().lock();
    let mut report = |name: &str, nanos: u128| writeln!(out, "{name}\t{nanos}");
    report("read", measure(samples, || Ok(Document::read(&raw)))?)?;
    report("schema", measure(samples, || Ok(schema.validate(&doc)))?)?;
    report("rules", measure(samples, || Ok(doc.check_rules()?))?)?;
    report(
        "differences",
        measure(samples, || Ok(doc.differences(&other)?))?,
    )?;
    report(
        "write",
        measure(samples, || Ok(fs::write(&output, doc.to_bytes()?)?))?,
    )?;
    Ok(())
}
