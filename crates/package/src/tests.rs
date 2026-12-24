use super::*;
use content::Picture;
use image::{ImageFormat, Rgba, RgbaImage};

fn png(image: &RgbaImage) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).unwrap();
    png.into_inner()
}

/// A block of one colour in the middle of nothing.
fn block(side: u32, from: u32, to: u32) -> Vec<u8> {
    png(&RgbaImage::from_fn(side, side, |x, y| {
        let inside = (from..to).contains(&x) && (from..to).contains(&y);
        Rgba(if inside {
            [200, 100, 50, 255]
        } else {
            [0, 0, 0, 0]
        })
    }))
}

fn with_a_picture() -> Package {
    let text = include_str!("../../../adventures/first-city.json");
    let mut package = Package::from(Adventure::read(text).unwrap());
    package.adventure.keep_sounds(|_| false);
    let ready = picture::prepare(&block(64, 10, 50)).unwrap();
    package.adventure.pictures.push(Picture {
        id: "own-block".into(),
        name: "block".into(),
        files: vec![ready.file.clone()],
        size: 100,
        walk: None,
        story: false,
    });
    package.adventure.buildings[0].look.sprite = "own-block".into();
    package.files.insert(ready.file, ready.png);
    package
}

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let how = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in entries {
        zip.start_file(*name, how).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn a_package_comes_back_as_it_was() {
    let package = with_a_picture();
    let bytes = package.write().unwrap();
    assert_eq!(Package::read(&bytes).unwrap(), package);
    assert_eq!(package.write().unwrap(), bytes);
    // An adventure by itself is as good as one, unless it needs pictures.
    let mut plain = package.adventure.clone();
    let error = Package::read(plain.write().as_bytes()).unwrap_err();
    assert!(error.contains("pictures are missing"), "{error}");
    plain.pictures.clear();
    let read = Package::read(plain.write().as_bytes()).unwrap();
    assert_eq!(read, Package::from(plain));
}

#[test]
fn only_what_is_needed_goes_in() {
    let mut package = with_a_picture();
    package.files.insert("old.png".into(), vec![1].into());
    let new = Package::new(package.adventure.clone(), &package.files);
    assert_eq!(new, with_a_picture());
}

#[test]
fn bad_packages_are_refused_with_a_reason() {
    let package = with_a_picture();
    let text = package.adventure.write();
    let text = text.as_bytes();
    let (name, good) = package.files.first_key_value().unwrap();
    let path = path(name);
    let huge = vec![b' '; content::LARGEST_FILE + 1];
    let long = png(&RgbaImage::new(1025, 1));
    let whole = package.write().unwrap();
    for (bytes, reason) in [
        (b"PK nonsense".to_vec(), "Not a readable package"),
        (whole[..whole.len() - 30].to_vec(), "Not a readable package"),
        (b"\xff\xfe".to_vec(), "not an adventure"),
        (vec![0; LARGEST + 1], "too large"),
        (zipped(&[("other.json", text)]), "adventure.json is missing"),
        (zipped(&[(ADVENTURE, &huge)]), "adventure.json is too large"),
        (zipped(&[(ADVENTURE, text)]), "png is missing"),
        (zipped(&[(ADVENTURE, text), (&path, &long)]), "larger than"),
        (zipped(&[(ADVENTURE, text), (&path, b"GIF89a")]), name),
        (
            zipped(&[(ADVENTURE, text), (&path, &good[..good.len() / 2])]),
            name,
        ),
        (
            zipped(&[(ADVENTURE, text), (&path, &vec![0; picture::LARGEST + 1])]),
            "png is too large",
        ),
    ] {
        let error = Package::read(&bytes).unwrap_err();
        assert!(error.contains(reason), "{reason:?} not in {error:?}");
    }
}

#[test]
fn a_package_cannot_ask_for_more_pictures_than_fit() {
    let mut package = with_a_picture();
    package.files.clear();
    let mut names = Vec::new();
    for i in 0..9 {
        // Each fills a quarter of the room, and packs to almost nothing.
        let image = RgbaImage::from_pixel(1024, 1024, Rgba([i, 0, 0, 255]));
        let name = format!("{i}.png");
        package.files.insert(name.clone(), png(&image).into());
        names.push(name);
    }
    package.adventure.pictures[0].files = names;
    let error = Package::read(&package.write().unwrap()).unwrap_err();
    assert!(error.contains("more room"), "{error}");
}

#[test]
fn a_picture_is_cut_and_made_smaller() {
    let ready = picture::prepare(&block(64, 10, 50)).unwrap();
    assert_eq!(picture::size(&ready.png), Ok((40, 40)));
    assert!(!ready.cut_out);
    assert_eq!(picture::prepare(&block(80, 10, 50)).unwrap(), ready);

    // Round, so that its edges are half see-through once smaller.
    let round = RgbaImage::from_fn(1400, 1400, |x, y| {
        let far = (x as i32 - 700).pow(2) + (y as i32 - 700).pow(2);
        Rgba(if far < 600 * 600 {
            [200, 100, 50, 255]
        } else {
            [0, 255, 0, 0]
        })
    });
    let ready = picture::prepare(&png(&round)).unwrap();
    assert!(ready.cut_out);
    let small = picture::decode(&ready.png).unwrap();
    assert_eq!(small.width(), 512);
    let clear = small.pixels().filter(|p| p.0[3] > 40);
    // The green around it has not come in.
    assert!(clear.into_iter().all(|p| p.0[1].abs_diff(100) < 8));

    for (bytes, reason) in [
        (b"\xff\xd8\xff".to_vec(), "not a PNG"),
        (png(&RgbaImage::new(8, 8)), "nothing to see"),
    ] {
        let error = picture::prepare(&bytes).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_picture_of_the_story_stays_whole_and_off_the_sheet() {
    let ready = picture::prepare_story(&block(64, 10, 50)).unwrap();
    assert_eq!(picture::size(&ready.png), Ok((64, 64)));
    let wide = png(&RgbaImage::from_pixel(3000, 1500, Rgba([9, 9, 9, 255])));
    let ready = picture::prepare_story(&wide).unwrap();
    assert_eq!(picture::size(&ready.png), Ok((1024, 512)));
    assert!(picture::prepare_story(b"GIF89a").is_err());

    let mut package = with_a_picture();
    let before = room(&package.adventure, &package.files).unwrap();
    package.adventure.pictures.push(Picture {
        id: "own-harbour".into(),
        name: "Harbour".into(),
        files: vec![ready.file.clone()],
        size: 100,
        walk: None,
        story: true,
    });
    package.files.insert(ready.file, ready.png);
    assert_eq!(room(&package.adventure, &package.files), Ok(before));
    let read = Package::read(&package.write().unwrap()).unwrap();
    assert_eq!(read, package);
}

#[test]
fn packed_pictures_never_touch() {
    let sizes: Vec<_> = (1..60)
        .map(|i| (i * 37 % 500 + 1, i * 91 % 700 + 1))
        .collect();
    let (places, bottom) = picture::pack(&sizes);
    let all: Vec<_> = places.iter().zip(&sizes).collect();
    for (i, ((x, y), (w, h))) in all.iter().enumerate() {
        assert!(x + w <= picture::SHEET_WIDTH && y + h <= bottom);
        for ((x2, y2), (w2, h2)) in &all[..i] {
            assert!(x + w < *x2 || x2 + w2 < *x || y + h < *y2 || y2 + h2 < *y);
        }
    }
    assert_eq!(picture::pack(&[]), (vec![], 0));
}

#[test]
fn the_steps_of_a_walk_are_cut_alike() {
    // Two sides of three steps, 20 by 40 each, with the figure a little to the right.
    let sheet = |shift: u32| {
        let image = RgbaImage::from_fn(60, 80, |x, y| {
            let (step, x, y) = (x / 20, x % 20, y % 40);
            let seen = (6 + step * shift..14).contains(&x) && (10..35).contains(&y);
            image::Rgba([10 * step as u8, 0, 0, if seen { 255 } else { 0 }])
        });
        let mut png = Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    };
    let steps = picture::prepare_steps(&[sheet(1)], 3, 2).unwrap();
    assert_eq!(steps.len(), 6);
    for step in &steps {
        assert_eq!(picture::size(&step.png), Ok((8, 25)));
    }
    assert_eq!(steps[0], steps[3]);
    assert_ne!(steps[0], steps[1]);

    // A side can also come as one image for each step.
    let each = [sheet(0), sheet(0), sheet(0)];
    assert_eq!(picture::prepare_steps(&each, 3, 1).unwrap().len(), 3);
    for (images, steps, sides, problem) in [
        (&each[..2], 3, 1, "2 images"),
        (&each[..], 3, 4, "row for each side"),
        (&each[..1], 7, 1, "60 by 80"),
    ] {
        let error = picture::prepare_steps(images, steps, sides).unwrap_err();
        assert!(error.contains(problem), "{error}");
    }
}

fn voices() -> (Adventure, Files) {
    let text = include_str!("../../../adventures/first-city.json");
    let adventure = Adventure::read(text).unwrap();
    let from = concat!(env!("CARGO_MANIFEST_DIR"), "/../../adventures");
    let file = |folder: &str, name: &String| {
        let bytes = std::fs::read(format!("{from}/{folder}/{name}")).unwrap();
        (name.clone(), bytes.into())
    };
    let voices = adventure.voices().map(|v| file("voices", &v.file));
    let sounds = adventure.sounds.iter().map(|s| file("sounds", &s.file));
    let files = voices.chain(sounds).collect();
    (adventure, files)
}

#[test]
fn voices_go_along_or_are_known() {
    let (adventure, files) = voices();
    assert!(files.len() > 20);
    let package = Package::new(adventure.clone(), &files);
    let bytes = package.write().unwrap();
    assert_eq!(Package::read(&bytes).unwrap(), package);

    // By itself it takes those that are known, and does without the others.
    let text = adventure.write();
    let read = Package::read_with(text.as_bytes(), &files).unwrap();
    assert_eq!(read, package);
    let silent = Package::read(text.as_bytes()).unwrap();
    assert_eq!(silent.adventure.voices().count(), 0);
    assert_eq!(silent.adventure.scenes.len(), adventure.scenes.len());
    let (one, bytes) = files.first_key_value().unwrap();
    let known = Files::from([(one.clone(), bytes.clone())]);
    let read = Package::read_with(text.as_bytes(), &known).unwrap();
    assert!(read.adventure.voices().all(|v| v.file == *one));
    assert_eq!(read.files, known);

    // A package has to bring all of its own.
    let zip = zipped(&[("adventure.json", text.as_bytes())]);
    assert!(Package::read_with(&zip, &files).is_err());
}

#[test]
fn only_sounds_that_can_be_heard_are_taken() {
    let (adventure, files) = voices();
    let (name, good) = files.first_key_value().unwrap();
    assert_eq!(
        sound::prepare(good.to_vec()),
        Ok((name.clone(), good.clone()))
    );
    let heard = sound::Sound::read(good).unwrap();
    let rate = heard.rate as usize;
    let count = heard.count();
    assert!(count > rate / 2 && count < 60 * rate, "{count}");

    // The last page says when it ends.
    let last = good.windows(4).rposition(|w| w == b"OggS").unwrap();
    let ends = |at: u64| {
        let mut bytes = good.to_vec();
        bytes[last + 6..last + 14].copy_from_slice(&at.to_le_bytes());
        bytes
    };
    for (bytes, problem) in [
        (b"hello".to_vec(), "not a sound"),
        (vec![0; sound::LARGEST + 1], "too large"),
        (ends(0), "nothing to hear"),
        (ends(301 * rate as u64), "longer than"),
    ] {
        let error = sound::prepare(bytes).unwrap_err();
        assert!(error.contains(problem), "{error}");
    }
    // Whatever is wrong further on only ends it.
    let half: Arc<[u8]> = good[..good.len() / 2].into();
    assert!(sound::Sound::read(&half).unwrap().count() < count);

    let mut package = Package::new(adventure, &files);
    package
        .files
        .insert(name.clone(), b"hello".as_slice().into());
    let error = Package::read(&package.write().unwrap()).unwrap_err();
    assert!(error.contains("not a sound"), "{error}");
}
