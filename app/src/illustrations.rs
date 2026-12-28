//! Built-in story pictures. They are decoded on demand, outside the town atlas.

macro_rules! paintings {
    ($($name:literal),+ $(,)?) => {
        const ART: &[(&str, &[u8])] = &[$((
            concat!("story-", $name),
            built_in_art!(concat!("story/", $name)),
        )),+];
    };
}

paintings!(
    "harbour",
    "river-quarter",
    "salt-kings",
    "forge",
    "oracle",
    "labours",
    "league",
    "sunken",
    "nile",
    "steps",
    "lanterns",
    "canal",
    "pass",
    "reed",
    "fair",
    "furrow",
    "weights",
    "islands",
    "chart",
    "arrival",
    "terraces",
    "vineyard",
    "lion-hills",
    "black-sails",
    "bread",
    "sanctuary",
    "feast",
    "well",
    "performance",
    "statue",
    "nikias",
    "myrto",
    "kleon",
    "lykos",
    "theano",
    "heracles",
);

pub fn names() -> impl Iterator<Item = &'static str> {
    ART.iter().map(|&(name, _)| name)
}

pub fn png(name: &str) -> Option<&'static [u8]> {
    ART.iter().find(|(id, _)| *id == name).map(|&(_, png)| png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_pictures_and_portraits_are_complete() {
        let mut used = std::collections::BTreeSet::new();
        for a in crate::games().iter().filter(|a| !a.scenes.is_empty()) {
            for name in a.told_with() {
                assert!(png(name).is_some(), "{}: {name}", a.name);
                used.insert(name.to_owned());
            }
            for speaker in &a.speakers {
                let portrait = package::picture::size(png(&speaker.portrait).unwrap()).unwrap();
                assert_eq!(portrait.0, portrait.1);
            }
        }
        for (name, bytes) in ART {
            assert!(used.contains(*name), "{name}");
            package::picture::decode(bytes).unwrap();
        }
    }
}
