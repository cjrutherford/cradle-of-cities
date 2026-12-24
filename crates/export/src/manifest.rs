//! Android's manifest, in the form that Android's own tools turn it into: a list of
//! texts, and after it the elements, which mention the texts by number. So another
//! name only takes another list.

use package::game::About;

/// What the runtime's manifest says where the game's own should be.
const ID: &str = "dev.jankcity.made";
const NAME: &str = "{{NAME}}";
const VERSION: &str = "{{VERSION}}";
/// The number Android knows `android:versionCode` by.
const VERSION_CODE: u32 = 0x0101_021b;

const TEXTS: u16 = 0x0001;
const WHOLE: u16 = 0x0003;
const ELEMENT: u16 = 0x0102;
const NUMBERS: u16 = 0x0180;
const UTF8: u32 = 1 << 8;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub fn rename(xml: &[u8], about: &About) -> Result<Vec<u8>, String> {
    renamed(xml, about).ok_or_else(|| "The runtime's Android manifest is not as expected.".into())
}

fn renamed(xml: &[u8], about: &About) -> Option<Vec<u8>> {
    (u16_at(xml, 0)? == WHOLE).then_some(())?;
    let mut at = u16_at(xml, 2)? as usize;
    let mut inside = Vec::new();
    let mut code = None;
    let mut changed = [false; 4];
    while at < xml.len() {
        let size = u32_at(xml, at + 4)? as usize;
        let mut part = xml.get(at..at + size.max(8))?.to_vec();
        match u16_at(&part, 0)? {
            TEXTS => {
                let mut texts = texts(&part)?;
                for text in &mut texts {
                    let new = match text.as_str() {
                        ID => (0, about.id.clone()),
                        NAME => (1, about.name.clone()),
                        VERSION => (2, about.version.to_string()),
                        _ => continue,
                    };
                    changed[new.0] = true;
                    *text = new.1;
                }
                part = list(&texts);
            }
            NUMBERS => {
                let mut numbers = part[8..].as_chunks::<4>().0.iter().map(|n| u32_at(n, 0));
                code = numbers.position(|n| n == Some(VERSION_CODE));
            }
            ELEMENT => {
                // Past the two headers; the attributes say where they begin.
                let first = 16 + u16_at(&part, 24)? as usize;
                let (each, count) = (u16_at(&part, 26)?, u16_at(&part, 28)?);
                for i in 0..count as usize {
                    let attribute = first + i * each as usize;
                    if Some(u32_at(&part, attribute + 4)? as usize) == code {
                        let value = part.get_mut(attribute + 16..attribute + 20)?;
                        value.copy_from_slice(&about.version.to_le_bytes());
                        changed[3] = true;
                    }
                }
            }
            _ => {}
        }
        inside.extend(part);
        at += size.max(8);
    }
    changed.iter().all(|c| *c).then_some(())?;
    let mut all = Vec::new();
    all.extend(WHOLE.to_le_bytes());
    all.extend(8u16.to_le_bytes());
    all.extend((inside.len() as u32 + 8).to_le_bytes());
    all.extend(inside);
    Some(all)
}

fn texts(part: &[u8]) -> Option<Vec<String>> {
    let head = u16_at(part, 2)? as usize;
    let count = u32_at(part, 8)? as usize;
    let utf8 = u32_at(part, 16)? & UTF8 != 0;
    let begin = u32_at(part, 20)? as usize;
    let text = |i: usize| {
        let at = begin + u32_at(part, head + i * 4)? as usize;
        if !utf8 {
            // Longer ones have their length in two parts. Manifests have none.
            let long = u16_at(part, at)? as usize;
            (long < 0x8000).then_some(())?;
            let units = (0..long).map(|n| u16_at(part, at + 2 + n * 2));
            return String::from_utf16(&units.collect::<Option<Vec<_>>>()?).ok();
        }
        // First the length in letters, then in bytes, each of one byte or two.
        let long = |at: usize| match *part.get(at)? {
            n if n < 0x80 => Some((n as usize, at + 1)),
            n => Some((
                ((n & 0x7f) as usize) << 8 | *part.get(at + 1)? as usize,
                at + 2,
            )),
        };
        let (bytes, from) = long(long(at)?.1)?;
        String::from_utf8(part.get(from..from + bytes)?.to_vec()).ok()
    };
    (0..count).map(text).collect()
}

fn list(texts: &[String]) -> Vec<u8> {
    let (mut places, mut all) = (Vec::new(), Vec::new());
    for text in texts {
        places.extend((all.len() as u32).to_le_bytes());
        let units: Vec<u16> = text.encode_utf16().collect();
        all.extend((units.len() as u16).to_le_bytes());
        all.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        all.extend([0, 0]);
    }
    all.resize(all.len().next_multiple_of(4), 0);
    let begin = 28 + places.len();
    let mut part = Vec::new();
    part.extend(TEXTS.to_le_bytes());
    part.extend(28u16.to_le_bytes());
    for n in [begin + all.len(), texts.len(), 0, 0, begin, 0] {
        part.extend((n as u32).to_le_bytes());
    }
    part.extend(places);
    part.extend(all);
    part
}
