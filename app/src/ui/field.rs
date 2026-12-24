//! What is said and asked while a battle is fought on a battlefield.

use bevy::prelude::*;
use content::Adventure;
use sim::town::Town;
use sim::war::Cause;

use super::{GOLD, Kit, Line, Needs, TEXT, card, column, rest, strip};
use crate::World;
use crate::field::{Fight, Lead};
use crate::play::{Action, Play};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Everything below, on the battlefield.
    Orders,
    /// Once squads are chosen.
    Chosen,
    /// The player's own captains do not lead.
    Led,
    /// To give up, and to confirm it.
    Yield,
    Sure,
    /// In the town, while there is a battle.
    Elsewhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    Name,
    Sides,
    Chosen,
}

/// On the battlefield, in the place of the town's totals.
pub(super) fn sides(top: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    if adventure.battlefields.is_empty() {
        return;
    }
    let here = Needs::Field(Part::Orders);
    rest(top, here, |r| {
        r.spawn(column(0.0)).with_children(|c| {
            let line = |tells| (Line::Field(tells), TextLayout::no_wrap());
            c.spawn((line(Tells::Name), kit.bold("", 14.0, GOLD)));
            c.spawn((line(Tells::Sides), kit.text("", 12.0, TEXT)));
        });
    });
}

/// What can be asked of the soldiers that are chosen.
pub(super) fn orders(below: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    if adventure.battlefields.is_empty() {
        return;
    }
    let page = card(Node {
        max_width: percent(100),
        flex_shrink: 0.0,
        padding: UiRect::all(px(8)),
        ..column(6.0)
    });
    let press = |label: &str, lead: Lead| kit.words(label, Action::Lead(lead));
    below
        .spawn((Needs::Field(Part::Orders), page))
        .with_children(|c| {
            c.spawn((Line::Field(Tells::Chosen), kit.text("", 13.0, TEXT)));
            let chosen = Needs::Field(Part::Chosen);
            strip(c, chosen, JustifyContent::Center, |r| {
                r.spawn(press("Guard here", Lead::Halt { stands: false }));
                r.spawn(press("Stand firm", Lead::Halt { stands: true }));
                for (i, formation) in adventure.formations.iter().enumerate() {
                    r.spawn(press(&formation.name, Lead::Form(i)));
                }
            });
            strip(c, Needs::Field(Part::Sure), JustifyContent::Center, |r| {
                r.spawn(press("Give up the field", Lead::Yields(true)));
                r.spawn(press("Fight on", Lead::Yields(false)));
            });
        });
}

/// In the bar, in the place of the tools.
pub(super) fn commands(bar: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    if adventure.battlefields.is_empty() {
        return;
    }
    let press = |label: &str, lead: Lead| kit.words(label, Action::Lead(lead));
    let here = Needs::Field(Part::Orders);
    strip(bar, here, JustifyContent::Center, |r| {
        r.spawn(press("The town", Lead::Scene));
        for (label, lead) in [
            ("All", Lead::All),
            ("Several", Lead::Several),
            ("Do not stop", Lead::Straight),
        ] {
            r.spawn((Needs::Field(Part::Led), press(label, lead)));
        }
        r.spawn(press("Captains lead", Lead::Captains));
        r.spawn((Needs::Field(Part::Yield), press("Give up", Lead::Yield)));
    });
}

/// In the town.
pub(super) fn alert(below: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    if adventure.battlefields.is_empty() {
        return;
    }
    let page = card(Node {
        width: px(250),
        max_width: percent(100),
        flex_shrink: 0.0,
        padding: UiRect::all(px(10)),
        ..column(6.0)
    });
    below
        .spawn((Needs::Field(Part::Elsewhere), page))
        .with_children(|c| {
            c.spawn((Line::Field(Tells::Name), kit.bold("", 14.0, GOLD)));
            c.spawn((Line::Field(Tells::Sides), kit.text("", 13.0, TEXT)));
            c.spawn(kit.words("To the battle", Action::Lead(Lead::Scene)));
        });
}

pub fn shows(part: Part, world: &World, town: &Town, play: &Play) -> bool {
    let Some(field) = town.afield().map(|a| &a.field) else {
        return false;
    };
    let on_show = matches!(world, World::Field(_));
    let led = !field.captains;
    match part {
        Part::Orders => on_show,
        Part::Elsewhere => !on_show,
        Part::Chosen => led && play.fight.chosen(field).next().is_some(),
        Part::Led => led,
        Part::Yield => !play.fight.yields,
        Part::Sure => play.fight.yields,
    }
}

/// Whether a button is lit.
pub fn is_on(lead: Lead, town: &Town, fight: &Fight) -> bool {
    let Some(field) = town.afield().map(|a| &a.field) else {
        return false;
    };
    let mut chosen = fight.chosen(field).peekable();
    match lead {
        Lead::Several => fight.several,
        Lead::Straight => fight.straight,
        Lead::Captains => field.captains,
        Lead::Form(i) => chosen.peek().is_some() && chosen.all(|s| s.formation == i),
        _ => false,
    }
}

pub fn says(what: Tells, world: &World, town: &Town, play: &Play) -> String {
    let adventure = &town.rules().adventure;
    let Some(afield) = town.afield() else {
        return String::new();
    };
    let field = &afield.field;
    let captured = field.captured(adventure);
    match what {
        Tells::Name => {
            let place = &adventure.battlefields[field.place()].name;
            match &afield.cause {
                Cause::Invasion(i) => format!("{}: {place}", adventure.invasions[*i].name),
                Cause::March(m) => format!("{}: {place}", adventure.cities[m.city].name),
            }
        }
        Tells::Sides => {
            let side = |attackers: bool| {
                let mut all = vec![0; adventure.troops.len()];
                for s in field.squads.iter().filter(|s| s.attacks == attackers) {
                    all[s.troop] += s.count;
                }
                let (_, fell) = field.tally(attackers);
                let who = super::army::counts(adventure, &all);
                match fell {
                    0 => who,
                    fell => format!("{who}; {fell} fell"),
                }
            };
            let mut lines = vec![
                format!("Ours: {}.", side(field.attacking)),
                format!("Theirs: {}.", side(!field.attacking)),
            ];
            if captured > 0 {
                let who = if field.attacking { "We" } else { "They" };
                lines.push(format!(
                    "{who} hold the place marked in gold: {captured} % of the time it takes to win!"
                ));
            }
            if matches!(world, World::Game(_)) {
                let share = adventure.war.as_ref().map_or(0, |w| w.field.town);
                lines.push(match share {
                    0 => "The town waits until it is over.".into(),
                    share => format!("It goes on. The town goes at {share} % of its pace."),
                });
            }
            lines.join("\n")
        }
        Tells::Chosen if field.captains => {
            "Our captains lead. Tap Captains lead to lead yourself.".into()
        }
        Tells::Chosen => {
            let mut all = vec![0; adventure.troops.len()];
            for s in play.fight.chosen(field) {
                all[s.troop] += s.count;
            }
            let mut chosen = play.fight.chosen(field);
            match (chosen.next(), chosen.next()) {
                (None, _) if play.fight.several => {
                    "Tap squads or draw a box around them to choose them.".into()
                }
                (None, _) if play.paused => {
                    "Tap a squad to choose it, then tap where it should go or whom it should \
                     strike. Then let time go on."
                        .into()
                }
                (None, _) => "Tap a squad to choose it.".into(),
                (Some(one), None) => {
                    let formation = adventure.formations.get(one.formation);
                    let how = formation.map_or(String::new(), |f| format!(" {}", f.text));
                    format!("Chosen: {}.{how}", super::army::counts(adventure, &all))
                }
                _ => format!("Chosen: {}.", super::army::counts(adventure, &all)),
            }
        }
    }
}

/// The box that is drawn around squads.
#[derive(Component)]
pub struct Boxed;

pub fn show_box(
    mut commands: Commands,
    play: Res<Play>,
    old: Option<Single<(Entity, &mut Node), With<Boxed>>>,
) {
    let Some(rect) = play.fight.boxed else {
        if let Some(old) = old {
            commands.entity(old.0).despawn();
        }
        return;
    };
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        top: px(rect.min.y),
        width: px(rect.width()),
        height: px(rect.height()),
        border: UiRect::all(px(2)),
        ..default()
    };
    match old {
        Some(mut old) => *old.1 = node,
        None => {
            commands.spawn((
                Boxed,
                node,
                BorderColor::all(GOLD),
                BackgroundColor(GOLD.with_alpha(0.12)),
            ));
        }
    }
}
