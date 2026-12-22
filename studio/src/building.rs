//! What a creator types in to describe one building, and the rules it must meet.

use serde::{Deserialize, Serialize};

pub const NAME_MAX: usize = 40;
pub const DESCRIPTION_MAX: usize = 300;
pub const TILES_MAX: u8 = 6;
pub const COST_MAX: u32 = 10_000;
pub const JOBS_MAX: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Housing,
    Food,
    Industry,
    Storage,
    Culture,
    Worship,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Housing,
        Self::Food,
        Self::Industry,
        Self::Storage,
        Self::Culture,
        Self::Worship,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Housing => "Housing",
            Self::Food => "Food",
            Self::Industry => "Industry",
            Self::Storage => "Storage",
            Self::Culture => "Culture",
            Self::Worship => "Worship",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub name: String,
    pub description: String,
    pub category: Category,
    /// Length of one side; buildings are square.
    pub tiles: u8,
    pub cost: u32,
    pub jobs: u32,
    pub sends_walker: bool,
}

impl Default for Building {
    fn default() -> Self {
        Self {
            name: "Workshop".into(),
            description: String::new(),
            category: Category::Industry,
            tiles: 2,
            cost: 60,
            jobs: 12,
            sends_walker: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Description,
    Category,
    Tiles,
    Cost,
    Jobs,
    SendsWalker,
}

impl Building {
    /// Everything wrong with this building, with the field to fix.
    pub fn problems(&self) -> Vec<(Field, String)> {
        let mut found = Vec::new();
        if self.name.trim().is_empty() {
            found.push((Field::Name, "Give the building a name.".into()));
        }
        let mut too_long = |field, text: &str, max| {
            let length = text.chars().count();
            if length > max {
                found.push((
                    field,
                    format!("Shorten this to {max} characters (now {length})."),
                ));
            }
        };
        too_long(Field::Name, &self.name, NAME_MAX);
        too_long(Field::Description, &self.description, DESCRIPTION_MAX);
        if !(1..=TILES_MAX).contains(&self.tiles) {
            found.push((
                Field::Tiles,
                format!("Size must be from 1 to {TILES_MAX} tiles."),
            ));
        }
        if self.cost > COST_MAX {
            found.push((Field::Cost, format!("Cost can be at most {COST_MAX}.")));
        }
        if self.jobs > JOBS_MAX {
            found.push((Field::Jobs, format!("Jobs can be at most {JOBS_MAX}.")));
        }
        if self.category == Category::Housing && self.jobs > 0 {
            found.push((Field::Jobs, "Housing cannot employ workers.".into()));
        }
        if self.category != Category::Housing && self.sends_walker && self.jobs == 0 {
            found.push((
                Field::SendsWalker,
                "A building with no workers cannot send a walker.".into(),
            ));
        }
        found
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a building is always valid JSON")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(change: impl FnOnce(&mut Building)) -> Vec<Field> {
        let mut building = Building::default();
        change(&mut building);
        building.problems().into_iter().map(|(f, _)| f).collect()
    }

    #[test]
    fn each_rule_points_at_its_field() {
        assert_eq!(wrong(|_| {}), []);
        assert_eq!(wrong(|b| b.name = "  ".into()), [Field::Name]);
        // Counted in letters, not bytes: Greek letters take two bytes each.
        assert_eq!(wrong(|b| b.name = "Ω".repeat(NAME_MAX)), []);
        assert_eq!(wrong(|b| b.name = "Ω".repeat(NAME_MAX + 1)), [Field::Name]);
        assert_eq!(
            wrong(|b| b.description = "x".repeat(DESCRIPTION_MAX + 1)),
            [Field::Description]
        );
        assert_eq!(wrong(|b| b.tiles = 0), [Field::Tiles]);
        assert_eq!(wrong(|b| b.tiles = TILES_MAX + 1), [Field::Tiles]);
        assert_eq!(wrong(|b| b.cost = COST_MAX + 1), [Field::Cost]);
        assert_eq!(wrong(|b| b.jobs = JOBS_MAX + 1), [Field::Jobs]);
        assert_eq!(wrong(|b| b.category = Category::Housing), [Field::Jobs]);
        assert_eq!(wrong(|b| b.jobs = 0), [Field::SendsWalker]);
    }

    #[test]
    fn json_round_trips_and_rejects_unknown_fields() {
        let building = Building {
            name: "Ελιά \"press\"".into(),
            ..Default::default()
        };
        let json = building.to_json();
        assert_eq!(Building::from_json(&json), Ok(building));
        assert!(Building::from_json(&json.replace("jobs", "job")).is_err());
        assert!(Building::from_json(&json.replace("12", "-1")).is_err());
    }
}
