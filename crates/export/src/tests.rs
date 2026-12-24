use super::*;
use package::Package;

fn game() -> Game {
    let adventure = content::Adventure::read(include_str!("../../../adventures/first-city.json"));
    let about = About {
        name: "Ölive & <Sail>".into(),
        id: "org.example.olives".into(),
        version: 70_000,
    };
    Game {
        about,
        adventures: vec![Package::from(adventure.unwrap())],
    }
}

fn icon() -> Vec<u8> {
    png(&RgbaImage::from_pixel(300, 300, Rgba([9, 80, 90, 255]))).unwrap()
}

fn runtime(files: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut to = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, how) in files {
        let options = SimpleFileOptions::default().compression_method(*how);
        let mode = if name.ends_with("run") { 0o755 } else { 0o644 };
        to.start_file(*name, options.unix_permissions(mode))
            .unwrap();
        to.write_all(bytes).unwrap();
    }
    to.finish().unwrap().into_inner()
}

const PRESSED: CompressionMethod = CompressionMethod::Deflated;
const PLAIN: CompressionMethod = CompressionMethod::Stored;

#[test]
fn the_gaps_are_filled() {
    let from = runtime(&[
        ("{{NAME}}/run", b"{{NAME}}", PRESSED),
        (
            "{{NAME}}/Info.plist",
            b"{{NAME}} {{ID}} {{VERSION}}",
            PRESSED,
        ),
        ("{{NAME}}/icon.png", b"", PRESSED),
        ("{{NAME}}/icon-1024.png", b"", PRESSED),
        ("{{NAME}}/icon.icns", b"", PRESSED),
        ("{{NAME}}/game.data", b"", PRESSED),
    ]);
    let made = export(Target::Mac, &from, &game(), &icon(), None).unwrap();
    let mut made = open(&made).unwrap();
    let mut file = |i| next(&mut made, i).unwrap().unwrap();
    // The program itself is left alone, and can still be started.
    let run = ("Ölive Sail/run".to_string(), 0o755, b"{{NAME}}".to_vec());
    assert_eq!(file(0), run);
    let told = "Ölive &amp; &lt;Sail&gt; org.example.olives 70000";
    assert_eq!(file(1).2, told.as_bytes());
    assert_eq!(package::picture::size(&file(2).2), Ok((256, 256)));
    assert_eq!(package::picture::size(&file(3).2), Ok((1024, 1024)));
    assert!(file(4).2.starts_with(b"icns"));
    assert_eq!(Game::read(&file(5).2), Ok(game()));

    let nothing = runtime(&[("{{NAME}}/run", b"", PRESSED)]);
    assert!(export(Target::Mac, &nothing, &game(), &icon(), None).is_err());
    assert!(export(Target::Mac, b"no zip", &game(), &icon(), None).is_err());
}

/// The manifest is what Android's tools made of `app/alone/android/AndroidManifest.xml`.
/// They also accept the result, which the check for runtimes shows.
#[test]
fn an_android_app_is_filled_aligned_and_signed() {
    let library = vec![7; 100_000];
    let from = runtime(&[
        (
            "AndroidManifest.xml",
            include_bytes!("manifest.bin"),
            PRESSED,
        ),
        ("res/front.png", b"", PLAIN),
        ("lib/libapp.so", &library, PLAIN),
        ("assets/game.data", b"", PLAIN),
    ]);
    assert!(export(Target::Android, &from, &game(), &icon(), None).is_err());
    let key = Key::new("org.example.olives").unwrap();
    let key = Key::read(&key.write().unwrap()).unwrap();
    let made = export(Target::Android, &from, &game(), &icon(), Some(&key)).unwrap();
    assert!(made.windows(16).any(|w| w == b"APK Sig Block 42"));
    let mut made = open(&made).unwrap();
    let start = |made: &mut Runtime, i| made.by_index_raw(i).unwrap().data_start().unwrap();
    assert_eq!(start(&mut made, 2) % (16 * 1024), 0);
    assert_eq!(start(&mut made, 3) % 4, 0);
    let mut file = |i| next(&mut made, i).unwrap().unwrap().2;
    assert_eq!(Game::read(&file(3)), Ok(game()));
    let manifest = file(0);
    let has = |text: &str| {
        let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        manifest.windows(units.len()).any(|w| w == units)
    };
    assert!(has("Ölive & <Sail>") && has("org.example.olives") && has("70000"));
    assert!(!has("{{") && !has("dev.jankcity.made"));
    assert!(manifest::rename(&manifest, &game().about).is_err());
}

#[test]
fn a_key_goes_with_its_own_certificate() {
    let (one, two) = (Key::new("a.b").unwrap(), Key::new("a.b").unwrap());
    let (one, two) = (one.write().unwrap(), two.write().unwrap());
    let begin = "-----BEGIN CERTIFICATE";
    let private = one.split(begin).next().unwrap();
    let certificate = two.split(begin).nth(1).unwrap();
    assert!(Key::read(&one).is_ok());
    assert!(Key::read(private).is_err());
    assert!(Key::read(&format!("{private}{begin}{certificate}")).is_err());
}
