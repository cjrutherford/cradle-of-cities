//! The town's books: its money, people and goods, and the last year of them.

use sim::town::Town;

use super::panel::{Row, Tone, meter};

pub fn rows(town: &Town) -> Vec<Row> {
    let currency = &town.rules().adventure.rules.currency;
    let months = town.months();
    let mut rows = Vec::new();
    let Some(last) = months.last() else {
        rows.push(Row::Text("The first month is not over yet.".into()));
        rows.extend(goods(town, |_| true));
        return rows;
    };
    let ended = (town.ticks() / town.rules().month as u64) as usize;
    let first = (ended + 1).saturating_sub(months.len());
    let chart = |name: &str, now: String, values: Vec<i32>| Row::Chart {
        name: name.into(),
        now,
        values,
        months: format!("Months {first} to {ended}"),
    };
    let money = months.iter().map(|m| m.money).collect();
    let now = format!("{} {currency}", town.money());
    rows.push(chart("Money", now, money));
    rows.push(Row::Heading("Last month".into()));
    let all = last.tax - last.wages + last.other;
    for (name, change, lost) in [
        ("Tax", last.tax, false),
        ("Wages", -last.wages, false),
        ("Trade, building and other", last.other, false),
        ("Net change", all, all < 0),
    ] {
        rows.push(Row::Sum {
            name: name.into(),
            amount: format!("{change:+} {currency}"),
            tone: if lost { Tone::Bad } else { Tone::Plain },
        });
    }
    let people = months.iter().map(|m| m.people).collect();
    rows.push(chart("People", town.people().to_string(), people));
    rows.extend(goods(town, |_| true));
    rows
}

/// What is made of each good that somebody uses.
pub fn goods(town: &Town, minds: impl Fn(usize) -> bool) -> Vec<Row> {
    let mut rows = Vec::new();
    for (good, about) in town.rules().adventure.goods.iter().enumerate() {
        if !minds(good) {
            continue;
        }
        let homes = town.eaten(good);
        let workshops = town.workshop_demand(good);
        let used = homes.saturating_add(workshops);
        if used > 0 {
            let made = town.harvest(good);
            if rows.is_empty() {
                rows.push(Row::Heading("Monthly output vs. demand".into()));
                rows.push(Row::Text(
                    "At current staffing, with supplies and space available. Excludes trade."
                        .into(),
                ));
            }
            let tone = if made < used { Tone::Bad } else { Tone::Good };
            rows.push(meter(&about.name, made, used, tone));
            if workshops > 0 {
                rows.push(Row::Text(format!(
                    "{homes} for homes + {workshops} for workshops"
                )));
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_books_add_up() {
        let game = crate::games().remove(0);
        let mut town = crate::new_town(game).unwrap();
        assert!(matches!(rows(&town)[0], Row::Text(_)));
        crate::demo::run(&mut town, 8_000);
        let months = town.months();
        assert!(months.len() > 3);
        for two in months.windows(2) {
            let change = two[1].tax - two[1].wages + two[1].other;
            assert_eq!(two[0].money + change, two[1].money);
        }
        let rows = rows(&town);
        let charts: Vec<&Vec<i32>> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Chart { values, .. } => Some(values),
                _ => None,
            })
            .collect();
        assert_eq!(charts.len(), 2);
        assert!(charts.iter().all(|c| c.len() == months.len()));
        assert!(rows.iter().any(|r| matches!(r, Row::Meter { .. })));
    }
}
