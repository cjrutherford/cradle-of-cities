//! Production order is a view. Never renumber content IDs used in saves.
use content::Adventure;
use sim::town::Town;

use super::words::name_of;

/// Keep the designer's order where possible. A workshop follows its suppliers,
/// and a store follows the producers it accepts, including secondary products.
pub fn order(a: &Adventure) -> Vec<usize> {
    let suppliers: Vec<Vec<usize>> = a
        .buildings
        .iter()
        .map(|b| {
            a.buildings
                .iter()
                .enumerate()
                .filter_map(|(i, source)| {
                    let makes = source
                        .makes
                        .as_ref()
                        .is_some_and(|m| b.takes().any(|g| g == m.good));
                    let supplies_market = source.stores.as_ref().is_some_and(|s| {
                        b.fetches
                            .as_ref()
                            .is_some_and(|f| f.goods.iter().any(|g| s.goods.contains(g)))
                    });
                    (makes || supplies_market).then_some(i)
                })
                .collect()
        })
        .collect();
    let mut shown = vec![false; a.buildings.len()];
    let mut sorted = Vec::with_capacity(shown.len());
    while sorted.len() < shown.len() {
        // Custom scenarios can bootstrap a circular recipe through trade.
        let mut left = (0..shown.len()).filter(|&i| !shown[i]);
        let i = left
            .find(|&i| suppliers[i].iter().all(|&j| shown[j]))
            .unwrap_or_else(|| shown.iter().position(|&done| !done).unwrap());
        shown[i] = true;
        sorted.push(i);
    }
    sorted
}

pub fn batch(a: &Adventure, kind: usize) -> Option<String> {
    let m = a.buildings[kind].makes.as_ref()?;
    let output = format!("{} {}", m.amount, name_of(&a.goods, &m.good));
    let inputs: Vec<_> = m
        .uses
        .iter()
        .map(|g| format!("{} {}", g.amount, name_of(&a.goods, &g.good)))
        .collect();
    let timing = match m.days {
        1 => "1 day".into(),
        d => format!("{d} days"),
    };
    let recipe = if inputs.is_empty() {
        output
    } else {
        format!("{} = {output}", inputs.join(" + "))
    };
    Some(format!("{recipe} per batch · {timing} at normal speed"))
}

/// One possible route for a shortage, not a claim about carts on the map.
/// A processor takes deliveries directly. Homes and building sites need stores.
#[derive(Default)]
pub struct Route {
    pub steps: Vec<usize>,
    pub import: Option<String>,
}

impl Route {
    pub fn describe(&self, a: &Adventure) -> String {
        // Parallel inputs go into the same processor, never into one another.
        let branches = self.steps.iter().any(|&k| {
            a.buildings[k]
                .makes
                .as_ref()
                .is_some_and(|m| m.uses.len() > 1)
        });
        self.import
            .iter()
            .map(String::as_str)
            .chain(self.steps.iter().map(|&k| a.buildings[k].name.as_str()))
            .collect::<Vec<_>>()
            .join(if branches { ", " } else { " > " })
    }

    pub fn missing(&self, town: &Town) -> Option<usize> {
        self.steps
            .iter()
            .copied()
            .find(|&k| !town.buildings().any(|(_, b)| b.kind == k))
    }
}

pub fn route(town: &Town, good: usize, stored: bool) -> Route {
    let rules = town.rules();
    let a = &rules.adventure;
    let mut route = Route::default();
    let mut visited = vec![false; a.goods.len()];
    // Prefer an existing supplier (e.g. a fishing wharf) to another way
    // of making the same good. Never recommend a locked chapter building.
    let choose = |test: &dyn Fn(usize) -> bool| {
        (0..rules.kinds.len())
            .filter(|&k| town.is_known(k) && test(k))
            .min_by_key(|&k| !town.buildings().any(|(_, b)| b.kind == k))
    };
    let mut pending = vec![(good, None)];
    while let Some((g, finish)) = pending.pop() {
        if let Some(k) = finish {
            route.steps.push(k);
            continue;
        }
        if visited[g] {
            continue;
        }
        visited[g] = true;
        if let Some(k) = choose(&|k| rules.kinds[k].makes.as_ref().is_some_and(|m| m.good == g)) {
            pending.push((g, Some(k)));
            let maker = rules.kinds[k].makes.as_ref().unwrap();
            pending.extend(maker.uses.iter().rev().map(|&(input, _)| (input, None)));
        } else if g == good
            && stored
            && let Some(city) = a
                .cities
                .iter()
                .find(|c| c.sells.iter().any(|d| d.good == a.goods[g].id))
            && let Some(k) = choose(&|k| rules.kinds[k].trades && rules.kinds[k].stores[g])
        {
            route.import = Some(city.name.clone());
            route.steps.push(k);
        }
    }
    if stored && !route.steps.is_empty() && route.import.is_none() {
        let store = |k: usize| rules.kinds[k].stores[good];
        if let Some(k) = choose(&|k| store(k) && !rules.kinds[k].trades).or_else(|| choose(&store))
        {
            route.steps.push(k);
        }
    }
    route
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_follow_recipes_and_do_not_reorder_save_ids() {
        let mut a = crate::games().remove(0);
        a.buildings.reverse();
        let kinds = order(&a);
        let position = |id: &str| kinds.iter().position(|&k| a.buildings[k].id == id).unwrap();
        assert!(position("olive-grove") < position("olive-press"));
        assert!(position("olive-press") < position("storehouse"));
        assert!(position("storehouse") < position("market"));
        let town = crate::new_town(a).unwrap();
        let a = &town.rules().adventure;
        let oil = content::find(&a.goods, "oil").unwrap();
        let route = route(&town, oil, true);
        assert_eq!(route.describe(a), "Olive grove > Olive press > Storehouse");
        assert_eq!(
            route.missing(&town),
            content::find(&a.buildings, "olive-grove")
        );
    }

    #[test]
    fn salt_fish_has_two_inputs_and_one_export_destination() {
        let a = crate::games()
            .into_iter()
            .find(|a| a.name == "The Salt Kings")
            .unwrap();
        let ids: Vec<_> = order(&a)
            .into_iter()
            .map(|k| a.buildings[k].id.as_str())
            .collect();
        let coast: Vec<_> = ids
            .into_iter()
            .filter(|id| matches!(*id, "fish-wharf" | "saltworks" | "curing-shed" | "harbour"))
            .collect();
        assert_eq!(coast, ["fish-wharf", "saltworks", "curing-shed", "harbour"]);
        let k = content::find(&a.buildings, "curing-shed").unwrap();
        assert!(
            batch(&a, k)
                .unwrap()
                .starts_with("10 food + 5 sea salt = 10 salt fish")
        );
    }

    #[test]
    fn imports_only_suggest_an_unlocked_trading_post() {
        for a in crate::games().into_iter().filter(|a| {
            matches!(
                a.name.as_str(),
                "The Lion of the Hills" | "The Oracle’s Warning"
            )
        }) {
            let town = crate::new_town(a).unwrap();
            let a = &town.rules().adventure;
            let marble = content::find(&a.goods, "marble").unwrap();
            let route = route(&town, marble, true);
            if a.name == "The Oracle’s Warning" {
                assert!(route.steps.is_empty());
            } else {
                assert_eq!(route.describe(a), "Paros > Trading post");
            }
        }
    }
}
