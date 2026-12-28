//! Bundle shipped recordings and prepare compact artwork for browser releases.

use std::fmt::Write;
use std::path::Path;

fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-check-cfg=cfg(web_art)");
    if std::env::var_os("CARGO_FEATURE_COMPACT_WEB").is_some()
        && std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "wasm32"
    {
        println!("cargo::rustc-cfg=web_art");
        web_art(&Path::new(&root).join("../pictures"));
    }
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

// Keep the source PNGs and creator packages unchanged. The browser release
// embeds lossless sheets and high-quality story art in the build directory.
fn web_art(root: &Path) {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::create_dir_all(out.join("story")).unwrap();
    let story = root.join("story");
    println!("cargo::rerun-if-changed={}", story.display());
    let sheets = [
        "greek.png",
        "nile.png",
        "han.png",
        "sumer.png",
        "ground.png",
    ]
    .map(|name| root.join(name));
    let paintings = std::fs::read_dir(story)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "png"));
    for src in sheets.into_iter().chain(paintings) {
        println!("cargo::rerun-if-changed={}", src.display());
        let relative = src.strip_prefix(root).unwrap();
        let mut cmd = std::process::Command::new("convert");
        cmd.arg(&src).arg("-strip");
        if relative.starts_with("story") {
            cmd.args(["-quality", "90"]);
        } else {
            cmd.args(["-define", "webp:lossless=true"]);
        }
        let ok = cmd
            .arg(out.join(relative).with_extension("webp"))
            .status()
            .expect("compact-web needs ImageMagick convert with WebP support");
        assert!(ok.success(), "Cannot encode {}", src.display());
    }
}
