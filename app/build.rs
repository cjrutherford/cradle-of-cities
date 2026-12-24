//! Lists the recordings that come with the game, so that they are all in it.

use std::fmt::Write;
use std::path::Path;

fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut paths = Vec::new();
    for folder in ["voices", "sounds"] {
        let folder = Path::new(&root).join("../adventures").join(folder);
        println!("cargo::rerun-if-changed={}", folder.display());
        let files = std::fs::read_dir(&folder).expect("the recordings are there");
        paths.extend(files.map(|f| f.unwrap().path()));
    }
    paths.retain(|path| path.extension().is_some_and(|e| e == "ogg"));
    paths.sort();
    let mut list = String::from("[\n");
    for path in paths {
        let name = path.file_name().unwrap();
        writeln!(list, "({name:?}, include_bytes!({path:?}) as &[u8]),").unwrap();
    }
    list.push(']');
    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("shipped.rs"), list).unwrap();
}
