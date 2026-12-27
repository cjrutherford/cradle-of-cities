use crate::{
    Adventure, Building, Effect, Fits, Goal, Hint, Look, Map, Named, Need, OWN_PICTURE, Saying,
    Service, When, find, limits,
};

mod dangers;
mod field;
mod legends;
mod sounds;
mod story;
mod war;

/// Where in the adventure to look. Numbers are positions in its lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    About,
    Rules,
    Terrain(usize),
    Good(usize),
    Service(usize),
    Walker(usize),
    Building(usize),
    Event(usize),
    Picture(usize),
    God(usize),
    Hero(usize),
    Monster(usize),
    City(usize),
    Hazard(usize),
    Mood,
    Ruin(usize),
    Difficulty(usize),
    War,
    Troop(usize),
    Invasion(usize),
    Battlefield(usize),
    Formation(usize),
    Goals,
    Hints,
    Chapter(usize),
    Speaker(usize),
    Scene(usize),
    Sound(usize),
    /// What is played when: music, and the sounds of moments.
    Music,
    Map,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub place: Place,
    /// The game will not start until this is fixed. Otherwise it is a hint
    /// about something that is allowed but probably not meant.
    pub blocking: bool,
    pub text: String,
}

struct Report<'a> {
    adventure: &'a Adventure,
    found: Vec<Problem>,
}

/// One entry of the adventure being checked: where it is and what it is called.
#[derive(Clone, Copy)]
struct Entry<'a>(Place, &'a str);

/// What the creator calls it. They never see an id unless it leads nowhere.
fn called<'a, T: Named>(list: &'a [T], id: &'a str) -> &'a str {
    find(list, id).map_or(id, |i| list[i].name())
}

impl<'a> Report<'a> {
    fn add(&mut self, Entry(place, name): Entry, blocking: bool, text: String) {
        let text = match name {
            "" => text,
            name => format!("{name}: {text}"),
        };
        self.found.push(Problem {
            place,
            blocking,
            text,
        });
    }

    fn error(&mut self, at: Entry, text: impl Into<String>) {
        self.add(at, true, text.into());
    }

    fn hint(&mut self, at: Entry, text: impl Into<String>) {
        self.add(at, false, text.into());
    }

    fn range(&mut self, at: Entry, what: &str, value: i32, allowed: limits::Range) {
        if !allowed.contains(&value) {
            let (low, high) = (allowed.start(), allowed.end());
            self.error(
                at,
                format!("{what} is {value}; {low} to {high} is allowed."),
            );
        }
    }

    fn known<T: Named>(&mut self, at: Entry, list: &[T], id: &str) -> bool {
        let known = find(list, id).is_some();
        if !known {
            self.error(
                at,
                format!("refers to the {} “{id}”, which does not exist.", T::WHAT),
            );
        }
        known
    }

    fn goods(&mut self, at: Entry, what: &str, ids: &[String]) {
        for (i, id) in ids.iter().enumerate() {
            self.known(at, &self.adventure.goods, id);
            if ids[..i].contains(id) {
                self.error(at, format!("{what} “{id}” twice."));
            }
        }
    }

    fn list<T: Named>(&mut self, list: &[T], place: impl Fn(usize) -> Place) {
        if list.len() > limits::LIST {
            let most = limits::LIST;
            self.error(
                Entry(place(0), ""),
                format!("More than {most} of one kind."),
            );
        }
        for (i, item) in list.iter().enumerate() {
            let at = Entry(place(i), item.name());
            if item.name().trim().is_empty() {
                self.error(at, format!("A {} has no name.", T::WHAT));
            }
            if item.name().chars().count() > limits::NAME {
                self.error(
                    at,
                    format!("the name is longer than {} letters.", limits::NAME),
                );
            }
            if item.id().is_empty() || find(list, item.id()) != Some(i) {
                self.error(
                    at,
                    format!("another {} has the id “{}”.", T::WHAT, item.id()),
                );
            }
        }
    }

    fn look(&mut self, at: Entry, look: &Look) {
        self.range(at, "The height", look.height, limits::HEIGHT);
        self.sprite(at, &look.sprite);
    }

    /// Only the game knows its own pictures, so only the others are checked.
    fn sprite(&mut self, at: Entry, sprite: &str) {
        if self.gone(sprite) {
            self.hint(at, "its picture is gone, so it is drawn as a plain shape.");
        }
        let own = &self.adventure.pictures;
        if find(own, sprite).is_some_and(|i| own[i].story) {
            self.hint(
                at,
                "its picture is only for the story, so it is drawn as a plain shape.",
            );
        }
    }

    fn gone(&self, picture: &str) -> bool {
        picture.starts_with(OWN_PICTURE) && find(&self.adventure.pictures, picture).is_none()
    }

    fn pictures(&mut self) {
        for (i, picture) in self.adventure.pictures.iter().enumerate() {
            let at = Entry(Place::Picture(i), &picture.name);
            if !picture.id.starts_with(OWN_PICTURE) {
                self.error(
                    at,
                    format!("the id of a picture begins with “{OWN_PICTURE}”."),
                );
            }
            if let Some(walk) = picture.walk {
                self.range(at, "The number of steps", walk.steps, limits::STEPS);
                self.range(at, "The length of a round", walk.stride, limits::STRIDE);
            }
            let sides = [1, 4].map(|n| n * picture.steps());
            if !sides.contains(&picture.files.len()) {
                self.error(at, "has every step for one side, or for four.");
            }
            for file in &picture.files {
                if !story::is_file(file, ".png") {
                    self.error(at, format!("“{file}” is no name for a file here."));
                }
            }
            self.range(at, "The size", picture.size, limits::PICTURE_SIZE);
            let adventure = self.adventure;
            let looks = adventure.buildings.iter().flat_map(Building::looks);
            let walkers = adventure.walkers.iter().map(|w| &w.sprite);
            let ground = adventure.terrain.iter().map(|t| &t.sprite);
            let rules = [&adventure.rules.road_sprite, &adventure.rules.cliff_sprite];
            let mut used = looks.map(|l| &l.sprite).chain(walkers).chain(ground);
            let told = adventure.told_with().any(|name| name == picture.id);
            if picture.story && (picture.files.len() != 1 || picture.walk.is_some()) {
                self.error(
                    at,
                    "is for the story, so it has one image and does not walk.",
                );
            }
            if !told && !used.any(|s| *s == picture.id) && !rules.contains(&&picture.id) {
                self.hint(at, "nothing uses this picture.");
            }
        }
    }

    fn rules(&mut self) {
        let (at, rules) = (Entry(Place::Rules, ""), &self.adventure.rules);
        self.sprite(at, &rules.road_sprite);
        self.sprite(at, &rules.cliff_sprite);
        for (what, value, allowed) in [
            ("Starting money", rules.money, limits::MONEY),
            ("The cost of a road", rules.road_cost, limits::COST),
            ("The climb of a road", rules.road_climb, limits::CLIMB),
            (
                "The cost of a roadblock",
                rules.roadblock_cost,
                limits::COST,
            ),
            (
                "The length of a month",
                rules.days_per_month,
                limits::MONTH_DAYS,
            ),
            (
                "The share of people who work",
                rules.workers_per_100,
                limits::PERCENT,
            ),
            ("The wages", rules.wages, limits::WAGES),
            (
                "Settlers arriving at once",
                rules.settlers_at_once,
                limits::SETTLERS,
            ),
            ("Days to grow", rules.days_to_grow, limits::DAYS),
            ("Days to shrink", rules.days_to_shrink, limits::DAYS),
        ] {
            self.range(at, what, value, allowed);
        }
        self.known(at, &self.adventure.walkers, &rules.settler);
        if let Some(tax) = &rules.tax_service
            && self.known(at, &self.adventure.services, tax)
            && !self.adventure.gives(tax)
        {
            self.hint(at, "No building collects tax, so no house will pay any.");
        }
    }

    /// A home loses what does not last until the same walker comes again.
    fn lasts(&mut self, at: Entry, service: &Service) {
        let adventure = self.adventure;
        let mut longest: Option<(i32, &str)> = None;
        for b in &adventure.buildings {
            let round = b.round.as_ref();
            let Some(round) = round.filter(|r| r.services.contains(&service.id)) else {
                continue;
            };
            let walker = adventure.walkers.iter().find(|w| w.id == round.walker);
            let Some(walker) = walker else { continue };
            // There, and at most as far back.
            let walk = i64::from(round.tiles) * 200 / i64::from(walker.speed.tiles());
            let days = (walk + i64::from(round.rest_days)).min(i64::from(i32::MAX)) as i32;
            if longest.is_none_or(|(most, _)| days > most) {
                longest = Some((days, &b.name));
            }
        }
        if let Some((days, from)) = longest.filter(|&(days, _)| days > service.days) {
            self.hint(
                at,
                format!(
                    "lasts {} days, but the walker from the {from} can take {days} to come \
                     round again, so homes may lose it in between.",
                    service.days
                ),
            );
        }
    }

    fn home(&mut self, at: Entry, building: &Building) {
        let Some(home) = &building.home else { return };
        let works = building.makes.is_some()
            || building.stores.is_some()
            || building.fetches.is_some()
            || building.round.is_some();
        if works || building.jobs > 0 {
            self.error(at, "people live here, so it cannot also be a workplace.");
        }
        if !(1..=limits::LEVELS).contains(&home.levels.len()) {
            self.error(at, format!("needs 1 to {} levels.", limits::LEVELS));
        }
        for level in &home.levels {
            if level.name.trim().is_empty() {
                self.error(at, "a level has no name.");
            }
            self.range(at, "Room for people", level.room, limits::ROOM);
            self.range(at, "Tax", level.tax, limits::TAX);
            for need in &level.needs {
                match need {
                    Need::Good { good, percent } => {
                        self.range(at, "The part of a month's use", *percent, limits::NEED);
                        let sold =
                            |b: &Building| b.round.as_ref().is_some_and(|r| r.goods.contains(good));
                        if self.known(at, &self.adventure.goods, good)
                            && !self.adventure.buildings.iter().any(sold)
                        {
                            let text = format!(
                                "{} needs {}, which nobody hands out.",
                                level.name,
                                called(&self.adventure.goods, good)
                            );
                            self.hint(at, text);
                        }
                    }
                    Need::Service { service } => {
                        if self.known(at, &self.adventure.services, service)
                            && !self.adventure.gives(service)
                        {
                            let text = format!(
                                "{} needs {}, which nobody gives.",
                                level.name,
                                called(&self.adventure.services, service)
                            );
                            self.hint(at, text);
                        }
                    }
                    Need::Appeal { amount } => {
                        self.range(at, "The appeal it needs", *amount, limits::APPEAL_NEED);
                        let gives = |b: &Building| b.appeal.is_some_and(|a| a.amount > 0);
                        if !self.adventure.buildings.iter().any(gives) {
                            let text =
                                format!("{} needs appeal, which no building gives.", level.name);
                            self.hint(at, text);
                        }
                    }
                }
            }
        }
        if let Some(share) = home.workers_per_100 {
            self.range(at, "The share of people who work", share, limits::PERCENT);
        }
        if home.levels.first().is_some_and(|l| !l.needs.is_empty()) {
            self.hint(
                at,
                "the first level's needs are ignored, because settlers move in without them.",
            );
        }
    }

    fn work(&mut self, at: Entry, building: &Building) {
        let adventure = self.adventure;
        let all = &adventure.buildings;
        if let Some(terrain) = &building.beside {
            self.known(at, &adventure.terrain, terrain);
        }
        if let Some(makes) = &building.makes {
            self.range(at, "The amount made", makes.amount, limits::AMOUNT);
            self.range(at, "Days for a batch", makes.days, limits::DAYS);
            self.range(at, "Batches kept", makes.batches_kept, limits::BATCHES);
            self.range(at, "A cart's load", makes.load, limits::AMOUNT);
            self.known(at, &adventure.walkers, &makes.walker);
            if self.known(at, &adventure.goods, &makes.good)
                && !all.iter().any(|b| b.takes().any(|g| g == makes.good))
            {
                self.hint(
                    at,
                    format!(
                        "no building takes in {}.",
                        called(&adventure.goods, &makes.good)
                    ),
                );
            }
            let uses: Vec<String> = makes.uses.iter().map(|u| u.good.clone()).collect();
            self.goods(at, "uses", &uses);
            for used in &makes.uses {
                self.range(at, "The amount used", used.amount, limits::AMOUNT);
                let made = |b: &Building| b.makes.as_ref().is_some_and(|m| m.good == used.good);
                if !all.iter().any(made) {
                    self.hint(
                        at,
                        format!("nobody makes {}.", called(&adventure.goods, &used.good)),
                    );
                }
            }
            if let Some(terrain) = &makes.terrain
                && self.known(at, &adventure.terrain, terrain)
                && let Some(ground) = adventure.terrain.iter().find(|t| t.id == *terrain)
            {
                if !ground.buildable {
                    let text =
                        format!("must stand on {}, where nothing can be built.", ground.name);
                    self.error(at, text);
                } else if !adventure
                    .map
                    .ground
                    .iter()
                    .any(|r| r.contains(ground.symbol))
                {
                    self.hint(
                        at,
                        format!("the map has no {} to build it on.", ground.name),
                    );
                }
            }
        }
        if let Some(stores) = &building.stores {
            self.range(at, "Room for each good", stores.room, limits::AMOUNT);
            self.goods(at, "stores", &stores.goods);
        }
        if let Some(fetches) = &building.fetches {
            self.range(at, "Room for each good", fetches.room, limits::AMOUNT);
            self.range(at, "A load", fetches.load, limits::AMOUNT);
            self.known(at, &adventure.walkers, &fetches.walker);
            self.goods(at, "fetches", &fetches.goods);
            for good in &fetches.goods {
                let stored =
                    |b: &Building| b.stores.as_ref().is_some_and(|s| s.goods.contains(good));
                if !all.iter().any(stored) {
                    self.hint(
                        at,
                        format!(
                            "no building stores {} to fetch it from.",
                            called(&adventure.goods, good)
                        ),
                    );
                }
            }
        }
        let held: Vec<&str> = building.holds().collect();
        for (i, good) in held.iter().enumerate() {
            if held[..i].contains(good) {
                self.error(
                    at,
                    format!(
                        "{} can only come in one way: made, used, stored or fetched.",
                        called(&adventure.goods, good)
                    ),
                );
            }
        }
        if let Some(round) = &building.round {
            self.range(
                at,
                "The length of a round",
                round.tiles,
                limits::ROUND_TILES,
            );
            self.range(
                at,
                "Days between rounds",
                round.rest_days,
                limits::REST_DAYS,
            );
            self.range(at, "A walker's load", round.load, limits::AMOUNT);
            self.known(at, &adventure.walkers, &round.walker);
            self.goods(at, "hands out", &round.goods);
            for good in &round.goods {
                if !held.contains(&good.as_str()) {
                    self.error(
                        at,
                        format!(
                            "hands out {}, but never has any.",
                            called(&adventure.goods, good)
                        ),
                    );
                }
            }
            for service in &round.services {
                self.known(at, &adventure.services, service);
            }
            if round.goods.is_empty() && round.services.is_empty() {
                self.hint(at, "its walker brings nothing.");
            }
        }
    }

    fn goals(&mut self) {
        let adventure = self.adventure;
        let at = Entry(Place::Goals, "");
        self.aims(at, &adventure.goals, adventure.rules.months);
        self.hints(Place::Hints, "", &adventure.hints);
        let mut ends = !adventure.goals.is_empty();
        for (i, chapter) in adventure.chapters.iter().enumerate() {
            let at = Entry(Place::Chapter(i), &chapter.name);
            if !ends {
                self.hint(
                    at,
                    "never begins, because the part before it has no goal to reach.",
                );
            }
            ends = !chapter.goals.is_empty();
            if chapter.text.chars().count() > limits::DESCRIPTION {
                self.error(at, "its text is too long.");
            }
            self.aims(at, &chapter.goals, chapter.months);
            if let Some(n) = chapter.sustain {
                self.range(at, "Consecutive months", n, limits::MONTHS);
                if chapter.months.is_some_and(|limit| n > limit) {
                    self.error(at, "The required streak exceeds the time limit.");
                }
            }
            if let Some(g) = &chapter.mastery {
                self.goal(at, "Mastery", g);
            }
            if chapter.goals.is_empty() && (chapter.sustain.is_some() || chapter.mastery.is_some())
            {
                self.error(
                    at,
                    "Add a required goal before setting a streak or mastery target.",
                );
            }
            self.hints(at.0, &chapter.name, &chapter.hints);
            self.effects(at, &chapter.effects);
            if !chapter.colonies.is_empty()
                && (chapter.goals.is_empty()
                    || i + 1 == adventure.chapters.len()
                    || chapter.colonies.len() > 4)
            {
                self.error(
                    at,
                    "Use up to four colonies, with goals and a following episode for the return.",
                );
            }
            for colony in &chapter.colonies {
                if colony.name.trim().is_empty()
                    || colony.name.chars().count() > limits::NAME
                    || colony.text.chars().count() > limits::DESCRIPTION
                {
                    self.error(at, "Give the colony a short name and description.");
                }
                self.range(at, "Colony funds", colony.money, limits::MONEY);
                self.effects(at, &colony.rewards);
                let map = &colony.map;
                if self.drawn(at, map) {
                    let ((x, y), last) = (map.entrance, map.size() - 1);
                    if !(x == 0 || y == 0 || x == last || y == last) || !map.is_road(x, y) {
                        self.error(at, "A colony needs an entrance road at the edge.");
                    }
                }
            }
            for (j, id) in chapter.buildings.iter().enumerate() {
                if !self.known(at, &adventure.buildings, id) {
                    continue;
                }
                let earlier = adventure.chapters[..i].iter();
                let mut earlier = earlier.flat_map(|c| &c.buildings);
                if earlier.any(|b| b == id) || chapter.buildings[..j].contains(id) {
                    let name = called(&adventure.buildings, id);
                    self.hint(at, format!("{name} could be built already."));
                }
            }
        }
    }

    fn aims(&mut self, at: Entry, goals: &[Goal], months: Option<i32>) {
        if goals.len() > limits::LIST {
            self.error(at, format!("More than {} goals.", limits::LIST));
        }
        for goal in goals {
            self.goal(at, "A goal", goal);
        }
        if let Some(months) = months {
            self.range(at, "The number of months", months, limits::MONTHS);
            if goals.is_empty() {
                self.hint(at, "There is a time limit, but no goal to reach.");
            }
        }
    }

    fn hints(&mut self, place: Place, of: &str, hints: &[Hint]) {
        if hints.len() > limits::LIST {
            let text = format!("More than {} hints.", limits::LIST);
            self.error(Entry(place, of), text);
        }
        for (i, hint) in hints.iter().enumerate() {
            let name = match of {
                "" => format!("Hint {}", i + 1),
                of => format!("{of}, hint {}", i + 1),
            };
            let at = Entry(place, &name);
            self.goal(at, "The number to reach", &hint.until);
            if hint.text.trim().is_empty() {
                self.hint(at, "it says nothing.");
            }
            if hint.text.chars().count() > limits::DESCRIPTION {
                self.error(at, "its text is too long.");
            }
        }
    }

    fn sayings(&mut self, at: Entry, sayings: &[Saying]) {
        if sayings.len() > limits::LIST {
            self.error(at, format!("says more than {} things.", limits::LIST));
        }
        for (i, saying) in sayings.iter().enumerate() {
            let line = format!("line {}", i + 1);
            self.voice(at, &line, &saying.voice, &saying.text);
            if saying.text.trim().is_empty() {
                self.hint(at, "one of the things it says is empty.");
            }
            if saying.text.chars().count() > limits::SAYING {
                self.error(at, "one of the things it says is too long.");
            }
            let lacks = match &saying.when {
                Some(Fits::Attack) if self.adventure.invasions.is_empty() => "invasions",
                Some(Fits::Monster) if self.adventure.monsters.is_empty() => "monsters",
                Some(Fits::Struck) if self.adventure.hazards.is_empty() => "hazards",
                _ => "",
            };
            if !lacks.is_empty() {
                let text = format!("speaks of {lacks}, and there are none.");
                self.hint(at, text);
            }
            match &saying.when {
                Some(Fits::Short { good }) => {
                    self.known(at, &self.adventure.goods, good);
                }
                Some(Fits::Displeased { god, below }) => {
                    self.known(at, &self.adventure.gods, god);
                    self.range(at, "The favour", *below, limits::PERCENT);
                }
                Some(Fits::Unhappy { below }) => {
                    self.range(at, "The mood", *below, limits::PERCENT);
                    if self.adventure.mood.is_none() {
                        self.hint(at, "speaks of the mood, and people here have none.");
                    }
                }
                Some(Fits::Idle { above: percent } | Fits::Unfilled { below: percent }) => {
                    self.range(at, "The part of 100", *percent, limits::PERCENT);
                }
                _ => {}
            }
        }
    }

    fn events(&mut self) {
        for (i, event) in self.adventure.events.iter().enumerate() {
            let at = Entry(Place::Event(i), &event.name);
            if event.text.chars().count() > limits::DESCRIPTION {
                self.error(at, "its text is too long.");
            }
            match &event.when {
                When::Month { month, every } => {
                    self.range(at, "The month", *month, limits::MONTHS);
                    if let Some(every) = every {
                        self.range(at, "Months in between", *every, limits::MONTHS);
                    }
                }
                When::Reached { goal } => self.goal(at, "The number to reach", goal),
                When::Poor { below } => self.range(at, "The money", *below, limits::MONEY),
                When::Chance { percent, from } => {
                    self.range(at, "The chance", *percent, limits::PERCENT);
                    self.range(at, "The first month", *from, limits::MONTHS);
                }
                When::Displeased {
                    god,
                    below,
                    percent,
                } => {
                    self.known(at, &self.adventure.gods, god);
                    self.range(at, "The favour", *below, limits::PERCENT);
                    self.range(at, "The chance", *percent, limits::PERCENT);
                }
                When::Unhappy { below, percent } => {
                    self.range(at, "The mood", *below, limits::PERCENT);
                    self.range(at, "The chance", *percent, limits::PERCENT);
                    self.moody(at);
                }
                When::Hostile {
                    city,
                    below,
                    percent,
                } => {
                    self.known(at, &self.adventure.cities, city);
                    self.range(at, "The standing", *below, limits::PERCENT);
                    self.range(at, "The chance", *percent, limits::PERCENT);
                }
            }
            if let Some(chapter) = &event.chapter {
                self.known(at, &self.adventure.chapters, chapter);
            }
            self.effects(at, &event.effects);
            if let Some(ask) = &event.ask {
                self.range(at, "Days to answer", ask.days, limits::DAYS);
                self.effects(at, &ask.refused);
                if event.effects == ask.refused {
                    self.hint(at, "agreeing and refusing do the same.");
                }
            } else if event.effects.is_empty() && event.text.trim().is_empty() {
                self.hint(at, "it says nothing and does nothing.");
            }
        }
    }

    fn effects(&mut self, at: Entry, effects: &[Effect]) {
        let adventure = self.adventure;
        if effects.len() > limits::LIST {
            self.error(at, format!("does more than {} things.", limits::LIST));
        }
        for effect in effects {
            match effect {
                Effect::Money { amount } => {
                    self.range(at, "The money", *amount, limits::MONEY_CHANGE);
                }
                Effect::Goods { good, amount } => {
                    self.range(at, "The amount of goods", *amount, limits::GOODS_CHANGE);
                    self.stored(at, good);
                }
                Effect::Settlers { people } => {
                    self.range(at, "The number of settlers", *people, limits::AMOUNT);
                }
                Effect::Favour { god, change } => {
                    self.known(at, &adventure.gods, god);
                    self.range(at, "The change in favour", *change, limits::FAVOUR_CHANGE);
                }
                Effect::Standing { city, change } => {
                    self.known(at, &adventure.cities, city);
                    self.range(at, "The change in standing", *change, limits::FAVOUR_CHANGE);
                }
                Effect::Monster { monster } => {
                    self.known(at, &adventure.monsters, monster);
                }
                Effect::Mood { change } => {
                    self.range(at, "The change in mood", *change, limits::FAVOUR_CHANGE);
                    self.moody(at);
                }
                Effect::Leave { percent } => {
                    self.range(at, "The share that leaves", *percent, limits::PERCENT);
                }
                Effect::Strike { hazard, buildings } => {
                    self.known(at, &adventure.hazards, hazard);
                    self.range(at, "The number of buildings", *buildings, limits::STRUCK);
                }
                Effect::Invasion { invasion } => {
                    self.known(at, &adventure.invasions, invasion);
                }
                Effect::Wreck { buildings } => {
                    self.range(at, "The number of buildings", *buildings, limits::STRUCK);
                }
                Effect::Output {
                    buildings,
                    percent,
                    months,
                }
                | Effect::Price {
                    buildings,
                    percent,
                    months,
                } => {
                    self.range(at, "The percentage", *percent, limits::CHANGE);
                    self.range(at, "The number of months", *months, limits::MONTHS);
                    if buildings.is_empty() {
                        self.hint(at, "it changes something, but for no building.");
                    }
                    for id in buildings {
                        let idle = |b: &Building| b.id == *id && b.makes.is_none();
                        if self.known(at, &adventure.buildings, id)
                            && matches!(effect, Effect::Output { .. })
                            && adventure.buildings.iter().any(idle)
                        {
                            let name = called(&adventure.buildings, id);
                            self.hint(at, format!("{name} makes nothing to begin with."));
                        }
                    }
                }
            }
        }
    }

    fn goal(&mut self, at: Entry, what: &str, goal: &Goal) {
        let kinds = &self.adventure.buildings;
        let count = match goal {
            Goal::People { count } => *count,
            Goal::Served { service, count } => {
                self.known(at, &self.adventure.services, service);
                *count
            }
            Goal::Money { amount } => *amount,
            Goal::Exported { good, amount }
            | Goal::Produced { good, amount }
            | Goal::Stored { good, amount } => {
                self.known(at, &self.adventure.goods, good);
                *amount
            }
            Goal::Working { building, count } | Goal::Buildings { building, count } => {
                self.known(at, kinds, building);
                *count
            }
            Goal::Residents {
                building,
                level,
                count,
            }
            | Goal::Homes {
                building,
                level,
                count,
            } => {
                if self.known(at, kinds, building) {
                    let found = kinds.iter().find(|b| b.id == *building);
                    let home = found.and_then(|b| b.home.as_ref());
                    if home.is_none_or(|h| *level >= h.levels.len()) {
                        self.error(
                            at,
                            format!("{} has no such level.", called(kinds, building)),
                        );
                    }
                }
                *count
            }
            Goal::Favour { god, amount } => {
                self.known(at, &self.adventure.gods, god);
                self.range(at, "The favour", *amount, limits::PERCENT);
                1
            }
            Goal::Hero { hero } => {
                self.known(at, &self.adventure.heroes, hero);
                1
            }
            Goal::Beaten { monster, count } => {
                self.known(at, &self.adventure.monsters, monster);
                *count
            }
            Goal::Shipments { city, count } => {
                let cities = &self.adventure.cities;
                if self.known(at, cities, city)
                    && cities.iter().any(|c| c.id == *city && c.sells.is_empty())
                {
                    self.error(at, "the shipment partner has no goods to deliver.");
                }
                *count
            }
            Goal::TradeSurplus { city, amount } => {
                self.known(at, &self.adventure.cities, city);
                *amount
            }
            Goal::Joined { city } => {
                self.known(at, &self.adventure.cities, city);
                1
            }
            Goal::Soldiers { troop, count } => {
                self.known(at, &self.adventure.troops, troop);
                *count
            }
            Goal::Repelled { invasion, count } => {
                self.known(at, &self.adventure.invasions, invasion);
                *count
            }
            Goal::Ruled { city } => {
                let cities = &self.adventure.cities;
                if self.known(at, cities, city)
                    && cities.iter().any(|c| c.id == *city && c.army.is_none())
                {
                    self.error(at, "that city has no army to march against.");
                }
                1
            }
        };
        self.range(at, what, count, limits::COUNT);
    }

    /// What every map needs. Says whether it can be looked at any further.
    fn drawn(&mut self, at: Entry, map: &Map) -> bool {
        if let Err(text) = map.check_shape() {
            self.error(at, text);
            return false;
        }
        let symbol = |c: char| self.adventure.terrain.iter().any(|t| t.symbol == c);
        if let Some(c) = map
            .ground
            .iter()
            .flat_map(|r| r.chars())
            .find(|&c| !symbol(c))
        {
            self.error(at, format!("No terrain has the symbol “{c}”."));
        }
        if map
            .roads
            .iter()
            .any(|r| r.contains(|c| c != '#' && c != '.'))
        {
            self.error(at, "Roads are drawn with # and everything else with a dot.");
        }
        true
    }

    fn map(&mut self) {
        let (at, map) = (Entry(Place::Map, ""), &self.adventure.map);
        if !self.drawn(at, map) {
            return;
        }
        let ((x, y), last) = (map.entrance, map.size() - 1);
        let edge = x == 0 || y == 0 || x == last || y == last;
        if !map.is_road(x, y) || !edge {
            self.error(at, "Settlers need a road at the map's edge to arrive by.");
        }
    }
}

impl Adventure {
    fn gives(&self, service: &str) -> bool {
        let gives = |b: &Building| {
            let round = b.round.as_ref();
            round.is_some_and(|r| r.services.iter().any(|s| s == service))
        };
        self.buildings.iter().any(gives)
    }

    /// Everything wrong or doubtful, worst first.
    pub fn problems(&self) -> Vec<Problem> {
        let mut report = Report {
            adventure: self,
            found: Vec::new(),
        };
        let about = Entry(Place::About, "");
        if self.name.trim().is_empty() || self.name.chars().count() > limits::NAME {
            report.error(
                about,
                format!(
                    "The adventure needs a name of up to {} letters.",
                    limits::NAME
                ),
            );
        }
        if self.description.chars().count() > limits::DESCRIPTION {
            report.error(about, "The description is too long.");
        }
        if self.author.chars().count() > limits::NAME {
            report.error(about, "The author's name is too long.");
        }
        if self.licence.chars().count() > limits::LICENCE {
            report.error(about, "The licence is too long. Its name is enough.");
        }
        if !limits::VERSION.contains(&self.version) {
            report.error(about, "The version cannot be that number.");
        }
        if self.next.chars().count() > limits::NAME {
            report.error(about, "The name of the next adventure is too long.");
        }
        if !self.next.is_empty() && self.next == self.name {
            report.error(about, "The adventure cannot be followed by itself.");
        }
        report.rules();
        report.list(&self.terrain, Place::Terrain);
        if self.terrain.is_empty() {
            report.error(
                Entry(Place::Map, ""),
                "There is no terrain to make a map of.",
            );
        }
        for (i, terrain) in self.terrain.iter().enumerate() {
            let at = Entry(Place::Terrain(i), &terrain.name);
            report.sprite(at, &terrain.sprite);
            if !terrain.symbol.is_ascii_graphic() {
                report.error(at, "the symbol must be a plain letter, digit or sign.");
            }
            if self.terrain[..i].iter().any(|t| t.symbol == terrain.symbol) {
                report.error(
                    at,
                    format!("the symbol “{}” is already taken.", terrain.symbol),
                );
            }
        }
        report.list(&self.goods, Place::Good);
        for (i, good) in self.goods.iter().enumerate() {
            let at = Entry(Place::Good(i), &good.name);
            report.range(
                at,
                "Monthly use by 100 people",
                good.monthly_use,
                limits::AMOUNT,
            );
        }
        report.list(&self.services, Place::Service);
        for (i, service) in self.services.iter().enumerate() {
            let at = Entry(Place::Service(i), &service.name);
            report.range(at, "How long a visit lasts", service.days, limits::DAYS);
            report.lasts(at, service);
        }
        report.list(&self.walkers, Place::Walker);
        for (i, walker) in self.walkers.iter().enumerate() {
            let at = Entry(Place::Walker(i), &walker.name);
            report.sprite(at, &walker.sprite);
            report.sayings(at, &walker.sayings);
        }
        report.list(&self.buildings, Place::Building);
        if !self.buildings.iter().any(|b| b.home.is_some()) {
            report.hint(
                about,
                "Nobody can live here: there is no building with homes.",
            );
        }
        for (i, building) in self.buildings.iter().enumerate() {
            let at = Entry(Place::Building(i), &building.name);
            if building.description.chars().count() > limits::DESCRIPTION {
                report.error(at, "the description is too long.");
            }
            if building.category.trim().is_empty() {
                report.error(at, "needs a category to be found under.");
            }
            report.range(at, "The size", building.size, limits::SIZE);
            report.range(at, "The cost", building.cost, limits::COST);
            report.range(at, "The number of jobs", building.jobs, limits::JOBS);
            if let Some(appeal) = building.appeal {
                report.range(at, "The appeal", appeal.amount, limits::APPEAL);
                report.range(
                    at,
                    "The reach of its appeal",
                    appeal.reach,
                    limits::APPEAL_REACH,
                );
            }
            report.range(
                at,
                "The distance to a road",
                building.road_reach,
                limits::ROAD_REACH,
            );
            building.looks().for_each(|l| report.look(at, l));
            report.home(at, building);
            report.work(at, building);
            report.site(at, building);
            report.risks(at, building);
            report.defence(at, building);
        }
        report.list(&self.events, Place::Event);
        report.events();
        report.list(&self.chapters, Place::Chapter);
        report.legends();
        report.dangers();
        report.war();
        report.fields();
        report.story();
        report.sounds();
        report.list(&self.pictures, Place::Picture);
        report.pictures();
        report.goals();
        report.map();
        report.found.sort_by_key(|p| !p.blocking);
        report.found
    }

    /// Only what stops the game from running it.
    pub fn blocking_problems(&self) -> Vec<Problem> {
        let mut all = self.problems();
        all.retain(|p| p.blocking);
        all
    }
}
