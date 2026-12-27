//! Checks item files that are not in the program yet. It reads all data from the disk.
//! `cargo run -p leather_data --example check -- crates/leather_data/data/items/belt.json`

use std::path::Path;

use leather_data::{Catalog, check::problems};
use serde::de::DeserializeOwned;

fn read<T: DeserializeOwned>(path: &Path) -> T {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/data"));
    let catalog = Catalog {
        leathers: read(&data.join("leathers.json")),
        tools: read(&data.join("tools.json")),
        hardware: read(&data.join("hardware.json")),
        help: read(&data.join("help.json")),
        colors: read(&data.join("colors.json")),
        items: files.iter().map(|f| read(Path::new(f))).collect(),
        exercises: Vec::new(),
        rush: Vec::new(),
    };
    let found = problems(&catalog);
    found.iter().for_each(|p| println!("{p}"));
    println!("{} problems in {} items", found.len(), files.len());
    for item in &catalog.items {
        for suits in &item.leathers {
            let sheet = catalog.job(&item.id, &suits.leather).unwrap().sheet();
            println!(
                "{} {}: sheet {:.0} x {:.0} mm",
                item.id, suits.leather, sheet.width_mm, sheet.height_mm
            );
        }
    }
    std::process::exit(i32::from(!found.is_empty()));
}
