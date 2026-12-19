//! Reads a GAEB XML file and writes the part the model knows to stdout.
//!
//! ```text
//! cargo run -p bimrails-gaeb --example roundtrip -- path/to/file.X83
//! ```

use std::io::Write as _;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("usage: roundtrip <file>")?;
    let text = std::fs::read_to_string(path)?;
    let document = bimrails_gaeb::read_str(&text)?;
    std::io::stdout().write_all(bimrails_gaeb::write_string(&document).as_bytes())?;
    Ok(())
}
