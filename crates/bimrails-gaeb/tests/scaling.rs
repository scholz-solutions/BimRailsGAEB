//! Release-build timings for the independently validated X83 and X84 pair.
use bimrails_gaeb::{Document, Schema};
use std::hint::black_box;
use std::io::Write;
use std::time::{Duration, Instant};

fn measure<T>(op: impl Fn() -> T) -> u128 {
    black_box(op());
    let mut samples = [0; 7];
    for sample in &mut samples {
        let mut iterations = 0;
        let start = Instant::now();
        loop {
            black_box(op());
            iterations += 1;
            let elapsed = start.elapsed();
            if elapsed >= Duration::from_millis(40) {
                *sample = elapsed.as_nanos() / iterations;
                break;
            }
        }
    }
    samples.sort_unstable();
    samples[3]
}

#[test]
#[ignore = "run with verification/scaling.py after independent schema validation"]
fn scaling() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::path::PathBuf::from(std::env::var("GAEB_SCALE")?);
    let mut out = std::fs::File::create(base.join("rust-times.tsv"))?;
    let schema = Schema::compile(std::env::var("GAEB_SCHEMA")?)?;
    for n in [28, 2800] {
        let data = std::fs::read(base.join(format!("generated/scale-83-{n}.xml")))?;
        let doc = Document::read(&data);
        let bid = Document::read(&std::fs::read(
            base.join(format!("generated/scale-84-{n}.xml")),
        )?);
        assert_eq!(schema.validate(&doc), [] as [bimrails_gaeb::Diagnostic; 0]);
        assert_eq!(doc.check_rules()?, [] as [bimrails_gaeb::Diagnostic; 0]);
        assert_eq!(doc.check_bid(&bid)?, [] as [bimrails_gaeb::Diagnostic; 0]);
        assert_eq!(doc.compare_bids(&[&bid])?.len(), n);
        assert_eq!(doc.as_bytes(), data);
        for (name, ns) in [
            ("read", measure(|| Document::read(black_box(&data)))),
            ("schema", measure(|| schema.validate(black_box(&doc)))),
            ("rules", measure(|| black_box(&doc).check_rules())),
            (
                "compare",
                measure(|| black_box(&doc).check_bid(black_box(&bid))),
            ),
            ("write", measure(|| black_box(&doc).to_bytes())),
            ("copy", measure(|| black_box(&doc).as_bytes().to_vec())),
        ] {
            writeln!(out, "{name}\t{n}\t{ns}")?;
        }
    }
    Ok(())
}
