use serde::{Deserialize, Serialize};

use crate::ids::{CharacterId, UserId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BicorneSkill {
    Combat,
    Discretion,
    Erudition,
    Expression,
    Gaillardise,
    Observation,
    Rustique,
    SavoirFaire,
}

impl BicorneSkill {
    pub const ALL: [Self; 8] = [
        Self::Combat,
        Self::Discretion,
        Self::Erudition,
        Self::Expression,
        Self::Gaillardise,
        Self::Observation,
        Self::Rustique,
        Self::SavoirFaire,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attribute {
    Reflexes,
    Defense,
    Volonte,
}

impl Attribute {
    pub const ALL: [Self; 3] = [Self::Reflexes, Self::Defense, Self::Volonte];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Specialisation {
    pub skill: BicorneSkill,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trait {
    pub name: String,
    pub negative: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WoundKind {
    Scratch,
    Light,
    Serious,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WoundBox {
    pub kind: WoundKind,
    pub face: Option<u8>,
    pub checked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anomaly {
    pub text: String,
    pub revealed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BicorneSheet {
    pub skills: [u8; 8],
    pub attributes: [u8; 3],
    pub specialisations: Vec<Specialisation>,
    pub traits: Vec<Trait>,
    pub filouterie: u8,
    pub filouterie_max: u8,
    pub wounds: Vec<WoundBox>,
    pub anomaly: Anomaly,
}

const MAX_TEXT: usize = 120;
const MAX_ANOMALY: usize = 4000;
const MAX_LIST: usize = 40;

impl Default for BicorneSheet {
    fn default() -> Self {
        let b = |kind, face| WoundBox {
            kind,
            face,
            checked: false,
        };
        let mut wounds = vec![b(WoundKind::Scratch, None); 6];
        wounds.extend([2, 3, 4].map(|f| b(WoundKind::Light, Some(f))));
        wounds.extend([5, 6].map(|f| b(WoundKind::Serious, Some(f))));
        Self {
            skills: [0; 8],
            attributes: [0; 3],
            specialisations: Vec::new(),
            traits: Vec::new(),
            filouterie: 0,
            filouterie_max: 0,
            wounds,
            anomaly: Anomaly::default(),
        }
    }
}

impl BicorneSheet {
    pub fn is_valid(&self) -> bool {
        let text = |s: &str| {
            let n = s.chars().count();
            (1..=MAX_TEXT).contains(&n) && !s.trim().is_empty()
        };
        self.skills.iter().all(|s| *s <= 20)
            && self.attributes.iter().all(|a| *a <= 40)
            && self.specialisations.len() <= MAX_LIST
            && self.specialisations.iter().all(|s| text(&s.name))
            && self.traits.len() <= MAX_LIST
            && self.traits.iter().all(|t| text(&t.name))
            && self.filouterie_max <= 20
            && self.filouterie <= self.filouterie_max
            && self.wounds.len() <= MAX_LIST
            && self
                .wounds
                .iter()
                .all(|w| w.face.is_none_or(|f| (1..=6).contains(&f)))
            && self.anomaly.text.len() <= MAX_ANOMALY
    }

    pub fn wound_face(&self) -> Option<u8> {
        self.wounds
            .iter()
            .filter(|w| w.checked)
            .filter_map(|w| w.face)
            .max()
    }
}

pub const MIN_DICE: u8 = 2;
pub const MAX_DICE: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BicorneDie {
    pub face: u8,
    pub cancelled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    Trait(String),
    Specialisation(String),
    Filouterie,
    NegativeTrait(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Adjust {
    Reroll { die: u8, cause: Cause },
    Turn { die: u8, to: u8, cause: Cause },
    Cancel { die: u8 },
    RerollAll,
    Push { die: u8, to: u8 },
    Assume,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub by: UserId,
    pub adjust: Adjust,
    pub faces: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BicorneRoll {
    pub character: Option<CharacterId>,
    pub score: i16,
    pub difficulty: Option<u8>,
    pub dice: Vec<BicorneDie>,
    pub wound_face: Option<u8>,
    pub steps: Vec<Step>,
    pub assumed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Berezina,
    Failure,
    Success,
    Triomphe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Free,
    Filouterie,
    Gain,
    Pool(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AdjustError {
    #[error("no such die")]
    NoSuchDie,
    #[error("not an adjacent face")]
    NotAdjacent,
    #[error("already used in this test")]
    AlreadyUsed,
    #[error("not on the character sheet")]
    NotOnSheet,
    #[error("not allowed for this adjustment")]
    WrongCause,
    #[error("only after a Bérézina")]
    NotBerezina,
}

fn adjacent(face: u8, to: u8) -> bool {
    (1..=6).contains(&to) && to != face && to != 7 - face
}

pub fn valid_test(dice: u8, score: i16, difficulty: Option<u8>) -> bool {
    (MIN_DICE..=MAX_DICE).contains(&dice)
        && (-20..=60).contains(&score)
        && difficulty.is_none_or(|d| d <= 60)
}

impl BicorneRoll {
    pub fn faces(&self) -> Vec<u8> {
        self.dice.iter().map(|d| d.face).collect()
    }

    pub fn dice_total(&self) -> i32 {
        let mut total = 0;
        for v in 1..=6u8 {
            let real = self
                .dice
                .iter()
                .filter(|d| !d.cancelled && d.face == v)
                .count() as i32;
            if real == 0 {
                continue;
            }
            let wound = self.wound_face == Some(v);
            let count = real + i32::from(wound);
            let leftover = if wound { 0 } else { count % 2 };
            total += i32::from(v) * (leftover - 2 * (count / 2));
        }
        total
    }

    pub fn total(&self) -> i32 {
        self.dice_total() + i32::from(self.score)
    }

    pub fn verdict(&self) -> Option<Verdict> {
        let total = self.total();
        if total < 0 {
            return Some(Verdict::Berezina);
        }
        let d = i32::from(self.difficulty?);
        Some(if total >= d + 6 {
            Verdict::Triomphe
        } else if total >= d {
            Verdict::Success
        } else {
            Verdict::Failure
        })
    }

    fn used(&self, cause: &Cause) -> bool {
        self.steps.iter().any(|s| match &s.adjust {
            Adjust::Reroll { cause: c, .. } | Adjust::Turn { cause: c, .. } => c == cause,
            _ => false,
        })
    }

    pub fn adjust(
        &mut self,
        adjust: &Adjust,
        by: UserId,
        sheet: Option<&BicorneSheet>,
        mut die: impl FnMut() -> u8,
    ) -> Result<Cost, AdjustError> {
        let pick = |i: u8| {
            self.dice
                .get(usize::from(i))
                .filter(|d| !d.cancelled)
                .copied()
                .ok_or(AdjustError::NoSuchDie)
        };
        let has_trait = |name: &str, negative: bool| {
            sheet.is_some_and(|s| {
                s.traits
                    .iter()
                    .any(|t| t.name == name && t.negative == negative)
            })
        };
        let named = |cause: &Cause| -> Result<(), AdjustError> {
            let on_sheet = match cause {
                Cause::Trait(n) => has_trait(n, false),
                Cause::NegativeTrait(n) => has_trait(n, true),
                Cause::Specialisation(n) => {
                    sheet.is_some_and(|s| s.specialisations.iter().any(|sp| sp.name == *n))
                }
                Cause::Filouterie => true,
            };
            if !on_sheet {
                Err(AdjustError::NotOnSheet)
            } else if *cause != Cause::Filouterie && self.used(cause) {
                Err(AdjustError::AlreadyUsed)
            } else {
                Ok(())
            }
        };
        let cost = match adjust {
            Adjust::Reroll { die: i, cause } => {
                pick(*i)?;
                named(cause)?;
                let cost = match cause {
                    Cause::Trait(_) => Cost::Free,
                    Cause::Filouterie => Cost::Filouterie,
                    Cause::NegativeTrait(_) => Cost::Gain,
                    Cause::Specialisation(_) => return Err(AdjustError::WrongCause),
                };
                self.dice[usize::from(*i)].face = die();
                cost
            }
            Adjust::Turn { die: i, to, cause } => {
                let d = pick(*i)?;
                if !adjacent(d.face, *to) {
                    return Err(AdjustError::NotAdjacent);
                }
                named(cause)?;
                let cost = match cause {
                    Cause::Specialisation(_) => Cost::Free,
                    Cause::Filouterie => Cost::Filouterie,
                    Cause::Trait(_) | Cause::NegativeTrait(_) => {
                        return Err(AdjustError::WrongCause);
                    }
                };
                self.dice[usize::from(*i)].face = *to;
                cost
            }
            Adjust::Cancel { die: i } => {
                pick(*i)?;
                self.dice[usize::from(*i)].cancelled = true;
                Cost::Filouterie
            }
            Adjust::RerollAll => {
                for d in self.dice.iter_mut().filter(|d| !d.cancelled) {
                    d.face = die();
                }
                Cost::Filouterie
            }
            Adjust::Push { die: i, to } => {
                let d = pick(*i)?;
                if !(1..=6).contains(to) || *to == d.face {
                    return Err(AdjustError::NoSuchDie);
                }
                self.dice[usize::from(*i)].face = *to;
                Cost::Pool(d.face.abs_diff(*to))
            }
            Adjust::Assume => {
                if self.assumed || self.verdict() != Some(Verdict::Berezina) {
                    return Err(AdjustError::NotBerezina);
                }
                self.assumed = true;
                Cost::Gain
            }
        };
        self.steps.push(Step {
            by,
            adjust: adjust.clone(),
            faces: self.faces(),
        });
        Ok(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_are_bounded() {
        let mut s = BicorneSheet::default();
        assert!(s.is_valid());
        s.filouterie_max = 3;
        s.filouterie = 4;
        assert!(!s.is_valid(), "Filouterie never exceeds its maximum");
        s.filouterie = 3;
        s.wounds[0].face = Some(7);
        assert!(!s.is_valid());
        s.wounds[0].face = None;
        s.traits.push(Trait {
            name: "  ".into(),
            negative: false,
        });
        assert!(!s.is_valid());
    }

    #[test]
    fn only_the_highest_checked_face_counts() {
        let mut s = BicorneSheet::default();
        assert_eq!(s.wound_face(), None);
        for w in s.wounds.iter_mut().filter(|w| w.kind == WoundKind::Light) {
            w.checked = w.face != Some(4);
        }
        assert_eq!(s.wound_face(), Some(3));
        s.wounds[0].checked = true;
        assert_eq!(s.wound_face(), Some(3), "scratches carry no face");
    }

    fn roll(faces: &[u8]) -> BicorneRoll {
        BicorneRoll {
            character: None,
            score: 8,
            difficulty: Some(15),
            dice: faces
                .iter()
                .map(|&face| BicorneDie {
                    face,
                    cancelled: false,
                })
                .collect(),
            wound_face: None,
            steps: Vec::new(),
            assumed: false,
        }
    }

    #[test]
    fn doubles_subtract_and_triples_keep_one() {
        let mut r = roll(&[5, 5, 6, 3, 2]);
        assert_eq!(r.dice_total(), 1, "the kit's example: 6 + 3 + 2 - 10");
        assert_eq!((r.total(), r.verdict()), (9, Some(Verdict::Failure)));
        r.dice[0].face = 2;
        assert_eq!(r.dice_total(), 10, "after the trait reroll: 5 + 6 + 3 - 4");
        assert_eq!(r.verdict(), Some(Verdict::Success));
        assert_eq!(roll(&[4, 4, 4]).dice_total(), -4);
        assert_eq!(roll(&[6, 6, 6, 6]).dice_total(), -24);
        let mut big = roll(&[6, 6, 5, 5]);
        big.score = 0;
        assert_eq!(big.verdict(), Some(Verdict::Berezina));
        let mut top = roll(&[6, 5, 4, 3]);
        top.score = 3;
        assert_eq!(top.verdict(), Some(Verdict::Triomphe));
    }

    #[test]
    fn the_wound_die_only_counts_for_doubles() {
        let mut r = roll(&[4, 2]);
        r.wound_face = Some(4);
        assert_eq!(r.dice_total(), -6, "the 4 pairs with the wound: 2 - 8");
        r.wound_face = Some(5);
        assert_eq!(r.dice_total(), 6, "no 5 rolled, nothing changes");
        let mut pair = roll(&[3, 3]);
        pair.wound_face = Some(3);
        assert_eq!(pair.dice_total(), -6, "the wound never adds");
    }

    #[test]
    fn adjustments_follow_the_sheet_and_cost_what_they_should() {
        let me = UserId::from_bytes([1; 16]);
        let sheet = BicorneSheet {
            traits: vec![
                Trait {
                    name: "Logique".into(),
                    negative: false,
                },
                Trait {
                    name: "Colérique".into(),
                    negative: true,
                },
            ],
            specialisations: vec![Specialisation {
                skill: BicorneSkill::Erudition,
                name: "Mécanique".into(),
            }],
            ..BicorneSheet::default()
        };
        let mut r = roll(&[5, 5, 6, 3, 2]);
        let logique = Adjust::Reroll {
            die: 0,
            cause: Cause::Trait("Logique".into()),
        };
        assert_eq!(r.adjust(&logique, me, Some(&sheet), || 2), Ok(Cost::Free));
        assert_eq!(r.faces(), [2, 5, 6, 3, 2]);
        assert_eq!(
            r.adjust(&logique, me, Some(&sheet), || 1),
            Err(AdjustError::AlreadyUsed)
        );
        let unknown = Adjust::Reroll {
            die: 0,
            cause: Cause::Trait("Colérique".into()),
        };
        assert_eq!(
            r.adjust(&unknown, me, Some(&sheet), || 1),
            Err(AdjustError::NotOnSheet),
            "a negative trait can't help"
        );
        let opposite = Adjust::Turn {
            die: 2,
            to: 1,
            cause: Cause::Specialisation("Mécanique".into()),
        };
        assert_eq!(
            r.adjust(&opposite, me, Some(&sheet), || 1),
            Err(AdjustError::NotAdjacent)
        );
        let turn = Adjust::Turn {
            die: 2,
            to: 4,
            cause: Cause::Specialisation("Mécanique".into()),
        };
        assert_eq!(r.adjust(&turn, me, Some(&sheet), || 1), Ok(Cost::Free));
        let forced = Adjust::Reroll {
            die: 1,
            cause: Cause::NegativeTrait("Colérique".into()),
        };
        assert_eq!(r.adjust(&forced, me, Some(&sheet), || 6), Ok(Cost::Gain));
        assert_eq!(
            r.adjust(&Adjust::Cancel { die: 0 }, me, None, || 1),
            Ok(Cost::Filouterie)
        );
        assert_eq!(
            r.adjust(&Adjust::Cancel { die: 0 }, me, None, || 1),
            Err(AdjustError::NoSuchDie),
            "a cancelled die stays out"
        );
        assert_eq!(
            r.adjust(&Adjust::Push { die: 3, to: 1 }, me, None, || 1),
            Ok(Cost::Pool(2))
        );
        assert_eq!(
            r.adjust(&Adjust::RerollAll, me, None, || 4),
            Ok(Cost::Filouterie)
        );
        assert_eq!(r.faces(), [2, 4, 4, 4, 4], "cancelled dice aren't rerolled");
        assert_eq!(r.steps.len(), 6);
        assert_eq!(r.verdict(), Some(Verdict::Berezina), "four 4s: -16 + 8");
        let mut fine = roll(&[6, 5]);
        assert_eq!(
            fine.adjust(&Adjust::Assume, me, None, || 1),
            Err(AdjustError::NotBerezina)
        );
        let mut bad = roll(&[6, 6, 1]);
        bad.score = 0;
        assert_eq!(bad.adjust(&Adjust::Assume, me, None, || 1), Ok(Cost::Gain));
        assert_eq!(
            bad.adjust(&Adjust::Assume, me, None, || 1),
            Err(AdjustError::NotBerezina),
            "consequences are assumed once"
        );
    }
}
