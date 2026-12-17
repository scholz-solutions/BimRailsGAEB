//! Time reading, checking, comparing and writing one bill through the public API.
//!
//! `verification/test_scaling.py` runs this on official bills and on their
//! 100-fold copies and times the same operations through the Python bindings.
//!
//! ```text
//! cargo run --release --features libxml --example scaling -- \
//!     <xsd> <document> <other> <output> <samples> <version> <phase> <id>
//! ```
//!
//! `version` is the edition to convert to, `phase` the phase to derive or
//! `-` for none, and `id` the position that the edit removes. With zero
//! samples every operation runs once and nothing is timed: the last line,
//! `peak`, is the peak resident memory of the process in KiB.
//!
//! Prints one line per operation: name and median nanoseconds per call.

use bimrails_gaeb::{Document, IssueData, Model, Schema};
use std::io::{self, Write};
use std::time::Instant;
use std::{env, fs, hint::black_box, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Larger than the last-level cache of current desktop and server CPUs.
const EVICT_BYTES: usize = 256 << 20;
const CACHE_LINE: usize = 64;

/// Median of single calls, each started with cold CPU caches, after one
/// warm-up call. Must match `measure` in `verification/test_scaling.py`.
/// Without samples the operation runs once and the time is zero.
fn measure<T>(samples: usize, mut operation: impl FnMut() -> Result<T>) -> Result<u128> {
    black_box(operation()?);
    if samples == 0 {
        return Ok(0);
    }
    let mut scratch = vec![0_u8; EVICT_BYTES];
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
    Ok(times.get(samples / 2).copied().unwrap_or_default())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut next = || {
        args.next()
            .ok_or("usage: <xsd> <document> <other> <output> <samples> <version> <phase> <id>")
    };
    let schema = Schema::compile(next()?)?;
    let raw = fs::read(next()?)?;
    let other = fs::read(next()?)?;
    let output = PathBuf::from(next()?);
    let samples: usize = next()?
        .to_str()
        .ok_or("samples must be a number")?
        .parse()?;
    let text = |value: std::ffi::OsString| value.into_string().map_err(|_| "not UTF-8");
    let (version, phase, id) = (text(next()?)?, text(next()?)?, text(next()?)?);

    let doc = Document::read(&raw);
    let mut out = io::stdout().lock();
    let mut report = |name: &str, nanos: u128| writeln!(out, "{name}\t{nanos}");
    report("read", measure(samples, || Ok(Document::read(&raw)))?)?;
    report("schema", measure(samples, || Ok(schema.validate(&doc)))?)?;
    report("rules", measure(samples, || Ok(doc.check_rules()?))?)?;
    {
        // Two documents are held only for comparing them.
        let other = Document::read(&other);
        report(
            "differences",
            measure(samples, || Ok(doc.differences(&other)?))?,
        )?;
    }
    report(
        "write",
        measure(samples, || Ok(fs::write(&output, doc.to_bytes()?)?))?,
    )?;
    report(
        "convert",
        measure(samples, || Ok(doc.convert(version.parse()?)?))?,
    )?;
    if phase != "-" {
        let data = IssueData::try_new("2026-01-01", "scaling", None)?;
        report(
            "derive",
            measure(samples, || Ok(doc.derive(phase.parse()?, &data)?))?,
        )?;
    }
    let Model::Award(award) = doc.model()? else {
        return Err("the document is no bill of the award family".into());
    };
    report(
        "edit",
        measure(samples, || {
            let mut editor = award.editor(schema.clone());
            Ok(editor.remove(&id)?)
        })?,
    )?;
    // The peak resident memory of this process in KiB, where Linux tells it.
    if let Ok(status) = fs::read_to_string("/proc/self/status")
        && let Some(peak) = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))
        && let Some(kib) = peak.split_whitespace().next()
    {
        report("peak", kib.parse()?)?;
    }
    Ok(())
}
