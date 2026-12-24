//! The adventures in the workshop: a list, and one of them up close.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use package::listing::{Listing, REASONS};

use super::{GOLD, IN_USE, Kit, QUIET, RIM, TEXT, button, card, column, row};
use crate::Games;
use crate::play::Action;
use crate::workshop::{Shelf, Stall};

/// Holds whatever the workshop shows now.
#[derive(Component)]
pub struct Shop;

pub fn panel() -> impl Bundle {
    let node = Node {
        width: px(super::CARD),
        max_width: percent(100),
        padding: UiRect::all(px(10)),
        row_gap: px(5),
        ..column()
    };
    (Shop, card(node))
}

/// Made anew whenever something in it changes.
pub fn stock(
    mut commands: Commands,
    shelf: Option<ResMut<Shelf>>,
    kit: Res<Kit>,
    games: Res<Games>,
    window: Single<&Window, With<PrimaryWindow>>,
    shop: Option<Single<(Entity, Ref<Shop>)>>,
) {
    let (Some(mut shelf), Some(shop)) = (shelf, shop) else {
        return;
    };
    let room = match window.height() {
        h if h < 500.0 => 2,
        h if h < 700.0 => 4,
        _ => 6,
    };
    if shelf.room != room {
        shelf.room = room;
    }
    if !shelf.is_changed() && !shop.1.is_added() {
        return;
    }
    commands
        .entity(shop.0)
        .despawn_related::<Children>()
        .with_children(|c| {
            match &shelf.seen {
                Some(seen) if shelf.reporting => reasons(c, &kit, seen),
                Some(seen) => up_close(c, &kit, seen, &games),
                None => list(c, &kit, &shelf),
            }
            if let Some(said) = &shelf.said {
                c.spawn(kit.text(said, 13.0, GOLD));
            }
        });
}

fn stars(listing: &Listing) -> String {
    match listing.rating() {
        Some(tenths) => {
            let people = match listing.ratings {
                1 => "1 person".into(),
                n => format!("{n} people"),
            };
            format!("{}.{} of 5 stars, from {people}", tenths / 10, tenths % 10)
        }
        None => "Not rated yet".into(),
    }
}

/// The beginning, up to the end of a word.
fn short(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= most {
        return line;
    }
    let cut: String = line.chars().take(most).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!(
        "{}...",
        cut[..end].trim_end_matches(|c: char| !c.is_alphanumeric())
    )
}

fn list(c: &mut ChildSpawnerCommands, kit: &Kit, shelf: &Shelf) {
    let all = shelf.list();
    c.spawn(kit.bold("Workshop", 16.0, GOLD));
    for (place, listing) in all.iter().enumerate().skip(shelf.from).take(shelf.room) {
        let see = Action::Workshop(Stall::See(place));
        let name = format!("{}, by {}", listing.name, listing.author);
        let about = format!("{}. {}", stars(listing), listing.about);
        c.spawn(button(see, UiRect::axes(px(10), px(5)), 0.0))
            .with_children(|c| {
                // As wide as the card, so that the text begins at the left.
                c.spawn(Node {
                    width: percent(100),
                    ..column()
                })
                .with_children(|c| {
                    c.spawn(kit.bold(&short(&name, 60), 14.0, TEXT));
                    c.spawn(kit.text(&short(&about, 62), 12.0, QUIET));
                });
            });
    }
    if shelf.waits {
        c.spawn(kit.text("Asking the workshop...", 13.0, QUIET));
    } else if all.is_empty() && shelf.said.is_none() {
        c.spawn(kit.text("There is nothing here yet.", 13.0, QUIET));
    }
    c.spawn(row()).with_children(|r| {
        for (label, best) in [("Newest", false), ("Best", true)] {
            let mut choice = r.spawn(kit.words(label, Action::Workshop(Stall::Best(best))));
            if shelf.best == best {
                choice.insert(BackgroundColor(IN_USE));
            }
        }
        if shelf.from > 0 {
            r.spawn(kit.words("Earlier", Action::Workshop(Stall::Earlier)));
        }
        if shelf.more || shelf.from + shelf.room < all.len() {
            r.spawn(kit.words("More", Action::Workshop(Stall::Later)));
        }
        if shelf.hides() {
            r.spawn(kit.words("Show hidden", Action::Workshop(Stall::ShowAll)));
        }
        r.spawn(kit.words("Close", Action::Workshop(Stall::Close)));
    });
}

fn heading(c: &mut ChildSpawnerCommands, kit: &Kit, seen: &Listing) {
    c.spawn(kit.bold(&seen.name, 16.0, GOLD));
    let by = format!("By {}. {}.", seen.author, stars(seen));
    c.spawn(kit.text(&by, 12.0, QUIET));
}

fn up_close(c: &mut ChildSpawnerCommands, kit: &Kit, seen: &Listing, games: &Games) {
    heading(c, kit, seen);
    c.spawn(kit.text(&short(&seen.about, 400), 14.0, TEXT));
    let mut facts = format!("Version {}, {} kB.", seen.version, seen.size / 1000 + 1);
    if !seen.licence.is_empty() {
        facts = format!("{facts} Licence: {}.", seen.licence);
    }
    if let Some(version) = games.version(&seen.name, &seen.author) {
        facts = format!("{facts} You have version {version}.");
    }
    c.spawn(kit.text(&facts, 12.0, QUIET));
    c.spawn((
        Node {
            border: UiRect::top(px(1)),
            padding: UiRect::top(px(8)),
            ..row()
        },
        BorderColor::all(RIM),
    ))
    .with_children(|r| {
        r.spawn(kit.words("Play", Action::Workshop(Stall::Fetch)))
            .insert(BackgroundColor(IN_USE));
        r.spawn(kit.words("Its page", Action::Workshop(Stall::Visit)));
        r.spawn(kit.words("Report", Action::Workshop(Stall::Report)));
        r.spawn(kit.words("Hide this creator", Action::Workshop(Stall::Hide)));
        r.spawn(kit.words("Back", Action::Workshop(Stall::Back)));
    });
}

fn reasons(c: &mut ChildSpawnerCommands, kit: &Kit, seen: &Listing) {
    heading(c, kit, seen);
    c.spawn(kit.text("What is wrong with it?", 14.0, TEXT));
    c.spawn(row()).with_children(|r| {
        for (i, reason) in REASONS.iter().enumerate() {
            r.spawn(kit.words(reason, Action::Workshop(Stall::Reason(i))));
        }
        r.spawn(kit.words("Back", Action::Workshop(Stall::Back)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_are_cut_between_words() {
        assert_eq!(short("a  small\ntown", 20), "a small town");
        assert_eq!(short("a small town, by the sea", 14), "a small town...");
        assert_eq!(short("αβγδεζ", 3), "αβγ...");
    }
}
