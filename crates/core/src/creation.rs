use crate::progression::LevelRow;
use crate::rules::{Ability, Skill, modifier};

pub const STANDARD_ARRAY: [u8; 6] = [15, 14, 13, 12, 10, 8];
pub const POINT_BUY_BUDGET: u8 = 27;

pub fn point_buy_cost(score: u8) -> Option<u8> {
    match score {
        8..=13 => Some(score - 8),
        14 => Some(7),
        15 => Some(9),
        _ => None,
    }
}

pub fn point_buy_spent(scores: [u8; 6]) -> Option<u8> {
    scores.iter().map(|s| point_buy_cost(*s)).sum()
}

pub fn skill_name(s: Skill) -> &'static str {
    match s {
        Skill::Acrobatics => "Acrobatics",
        Skill::AnimalHandling => "Animal Handling",
        Skill::Arcana => "Arcana",
        Skill::Athletics => "Athletics",
        Skill::Deception => "Deception",
        Skill::History => "History",
        Skill::Insight => "Insight",
        Skill::Intimidation => "Intimidation",
        Skill::Investigation => "Investigation",
        Skill::Medicine => "Medicine",
        Skill::Nature => "Nature",
        Skill::Perception => "Perception",
        Skill::Performance => "Performance",
        Skill::Persuasion => "Persuasion",
        Skill::Religion => "Religion",
        Skill::SleightOfHand => "Sleight of Hand",
        Skill::Stealth => "Stealth",
        Skill::Survival => "Survival",
    }
}

fn ability_words(a: Ability) -> [&'static str; 2] {
    match a {
        Ability::Str => ["str", "strength"],
        Ability::Dex => ["dex", "dexterity"],
        Ability::Con => ["con", "constitution"],
        Ability::Int => ["int", "intelligence"],
        Ability::Wis => ["wis", "wisdom"],
        Ability::Cha => ["cha", "charisma"],
    }
}

pub fn class_saves(class: &str) -> Option<[bool; 6]> {
    use Ability::*;
    let pair = match class.trim().to_lowercase().as_str() {
        "barbarian" | "fighter" => [Str, Con],
        "bard" => [Dex, Cha],
        "cleric" | "paladin" | "warlock" => [Wis, Cha],
        "druid" | "wizard" => [Int, Wis],
        "monk" | "ranger" => [Str, Dex],
        "rogue" => [Dex, Int],
        "sorcerer" => [Con, Cha],
        "artificer" => [Con, Int],
        _ => return None,
    };
    let mut out = [false; 6];
    for a in pair {
        out[a.index()] = true;
    }
    Some(out)
}

pub fn class_skills(class: &str) -> Option<(u8, Vec<Skill>)> {
    use Skill::*;
    let (n, list): (u8, &[Skill]) = match class.trim().to_lowercase().as_str() {
        "barbarian" => (
            2,
            &[
                AnimalHandling,
                Athletics,
                Intimidation,
                Nature,
                Perception,
                Survival,
            ],
        ),
        "bard" => (3, &Skill::ALL),
        "cleric" => (2, &[History, Insight, Medicine, Persuasion, Religion]),
        "druid" => (
            2,
            &[
                Arcana,
                AnimalHandling,
                Insight,
                Medicine,
                Nature,
                Perception,
                Religion,
                Survival,
            ],
        ),
        "fighter" => (
            2,
            &[
                Acrobatics,
                AnimalHandling,
                Athletics,
                History,
                Insight,
                Intimidation,
                Persuasion,
                Perception,
                Survival,
            ],
        ),
        "monk" => (
            2,
            &[Acrobatics, Athletics, History, Insight, Religion, Stealth],
        ),
        "paladin" => (
            2,
            &[
                Athletics,
                Insight,
                Intimidation,
                Medicine,
                Persuasion,
                Religion,
            ],
        ),
        "ranger" => (
            3,
            &[
                AnimalHandling,
                Athletics,
                Insight,
                Investigation,
                Nature,
                Perception,
                Stealth,
                Survival,
            ],
        ),
        "rogue" => (
            4,
            &[
                Acrobatics,
                Athletics,
                Deception,
                Insight,
                Intimidation,
                Investigation,
                Perception,
                Persuasion,
                SleightOfHand,
                Stealth,
            ],
        ),
        "sorcerer" => (
            2,
            &[
                Arcana,
                Deception,
                Insight,
                Intimidation,
                Persuasion,
                Religion,
            ],
        ),
        "warlock" => (
            2,
            &[
                Arcana,
                Deception,
                History,
                Intimidation,
                Investigation,
                Nature,
                Religion,
            ],
        ),
        "wizard" => (
            2,
            &[
                Arcana,
                History,
                Insight,
                Investigation,
                Medicine,
                Nature,
                Religion,
            ],
        ),
        _ => return None,
    };
    Some((n, list.to_vec()))
}

pub fn level_one_hp(hit_die: u8, constitution: u8) -> i16 {
    (i16::from(hit_die) + i16::from(modifier(constitution))).max(1)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackgroundHints {
    pub abilities: Vec<Ability>,
    pub skills: Vec<Skill>,
    pub feat: Option<String>,
    pub feat_list: Option<String>,
}

fn labelled(text: &str, label: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let plain = line.replace("**", "");
        let rest = plain.trim().strip_prefix(label)?;
        if !rest.starts_with([':', ' ', '\t']) {
            return None;
        }
        let value = rest.trim_start_matches(':').trim();
        (!value.is_empty()).then(|| value.to_owned())
    })
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

pub fn background_hints(text: &str) -> BackgroundHints {
    let abilities = labelled(text, "Ability Scores")
        .map(|line| {
            let w = words(&line);
            Ability::ALL
                .into_iter()
                .filter(|a| ability_words(*a).iter().any(|n| w.iter().any(|x| x == n)))
                .collect()
        })
        .unwrap_or_default();
    let skill_text = labelled(text, "Proficiencies")
        .or_else(|| labelled(text, "Skill Proficiencies"))
        .unwrap_or_default()
        .to_lowercase();
    let skills = Skill::ALL
        .into_iter()
        .filter(|s| skill_text.contains(&skill_name(*s).to_lowercase()))
        .collect();
    let feat_line = labelled(text, "Feat");
    let feat = feat_line
        .as_deref()
        .map(|f| f.split('(').next().unwrap_or_default().trim().to_owned())
        .filter(|f| !f.is_empty());
    let feat_list = feat_line
        .as_deref()
        .and_then(|f| f.split_once('(')?.1.split_once(')'))
        .map(|(inner, _)| inner.trim().to_owned())
        .filter(|l| !l.is_empty());
    BackgroundHints {
        abilities,
        skills,
        feat,
        feat_list,
    }
}

pub fn species_speed(text: &str) -> Option<u16> {
    labelled(text, "Speed")?
        .split(|c: char| !c.is_ascii_digit())
        .find(|w| !w.is_empty())?
        .parse()
        .ok()
}

pub fn number_word(w: &str) -> Option<u8> {
    let w = w.trim().to_lowercase();
    let words = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    words
        .iter()
        .position(|x| *x == w)
        .map(|i| i as u8 + 1)
        .or_else(|| w.parse().ok())
}

pub fn options_line(text: &str) -> Vec<String> {
    labelled(text, "Options")
        .map(|l| {
            l.split(',')
                .map(|o| o.trim().to_owned())
                .filter(|o| !o.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub fn feature_options(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    if !lines.any(|l| l.contains("of the following")) {
        return Vec::new();
    }
    lines
        .filter_map(|line| {
            let plain = line.replace("**", "");
            let (name, rest) = plain.trim().split_once(". ")?;
            let ok = !rest.is_empty()
                && (1..=40).contains(&name.chars().count())
                && name.chars().next().is_some_and(char::is_uppercase)
                && name.split_whitespace().count() <= 4
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " '-".contains(c));
            ok.then(|| name.to_owned())
        })
        .collect()
}

pub fn count_after(text: &str, marker: &str) -> Option<u8> {
    let lower = text.to_lowercase();
    let at = lower.find(&marker.to_lowercase())? + marker.len();
    number_word(lower[at..].split_whitespace().next()?)
}

pub fn mastery_of(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        match cells.as_slice() {
            [label, value] if label.eq_ignore_ascii_case("mastery") && !value.is_empty() => {
                Some((*value).to_owned())
            }
            _ => None,
        }
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpellPlan {
    pub cantrips: u8,
    pub prepared: u8,
    pub max_level: u8,
}

pub fn spell_plan(row: &LevelRow) -> Option<SpellPlan> {
    let count = |names: &[&str]| {
        row.counts
            .iter()
            .find(|(c, _)| names.iter().any(|n| c.eq_ignore_ascii_case(n)))
            .map_or(0, |(_, n)| *n)
    };
    let levels = [
        "1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th",
    ];
    let max_level = levels
        .iter()
        .enumerate()
        .filter(|(_, l)| count(&[**l]) > 0)
        .map(|(i, _)| i as u8 + 1)
        .max()
        .unwrap_or(0);
    let plan = SpellPlan {
        cantrips: count(&["Cantrips Known", "Cantrips"]),
        prepared: count(&["Prepared Spells", "Spells Known"]),
        max_level,
    };
    (plan != SpellPlan::default()).then_some(plan)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeciesPicks {
    pub skills: u8,
    pub origin_feat: bool,
}

pub fn species_picks(text: &str) -> SpeciesPicks {
    let lower = text.to_lowercase();
    let skills = lower
        .find("skill of your choice")
        .and_then(|at| {
            lower[..at]
                .split_whitespace()
                .next_back()
                .and_then(number_word)
        })
        .unwrap_or(0);
    SpeciesPicks {
        skills,
        origin_feat: lower.contains("origin feat of your choice"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_buy_follows_the_cost_table() {
        assert_eq!(point_buy_spent([15, 15, 15, 8, 8, 8]), Some(27));
        assert_eq!(point_buy_spent(STANDARD_ARRAY), Some(27));
        assert_eq!(
            point_buy_spent([16, 8, 8, 8, 8, 8]),
            None,
            "15 is the most you can buy"
        );
        assert_eq!(point_buy_cost(14), Some(7));
    }

    #[test]
    fn classes_give_saves_and_skill_choices() {
        let saves = class_saves("Wizard").unwrap();
        assert!(saves[Ability::Int.index()] && saves[Ability::Wis.index()]);
        assert_eq!(saves.iter().filter(|s| **s).count(), 2);
        let (n, list) = class_skills("rogue").unwrap();
        assert_eq!((n, list.len()), (4, 10));
        assert_eq!(class_skills("Bard").unwrap().1.len(), 18);
        assert_eq!(class_saves("Gunslinger"), None);
        assert_eq!(level_one_hp(12, 14), 14);
        assert_eq!(level_one_hp(6, 3), 2);
    }

    #[test]
    fn srd_background_and_species_text_give_hints() {
        let acolyte = "**Ability Scores** INT, WIS, CHA  \n**Feat** Magic Initiate (Cleric)  \n**Proficiencies** Skill: Insight, Skill: Religion, Tool: Calligrapher's Supplies  \n**Equipment** Choose A or B";
        let h = background_hints(acolyte);
        assert_eq!(h.abilities, [Ability::Int, Ability::Wis, Ability::Cha]);
        assert_eq!(h.skills, [Skill::Insight, Skill::Religion]);
        assert_eq!(h.feat.as_deref(), Some("Magic Initiate"));
        let old =
            "Skill Proficiencies: Deception, Sleight of Hand\nTool Proficiencies: Disguise kit";
        assert_eq!(
            background_hints(old).skills,
            [Skill::Deception, Skill::SleightOfHand]
        );
        assert_eq!(background_hints("Nothing useful").feat, None);
        assert_eq!(
            background_hints("Feature: Shelter of the Faithful").feat,
            None,
            "a Feature line is not a feat"
        );
        assert_eq!(
            species_speed("**Creature Type** Humanoid  \n**Speed** 30 feet"),
            Some(30)
        );
        assert_eq!(species_speed("Speed: 25 ft."), Some(25));
        assert_eq!(species_speed("no speed here"), None);
    }

    #[test]
    fn srd_level_one_choices_are_read() {
        let elf = "**Elven Lineage.** Choose a lineage.\n\n**Options** Elven Lineage: Drow, Elven Lineage: High Elf, Elven Lineage: Wood Elf";
        assert_eq!(options_line(elf).len(), 3);
        assert_eq!(options_line(elf)[1], "Elven Lineage: High Elf");
        let order = "*Cleric feature, level 1*\n\nYou have dedicated yourself to one of the following sacred roles of your choice.\n\nProtector. Trained for battle, you gain proficiency.\n\nThaumaturge. You know one extra cantrip. In addition, you gain a bonus.";
        assert_eq!(feature_options(order), ["Protector", "Thaumaturge"]);
        assert!(feature_options("No choice. Here it is.").is_empty());
        assert_eq!(
            count_after(
                "You gain Expertise in two of your skill proficiencies",
                "Expertise in "
            ),
            Some(2)
        );
        assert_eq!(
            count_after(
                "the mastery properties of three kinds of Simple",
                "mastery properties of "
            ),
            Some(3)
        );
        assert_eq!(
            mastery_of("| Properties | Versatile |\n| Mastery | Sap |"),
            Some("Sap".into())
        );
        let human = "**Skillful.** You gain proficiency in one skill of your choice.\n\n**Versatile.** You gain an Origin feat of your choice.";
        assert_eq!(
            species_picks(human),
            SpeciesPicks {
                skills: 1,
                origin_feat: true
            }
        );
        let acolyte = "**Feat** Magic Initiate (Cleric)";
        assert_eq!(
            background_hints(acolyte).feat_list.as_deref(),
            Some("Cleric")
        );
    }

    #[test]
    fn spell_plans_come_from_the_class_table() {
        let row = |counts: &[(&str, u8)]| LevelRow {
            level: 1,
            features: Vec::new(),
            counts: counts.iter().map(|(c, n)| ((*c).to_owned(), *n)).collect(),
        };
        let wizard = row(&[("Cantrips Known", 3), ("Prepared Spells", 4), ("1st", 2)]);
        assert_eq!(
            spell_plan(&wizard),
            Some(SpellPlan {
                cantrips: 3,
                prepared: 4,
                max_level: 1
            })
        );
        let fifth = row(&[("Prepared Spells", 9), ("1st", 4), ("2nd", 3), ("3rd", 2)]);
        assert_eq!(spell_plan(&fifth).map(|p| p.max_level), Some(3));
        assert_eq!(spell_plan(&row(&[("Weapon Mastery", 3)])), None);
    }
}
