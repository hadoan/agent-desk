//! A deterministic protocol check. No models, files or external services.
use std::io::{self, Read};

fn main() -> io::Result<()> {
    let mut buffer = String::new();
    io::stdin().take(262145).read_to_string(&mut buffer)?;
    if buffer.len() <= 262144
        && buffer.lines().count() == 1
        && buffer.contains(r#""version":1"#)
        && buffer.contains(r#""tools":[]"#)
        && buffer.contains(r#""task":""#)
    {
        println!(r#"{{"version":1,"draft":"Local fixture accepted a version 1 handoff."}}"#);
    }
    Ok(())
}
