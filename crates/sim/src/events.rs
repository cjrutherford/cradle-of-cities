//! What the adventure makes happen: when, what it does, and what the player
//! answers.

use crate::rules::{GoodId, KindId};
use crate::town::{Job, Refusal, Town};
use content::{Adventure, Effect, TICKS_PER_DAY, When, find, limits};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// The oldest is forgotten when a player leaves more than this unread.
const MOST_NEWS: usize = 20;

/// Something the player has yet to read or answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum News {
    /// By position in the adventure's events.
    Event { event: usize, what: Telling },
    /// By position in the adventure's chapters: it has begun.
    Chapter { chapter: usize },
    /// By position in the adventure's monsters.
    Monster { monster: usize, does: Omen },
    /// By position in the adventure's hazards: it has struck such a building.
    Hazard { hazard: usize, kind: KindId },
    /// By position in the adventure's invasions.
    Invasion { invasion: usize, does: Raid },
    /// The town's soldiers have fought at this city. How many fell on each side.
    March {
        city: usize,
        won: bool,
        ours: i32,
        theirs: i32,
    },
}

/// What an invasion does, with how many fell on each side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Raid {
    Comes,
    Beaten { ours: i32, theirs: i32 },
    Wins { ours: i32, theirs: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Omen {
    Comes,
    /// It has wrecked enough.
    Leaves,
    Beaten,
}

impl News {
    /// If it is a question, which event asks it and until when.
    pub fn asks(self) -> Option<(usize, u64)> {
        match self {
            Self::Event {
                event,
                what: Telling::Asks { until },
            } => Some((event, until)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Telling {
    Happened,
    /// Waits for an answer until this tick.
    Asks {
        until: u64,
    },
    /// No answer came in time, which was taken for a refusal.
    Late,
}

/// Some buildings work or cost differently for a while.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
struct Change {
    kinds: Vec<KindId>,
    of: Changed,
    percent: i32,
    until: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Changed {
    Output,
    Price,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Happenings {
    /// By event: how often it has happened.
    times: Vec<u64>,
    changes: Vec<Change>,
    /// Oldest first.
    news: VecDeque<News>,
}

impl Happenings {
    pub(crate) fn new(events: usize) -> Self {
        Self {
            times: vec![0; events],
            ..Self::default()
        }
    }

    /// Whether everything in it exists.
    pub(crate) fn is_sound(&self, adventure: &Adventure, kinds: usize) -> bool {
        let events = &adventure.events;
        self.times.len() == events.len()
            && self
                .changes
                .iter()
                .all(|c| c.kinds.iter().all(|&k| k < kinds) && limits::CHANGE.contains(&c.percent))
            && self.news.iter().all(|n| match *n {
                News::Chapter { chapter } => chapter < adventure.chapters.len(),
                News::Monster { monster, .. } => monster < adventure.monsters.len(),
                News::Hazard { hazard, kind } => hazard < adventure.hazards.len() && kind < kinds,
                News::Invasion { invasion, .. } => invasion < adventure.invasions.len(),
                News::March { city, .. } => city < adventure.cities.len(),
                News::Event { event, .. } => events
                    .get(event)
                    .is_some_and(|e| n.asks().is_none() || e.ask.is_some()),
            })
    }

    pub(crate) fn tell(&mut self, news: News) {
        if self.news.len() >= MOST_NEWS
            && let Some(oldest) = self.news.iter().position(|n| n.asks().is_none())
        {
            self.news.remove(oldest);
        }
        self.news.push_back(news);
    }

    pub(crate) fn dismiss_chapters_through(&mut self, index: usize) {
        self.news
            .retain(|news| !matches!(news, News::Chapter{chapter} if *chapter<=index));
    }

    fn asks(&self, event: usize) -> bool {
        let asked = |n: &News| n.asks().is_some_and(|(e, _)| e == event);
        self.news.iter().any(asked)
    }
}

impl Town {
    /// What to show the player next, until a [`Command::Answer`].
    ///
    /// [`Command::Answer`]: crate::town::Command::Answer
    pub fn news(&self) -> Option<News> {
        self.happenings.news.front().copied()
    }

    /// What this kind of building costs now.
    pub fn price(&self, kind: KindId) -> i32 {
        let usual = i64::from(self.rules.kinds[kind].cost);
        (usual * i64::from(self.percent(kind, Changed::Price)) / 100) as i32
    }

    /// How fast this kind of building makes things now, in percent of usual.
    pub fn output(&self, kind: KindId) -> i32 {
        self.percent(kind, Changed::Output)
    }

    /// Changes at the same time multiply.
    fn percent(&self, kind: KindId, of: Changed) -> i32 {
        let now = |c: &&Change| c.of == of && c.until > self.tick && c.kinds.contains(&kind);
        let all = self.happenings.changes.iter().filter(now);
        let most = *limits::CHANGE.end();
        all.fold(100, |all, c| (all * c.percent / 100).min(most))
    }

    /// How many ticks of work this tick counts for, so that over time it comes
    /// to exactly the percentage.
    pub(crate) fn worth(&self, kind: KindId) -> i32 {
        let percent = self.output(kind) as u64;
        (self.tick * percent / 100 - (self.tick - 1) * percent / 100) as i32
    }

    /// Once a day.
    pub(crate) fn happen(&mut self) {
        let rules = self.rules.clone();
        let events = &rules.adventure.events;
        let tick = self.tick;
        self.happenings.changes.retain(|c| c.until > tick);
        for (i, event) in events.iter().enumerate() {
            let late = |n: &News| n.asks().is_some_and(|(e, until)| e == i && until <= tick);
            if let Some(at) = self.happenings.news.iter().position(late) {
                self.happenings.news.remove(at);
                let what = Telling::Late;
                self.happenings.tell(News::Event { event: i, what });
                if let Some(ask) = &event.ask {
                    self.affect(&ask.refused);
                }
            }
        }
        let chapter = self.later_chapter().map(|c| c.id.clone());
        let day = TICKS_PER_DAY as u64;
        let new_month = (tick - day).is_multiple_of(rules.month as u64);
        for (i, event) in events.iter().enumerate() {
            if event.chapter.is_some() && event.chapter != chapter {
                continue;
            }
            let month = match event.chapter {
                Some(_) => self.chapter_month() + 1,
                None => self.month() + 1,
            };
            let times = self.happenings.times[i];
            let now = match &event.when {
                &When::Month {
                    month: first,
                    every,
                } => {
                    let since = month.checked_sub(first as u64);
                    since.is_some_and(|since| match every {
                        Some(every) => since / every as u64 >= times,
                        None => times == 0,
                    })
                }
                When::Reached { goal } => {
                    let (have, want) = self.progress(goal);
                    times == 0 && have >= want
                }
                &When::Poor { below } => times == 0 && self.money < below,
                &When::Chance { percent, from } => {
                    new_month && month >= from as u64 && self.rng.below(100) < percent as u32
                }
                When::Displeased {
                    god,
                    below,
                    percent,
                } => {
                    let god = find(&rules.adventure.gods, god);
                    new_month
                        && god.is_some_and(|g| self.favour(g) < *below)
                        && self.rng.below(100) < *percent as u32
                }
                When::Hostile {
                    city,
                    below,
                    percent,
                } => {
                    let city = find(&rules.adventure.cities, city);
                    new_month
                        && city.is_some_and(|c| self.standing(c) < *below && !self.rules_city(c))
                        && self.rng.below(100) < *percent as u32
                }
                &When::Unhappy { below, percent } => {
                    new_month
                        && self.mood().is_some_and(|mood| mood < below)
                        && self.rng.below(100) < percent as u32
                }
            };
            if !now || self.happenings.asks(i) {
                continue;
            }
            self.happenings.times[i] += 1;
            match &event.ask {
                Some(ask) => {
                    let until = tick + ask.days as u64 * day;
                    let what = Telling::Asks { until };
                    self.happenings.tell(News::Event { event: i, what });
                }
                None => {
                    let what = Telling::Happened;
                    self.happenings.tell(News::Event { event: i, what });
                    self.affect(&event.effects);
                }
            }
        }
    }

    /// Tells of the chapter that has just begun, and does what it does.
    pub(crate) fn begin_chapter(&mut self) {
        let rules = self.rules.clone();
        let Some(chapter) = self.chapter().checked_sub(1) else {
            return;
        };
        self.happenings.tell(News::Chapter { chapter });
        self.affect(&rules.adventure.chapters[chapter].effects);
    }

    pub(crate) fn check_answer(&self, yes: bool) -> Result<(), Refusal> {
        let news = self.news().ok_or(Refusal::NothingThere)?;
        match news.asks() {
            Some((event, _)) if yes => self.can_give(&self.rules.adventure.events[event].effects),
            _ => Ok(()),
        }
    }

    /// Only after `check_answer`.
    pub(crate) fn answer(&mut self, yes: bool) {
        let Some(news) = self.happenings.news.pop_front() else {
            return;
        };
        let rules = self.rules.clone();
        if let Some((event, _)) = news.asks() {
            let event = &rules.adventure.events[event];
            if let (false, Some(ask)) = (yes, &event.ask) {
                self.affect(&ask.refused);
            } else if yes {
                self.affect(&event.effects);
            }
        }
    }

    /// Whether the town has all that these take.
    pub(crate) fn can_give(&self, effects: &[Effect]) -> Result<(), Refusal> {
        let goods = &self.rules.adventure.goods;
        let (mut money, mut taken) = (0, vec![0; goods.len()]);
        for effect in effects {
            match effect {
                Effect::Money { amount } => money += i64::from(*amount.min(&0)),
                Effect::Goods { good, amount } => {
                    if let Some(good) = find(goods, good) {
                        taken[good] += i64::from(*amount.min(&0));
                    }
                }
                _ => {}
            }
        }
        if money + i64::from(self.money) < 0 && money < 0 {
            return Err(Refusal::NoMoney);
        }
        self.can_spare(&taken)
    }

    /// Whether the stores have as much as this takes from them, by good. What
    /// is taken is below 0.
    pub(crate) fn can_spare(&self, taken: &[i64]) -> Result<(), Refusal> {
        let short = |&good: &GoodId| taken[good] + i64::from(self.stored(good)) < 0;
        match (0..taken.len()).find(short) {
            Some(good) => Err(Refusal::NotEnough(good)),
            None => Ok(()),
        }
    }

    /// Takes what there is, if that is less.
    pub(crate) fn affect(&mut self, effects: &[Effect]) {
        let rules = self.rules.clone();
        for effect in effects {
            match effect {
                Effect::Money { amount } if *amount < 0 => {
                    self.money -= amount.saturating_neg().min(self.money.max(0));
                }
                Effect::Money { amount } => self.money = self.money.saturating_add(*amount),
                Effect::Goods { good, amount } => {
                    if let Some(good) = find(&rules.adventure.goods, good) {
                        self.goods_change(good, *amount);
                    }
                }
                Effect::Output {
                    buildings,
                    percent,
                    months,
                } => self.change(Changed::Output, buildings, *percent, *months),
                Effect::Price {
                    buildings,
                    percent,
                    months,
                } => self.change(Changed::Price, buildings, *percent, *months),
                Effect::Settlers { people } => self.welcome(*people),
                Effect::Favour { god, change } => {
                    if let Some(god) = find(&rules.adventure.gods, god) {
                        self.please(god, *change);
                    }
                }
                Effect::Standing { city, change } => {
                    if let Some(city) = find(&rules.adventure.cities, city) {
                        self.befriend(city, *change);
                    }
                }
                Effect::Monster { monster } => {
                    if let Some(monster) = find(&rules.adventure.monsters, monster) {
                        self.rouse(monster);
                    }
                }
                Effect::Mood { change } => self.cheer(*change),
                Effect::Leave { percent } => self.drive_out(*percent),
                Effect::Strike { hazard, buildings } => self.strike_some(hazard, *buildings),
                Effect::Invasion { invasion } => self.send_invasion(invasion),
                Effect::Wreck { buildings } => self.wreck_some(*buildings),
            }
        }
    }

    fn change(&mut self, of: Changed, buildings: &[String], percent: i32, months: i32) {
        let known = &self.rules.adventure.buildings;
        let change = Change {
            kinds: buildings.iter().filter_map(|b| find(known, b)).collect(),
            of,
            percent,
            until: self.tick + months as u64 * self.rules.month as u64,
        };
        self.happenings.changes.push(change);
    }

    /// Stores take what they have room for, and give what they have, the
    /// oldest first.
    pub(crate) fn goods_change(&mut self, good: GoodId, amount: i32) {
        let stores = self
            .buildings
            .iter()
            .filter(|(_, b)| self.kind(b).stores[good]);
        let stores: Vec<u32> = stores.map(|(&id, _)| id).collect();
        let mut left = amount.abs();
        for id in stores {
            let room = self.free(id, good);
            let Some(b) = self.buildings.get_mut(&id) else {
                continue;
            };
            let moved = left.min(if amount > 0 { room } else { b.stock[good] });
            left -= moved;
            if amount > 0 {
                b.stock[good] += moved;
                self.totals[good].made += i64::from(moved);
            } else {
                b.stock[good] -= moved;
                self.totals[good].lost += i64::from(moved);
            }
        }
    }

    /// A group for every home with room, until all are on their way.
    fn welcome(&mut self, mut people: i32) {
        let homes: Vec<u32> = self.buildings.keys().copied().collect();
        for house in homes {
            let group = self.beds(house).min(people);
            if group > 0 {
                people -= group;
                let looks = self.rules.settler;
                let job = Job::Settle {
                    house,
                    people: group,
                };
                self.send(self.entrance(), looks, job);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::{Command, reference_town};
    use content::{Ask, Event, Goal, Roaming};

    const MONTH: u32 = 40 * TICKS_PER_DAY as u32;

    fn event(when: When, effects: Vec<Effect>) -> Event {
        Event {
            sound: None,
            id: "test".into(),
            name: "Test".into(),
            text: String::new(),
            when,
            chapter: None,
            effects,
            ask: None,
            scene: None,
        }
    }

    fn in_month(month: i32) -> When {
        When::Month { month, every: None }
    }

    /// The reference town with only these events, and months of 40 days.
    fn town(mut events: Vec<Event>) -> Town {
        for (i, event) in events.iter_mut().enumerate() {
            event.id = i.to_string();
        }
        let old = reference_town(Roaming::Patrol);
        let mut saved: serde_json::Value = serde_json::from_str(&old.save()).unwrap();
        let mut adventure: Adventure = serde_json::from_value(saved["adventure"].take()).unwrap();
        adventure.rules.days_per_month = 40;
        saved["happenings"]["times"] = vec![0; events.len()].into();
        adventure.events = events;
        saved["adventure"] = serde_json::to_value(adventure).unwrap();
        Town::load(&saved.to_string()).unwrap()
    }

    fn run(town: &mut Town, ticks: u32) {
        for _ in 0..ticks {
            town.step();
            for good in 0..town.totals.len() {
                let t = town.totals(good);
                assert_eq!(t.made, t.used + t.lost + town.present(good));
            }
        }
    }

    fn good(town: &Town, id: &str) -> GoodId {
        find(&town.rules().adventure.goods, id).unwrap()
    }

    #[test]
    fn a_date_a_goal_and_a_chance_each_come_when_they_should() {
        let every = When::Month {
            month: 2,
            every: Some(2),
        };
        let people = Goal::People { count: 30 };
        let mut town = town(vec![
            event(in_month(1), vec![]),
            event(every, vec![]),
            event(When::Reached { goal: people }, vec![]),
            event(
                When::Chance {
                    percent: 100,
                    from: 3,
                },
                vec![],
            ),
            event(
                When::Chance {
                    percent: 50,
                    from: 1,
                },
                vec![],
            ),
        ]);
        run(&mut town, TICKS_PER_DAY as u32);
        assert_eq!(town.happenings.times[..4], [1, 0, 0, 0]);
        while town.people() < 30 {
            assert_eq!(town.happenings.times[2], 0);
            run(&mut town, 1);
        }
        run(&mut town, TICKS_PER_DAY as u32);
        assert_eq!(town.happenings.times[2], 1);
        let left = MONTH * 40 + 100 - town.ticks() as u32;
        run(&mut town, left);
        // Month 41: from month 2 every other month, and from month 3 every one.
        assert_eq!(town.happenings.times[..4], [1, 20, 1, 39]);
        assert!((8..=32).contains(&town.happenings.times[4]));
        assert_eq!(town.happenings.news.len(), MOST_NEWS);
    }

    #[test]
    fn help_comes_once_when_money_is_short() {
        let help = Effect::Money { amount: 100 };
        let mut town = town(vec![event(When::Poor { below: 50 }, vec![help])]);
        town.money = 50;
        run(&mut town, TICKS_PER_DAY as u32);
        assert_eq!(town.happenings.times, [0]);
        for _ in 0..2 {
            town.money = -20;
            run(&mut town, TICKS_PER_DAY as u32);
        }
        assert_eq!((town.happenings.times[0], town.money()), (1, -20));
    }

    #[test]
    fn it_takes_no_more_than_there_is() {
        let take = Effect::Goods {
            good: "food".into(),
            amount: -10_000,
        };
        let give = Effect::Goods {
            good: "food".into(),
            amount: 10_000,
        };
        let rob = Effect::Money { amount: -1_000_000 };
        let mut town = town(vec![
            event(in_month(3), vec![give]),
            event(in_month(4), vec![take, rob]),
        ]);
        let food = good(&town, "food");
        run(&mut town, 2 * MONTH - 1);
        let before = town.stored(food);
        run(&mut town, 1);
        let room: i32 = town
            .buildings
            .values()
            .map(|b| match town.kind(b).stores[food] {
                true => town.kind(b).room[food],
                false => 0,
            })
            .sum();
        assert!(before < town.stored(food) && town.stored(food) <= room);
        run(&mut town, MONTH);
        assert_eq!((town.stored(food), town.money()), (0, 0));
    }

    #[test]
    fn a_change_lasts_as_long_as_it_says_and_is_exact() {
        let farm = || vec!["farm".to_string()];
        let (percent, months) = (50, 2);
        let mut town = town(vec![event(
            in_month(2),
            vec![
                Effect::Output {
                    buildings: farm(),
                    percent,
                    months,
                },
                Effect::Price {
                    buildings: farm(),
                    percent: 150,
                    months,
                },
            ],
        )]);
        let farm = find(&town.rules().adventure.buildings, "farm").unwrap();
        let usual = town.price(farm);
        run(&mut town, MONTH - 1);
        assert_eq!((town.output(farm), town.price(farm)), (100, usual));
        run(&mut town, 1);
        assert_eq!((town.output(farm), town.price(farm)), (50, usual * 3 / 2));
        let mut worth = 0;
        for _ in 0..2 * MONTH {
            worth += town.worth(farm);
            run(&mut town, 1);
        }
        assert_eq!(worth, MONTH as i32);
        assert_eq!((town.output(farm), town.price(farm)), (100, usual));
    }

    #[test]
    fn a_request_can_be_met_refused_or_forgotten() {
        let mut asks = event(
            in_month(1),
            vec![
                Effect::Goods {
                    good: "food".into(),
                    amount: -20,
                },
                Effect::Money { amount: 100 },
            ],
        );
        asks.ask = Some(Ask {
            days: 200,
            refused: vec![Effect::Money { amount: -5 }],
        });
        let mut town = town(vec![asks]);
        let food = good(&town, "food");
        run(&mut town, TICKS_PER_DAY as u32);
        let yes = Command::Answer(true);
        assert_eq!(town.apply(&yes), Err(Refusal::NotEnough(food)));
        let mut refused = town.clone();
        assert_eq!(refused.apply(&Command::Answer(false)), Ok(0));
        assert_eq!(refused.money(), town.money() - 5);
        assert_eq!(refused.news(), None);
        let mut forgotten = town.clone();
        run(&mut forgotten, 200 * TICKS_PER_DAY as u32);
        let what = Telling::Late;
        assert_eq!(forgotten.news(), Some(News::Event { event: 0, what }));
        while town.stored(food) < 20 {
            run(&mut town, 1);
        }
        let (money, stored) = (town.money(), town.stored(food));
        assert_eq!(town.apply(&yes), Ok(0));
        assert_eq!(town.money(), money + 100);
        assert_eq!(town.stored(food), stored - 20);
        assert_eq!(town.apply(&yes), Err(Refusal::NothingThere));
        run(&mut town, 100);
    }

    #[test]
    fn settlers_come_at_once_but_only_to_homes_with_room() {
        let come = Effect::Settlers { people: 60 };
        let mut town = town(vec![event(in_month(1), vec![come])]);
        run(&mut town, TICKS_PER_DAY as u32);
        let coming: i32 = (town.walkers.iter())
            .map(|w| match w.job {
                Job::Settle { people, .. } => people,
                _ => 0,
            })
            .sum();
        assert!(coming >= 60, "{coming}");
        run(&mut town, MONTH * 3);
        for b in town.buildings.values() {
            let level = town.kind(b).levels.get(b.level);
            assert!(b.people <= level.map_or(0, |l| l.room));
        }
    }
}
