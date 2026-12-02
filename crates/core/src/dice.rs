use core::fmt;

use serde::{Deserialize, Serialize};

use crate::actions::Roll;
use crate::bicorne::{Adjust, Attack, BicorneRoll, valid_test};
use crate::ids::{CharacterId, CombatantId, CommandId, UnixMillis, UserId};

pub const MAX_DICE: u8 = 100;
pub const MAX_SIDES: u16 = 1000;
pub const MAX_TERMS: usize = 10;
pub const LOG_SIZE: usize = 50;
const MAX_CONTEXT: usize = 120;
pub const MAX_TARGETS: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    #[default]
    Public,
    ToDm,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollRecord {
    pub id: CommandId,
    pub roller: UserId,
    pub at: UnixMillis,
    pub character: Option<String>,
    pub context: String,
    pub expr: Expr,
    pub outcome: Outcome,
    pub visibility: Visibility,
    pub physical: bool,
    pub targets: Vec<CombatantId>,
    // Must stay the last field: rolls stored before it decode with a trailing None appended.
    #[serde(default)]
    pub bicorne: Option<Box<BicorneRoll>>,
}

impl RollRecord {
    pub fn sync_bicorne(&mut self) {
        let Some(b) = &self.bicorne else {
            return;
        };
        self.outcome = Outcome {
            terms: vec![TermOutcome {
                term: Term {
                    negative: false,
                    count: b.dice.len() as u8,
                    sides: 6,
                    keep: Keep::All,
                },
                rolls: b.dice.iter().map(|d| u16::from(d.face)).collect(),
                kept: b.dice.iter().map(|d| !d.cancelled).collect(),
            }],
            modifier: i32::from(b.score),
            total: b.total(),
        };
        self.expr = Expr {
            terms: vec![self.outcome.terms[0].term],
            modifier: i32::from(b.score),
        };
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiceOp {
    Roll {
        expr: Expr,
        context: String,
        character: Option<String>,
        visibility: Visibility,
        targets: Vec<CombatantId>,
    },
    Physical {
        expr: Expr,
        results: Vec<u16>,
        context: String,
        character: Option<String>,
        visibility: Visibility,
        targets: Vec<CombatantId>,
    },
    Bicorne {
        dice: u8,
        score: i16,
        difficulty: Option<u8>,
        context: String,
        character: Option<CharacterId>,
        physical: bool,
        visibility: Visibility,
        attack: Option<Attack>,
    },
    BicorneAdjust {
        roll: CommandId,
        adjust: Adjust,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keep {
    #[default]
    All,
    Highest(u8),
    Lowest(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub negative: bool,
    pub count: u8,
    pub sides: u16,
    pub keep: Keep,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expr {
    pub terms: Vec<Term>,
    pub modifier: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Advantage {
    Normal,
    Advantage,
    Disadvantage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TermOutcome {
    pub term: Term,
    pub rolls: Vec<u16>,
    pub kept: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub terms: Vec<TermOutcome>,
    pub modifier: i32,
    pub total: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DiceError {
    #[error("not a dice expression")]
    Syntax,
    #[error("too many dice, sides or terms")]
    TooBig,
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for t in &self.terms {
            if t.negative {
                f.write_str(if first { "-" } else { " - " })?;
            } else if !first {
                f.write_str(" + ")?;
            }
            write!(f, "{}d{}", t.count, t.sides)?;
            match t.keep {
                Keep::All => {}
                Keep::Highest(n) => write!(f, "kh{n}")?,
                Keep::Lowest(n) => write!(f, "kl{n}")?,
            }
            first = false;
        }
        match (first, self.modifier) {
            (true, m) => write!(f, "{m}"),
            (false, 0) => Ok(()),
            (false, m) if m > 0 => write!(f, " + {m}"),
            (false, m) => write!(f, " - {}", -m),
        }
    }
}

fn number<T: core::str::FromStr>(s: &str) -> Result<T, DiceError> {
    s.parse().map_err(|_| DiceError::Syntax)
}

fn term(s: &str, negative: bool) -> Result<Option<Term>, DiceError> {
    let Some((count, rest)) = s.split_once('d') else {
        return Ok(None);
    };
    let count: u8 = if count.is_empty() { 1 } else { number(count)? };
    let (sides, keep) = match rest.find('k') {
        Some(i) => {
            let (sides, k) = rest.split_at(i);
            let keep = match (k.get(..2), k.get(2..)) {
                (Some("kh"), Some(n)) => Keep::Highest(if n.is_empty() { 1 } else { number(n)? }),
                (Some("kl"), Some(n)) => Keep::Lowest(if n.is_empty() { 1 } else { number(n)? }),
                _ => return Err(DiceError::Syntax),
            };
            (sides, keep)
        }
        None => (rest, Keep::All),
    };
    let sides: u16 = number(sides)?;
    let kept = match keep {
        Keep::All => count,
        Keep::Highest(n) | Keep::Lowest(n) => n,
    };
    if count == 0 || sides < 2 || kept == 0 || kept > count {
        return Err(DiceError::Syntax);
    }
    if count > MAX_DICE || sides > MAX_SIDES {
        return Err(DiceError::TooBig);
    }
    Ok(Some(Term {
        negative,
        count,
        sides,
        keep,
    }))
}

impl Expr {
    pub fn parse(input: &str) -> Result<Self, DiceError> {
        let mut s: String = input
            .to_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let mut advantage = Advantage::Normal;
        for (suffix, a) in [
            ("adv", Advantage::Advantage),
            ("dis", Advantage::Disadvantage),
        ] {
            if let Some(rest) = s.strip_suffix(suffix) {
                s = rest.to_owned();
                advantage = a;
            }
        }
        if s.is_empty() {
            return Err(DiceError::Syntax);
        }
        let mut expr = Self::default();
        let mut start = 0;
        let bytes = s.as_bytes();
        for i in 0..=s.len() {
            let at_end = i == s.len();
            if !at_end && (i == 0 || !matches!(bytes[i], b'+' | b'-')) {
                continue;
            }
            let chunk = &s[start..i];
            let (negative, body) = match chunk.strip_prefix('-') {
                Some(b) => (true, b),
                None => (false, chunk.strip_prefix('+').unwrap_or(chunk)),
            };
            if body.is_empty() {
                return Err(DiceError::Syntax);
            }
            match term(body, negative)? {
                Some(t) => expr.terms.push(t),
                None => {
                    let n: i32 = number(body)?;
                    expr.modifier += if negative { -n } else { n };
                }
            }
            start = i;
        }
        if expr.terms.len() > MAX_TERMS || expr.modifier.abs() > 10_000 {
            return Err(DiceError::TooBig);
        }
        Ok(expr.with_advantage(advantage))
    }

    pub fn d20(modifier: i32) -> Self {
        Self {
            terms: vec![Term {
                negative: false,
                count: 1,
                sides: 20,
                keep: Keep::All,
            }],
            modifier,
        }
    }

    pub fn with_advantage(mut self, advantage: Advantage) -> Self {
        let keep = match advantage {
            Advantage::Normal => return self,
            Advantage::Advantage => Keep::Highest(1),
            Advantage::Disadvantage => Keep::Lowest(1),
        };
        if let Some(t) = self
            .terms
            .iter_mut()
            .find(|t| t.sides == 20 && t.count == 1 && !t.negative)
        {
            t.count = 2;
            t.keep = keep;
        }
        self
    }

    pub fn critical(mut self) -> Self {
        for t in &mut self.terms {
            t.count = t.count.saturating_mul(2).min(MAX_DICE);
            if let Keep::Highest(n) | Keep::Lowest(n) = &mut t.keep {
                *n = n.saturating_mul(2);
            }
        }
        self
    }

    pub fn validate(&self) -> Result<(), DiceError> {
        let ok_term = |t: &Term| {
            let kept = match t.keep {
                Keep::All => t.count,
                Keep::Highest(n) | Keep::Lowest(n) => n,
            };
            t.count > 0 && t.sides >= 2 && kept > 0 && kept <= t.count
        };
        if !self.terms.iter().all(ok_term) {
            return Err(DiceError::Syntax);
        }
        let too_big = self.terms.len() > MAX_TERMS
            || self.modifier.abs() > 10_000
            || self
                .terms
                .iter()
                .any(|t| t.count > MAX_DICE || t.sides > MAX_SIDES);
        if too_big {
            Err(DiceError::TooBig)
        } else {
            Ok(())
        }
    }

    pub fn dice_count(&self) -> usize {
        self.terms.iter().map(|t| usize::from(t.count)).sum()
    }

    pub fn is_d20_test(&self) -> bool {
        self.terms
            .first()
            .is_some_and(|t| t.sides == 20 && !t.negative)
    }
}

impl From<Roll> for Expr {
    fn from(r: Roll) -> Self {
        let terms = if r.count == 0 || r.sides < 2 {
            Vec::new()
        } else {
            vec![Term {
                negative: false,
                count: r.count.min(MAX_DICE),
                sides: u16::from(r.sides),
                keep: Keep::All,
            }]
        };
        Self {
            terms,
            modifier: i32::from(r.bonus),
        }
    }
}

pub fn roll(expr: &Expr, mut die: impl FnMut(u16) -> u16) -> Outcome {
    let mut total = expr.modifier;
    let terms = expr
        .terms
        .iter()
        .map(|t| {
            let rolls: Vec<u16> = (0..t.count)
                .map(|_| die(t.sides).clamp(1, t.sides))
                .collect();
            let mut order: Vec<usize> = (0..rolls.len()).collect();
            order.sort_by_key(|&i| rolls[i]);
            let mut kept = vec![true; rolls.len()];
            match t.keep {
                Keep::All => {}
                Keep::Highest(n) => {
                    for &i in &order[..rolls.len() - usize::from(n)] {
                        kept[i] = false;
                    }
                }
                Keep::Lowest(n) => {
                    for &i in &order[usize::from(n)..] {
                        kept[i] = false;
                    }
                }
            }
            let sum: i32 = rolls
                .iter()
                .zip(&kept)
                .filter(|(_, k)| **k)
                .map(|(r, _)| i32::from(*r))
                .sum();
            total += if t.negative { -sum } else { sum };
            TermOutcome {
                term: *t,
                rolls,
                kept,
            }
        })
        .collect();
    Outcome {
        terms,
        modifier: expr.modifier,
        total,
    }
}

impl DiceOp {
    pub fn check(&self) -> Result<(), DiceError> {
        let short = |s: &str| s.chars().count() <= MAX_CONTEXT;
        let (expr, context, character, targets) = match self {
            Self::Bicorne {
                dice,
                score,
                difficulty,
                context,
                attack,
                ..
            } => {
                return if valid_test(*dice, *score, *difficulty)
                    && short(context)
                    && attack.as_ref().is_none_or(Attack::is_valid)
                {
                    Ok(())
                } else {
                    Err(DiceError::TooBig)
                };
            }
            Self::BicorneAdjust { adjust, .. } => {
                let ok = match adjust {
                    Adjust::Reroll { cause, .. } | Adjust::Turn { cause, .. } => match cause {
                        crate::bicorne::Cause::Trait(n)
                        | crate::bicorne::Cause::Specialisation(n)
                        | crate::bicorne::Cause::NegativeTrait(n) => short(n),
                        crate::bicorne::Cause::Filouterie => true,
                    },
                    _ => true,
                };
                return if ok { Ok(()) } else { Err(DiceError::TooBig) };
            }
            Self::Roll {
                expr,
                context,
                character,
                targets,
                ..
            }
            | Self::Physical {
                expr,
                context,
                character,
                targets,
                ..
            } => (expr, context, character, targets),
        };
        if targets.len() > MAX_TARGETS {
            return Err(DiceError::TooBig);
        }
        expr.validate()?;
        if !short(context) || !character.as_deref().is_none_or(short) {
            return Err(DiceError::TooBig);
        }
        if let Self::Physical { results, .. } = self {
            let mut sides = expr
                .terms
                .iter()
                .flat_map(|t| core::iter::repeat_n(t.sides, usize::from(t.count)));
            if results.len() != expr.dice_count()
                || !results
                    .iter()
                    .all(|r| sides.next().is_some_and(|s| (1..=s).contains(r)))
            {
                return Err(DiceError::Syntax);
            }
        }
        Ok(())
    }
}

impl Outcome {
    pub fn natural(&self) -> Option<u16> {
        let first = self.terms.first().filter(|t| t.term.sides == 20)?;
        first
            .rolls
            .iter()
            .zip(&first.kept)
            .find(|(_, k)| **k)
            .map(|(r, _)| *r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(values: &[u16]) -> impl FnMut(u16) -> u16 + '_ {
        let mut i = 0;
        move |_| {
            let v = values[i % values.len()];
            i += 1;
            v
        }
    }

    #[test]
    fn parses_common_notation() {
        let e = Expr::parse("2d20kh1 + 5").unwrap();
        assert_eq!(e.to_string(), "2d20kh1 + 5");
        assert_eq!(Expr::parse("d20").unwrap().to_string(), "1d20");
        assert_eq!(Expr::parse("8d6").unwrap().to_string(), "8d6");
        assert_eq!(
            Expr::parse("1d8+1d6-2").unwrap().to_string(),
            "1d8 + 1d6 - 2"
        );
        assert_eq!(Expr::parse("-1d4+3").unwrap().to_string(), "-1d4 + 3");
        assert_eq!(Expr::parse("d20+4 adv").unwrap().to_string(), "2d20kh1 + 4");
        assert_eq!(Expr::parse("1d20-1dis").unwrap().to_string(), "2d20kl1 - 1");
        assert_eq!(Expr::parse("4d6kh3").unwrap().to_string(), "4d6kh3");
        assert_eq!(Expr::parse("7").unwrap().to_string(), "7");
        for bad in ["", "d", "2d", "d1", "abc", "2d6+", "1d20kh2", "0d6", "+"] {
            assert_eq!(Expr::parse(bad), Err(DiceError::Syntax), "{bad}");
        }
        assert_eq!(Expr::parse("101d6"), Err(DiceError::TooBig));
        assert_eq!(Expr::parse("1d1001"), Err(DiceError::TooBig));
    }

    #[test]
    fn rolls_keep_and_total() {
        let o = roll(&Expr::parse("2d20kh1+5").unwrap(), fixed(&[4, 17]));
        assert_eq!((o.total, o.natural()), (22, Some(17)));
        assert_eq!(o.terms[0].kept, [false, true]);
        let o = roll(&Expr::parse("2d20kl1").unwrap(), fixed(&[4, 17]));
        assert_eq!((o.total, o.natural()), (4, Some(4)));
        let o = roll(&Expr::parse("4d6kh3").unwrap(), fixed(&[1, 6, 3, 5]));
        assert_eq!(o.total, 14);
        let o = roll(&Expr::parse("1d8-1d4+2").unwrap(), fixed(&[6, 3]));
        assert_eq!(o.total, 5);
        let o = roll(&Expr::parse("1d6").unwrap(), fixed(&[99]));
        assert_eq!(o.terms[0].rolls, [6], "out-of-range dice are clamped");
        assert_eq!(
            roll(&Expr::parse("8d6").unwrap(), fixed(&[2])).natural(),
            None
        );
    }

    #[test]
    fn ops_are_checked() {
        let op = |expr: &str, results: Vec<u16>| DiceOp::Physical {
            expr: Expr::parse(expr).unwrap(),
            results,
            context: "Stealth".into(),
            character: None,
            visibility: Visibility::Public,
            targets: Vec::new(),
        };
        assert!(op("2d6+1", vec![3, 6]).check().is_ok());
        assert!(op("2d6+1", vec![3]).check().is_err(), "one result per die");
        assert!(
            op("1d6+1d20", vec![6, 21]).check().is_err(),
            "within each die's sides"
        );
        let mut big = Expr::parse("1d6").unwrap();
        big.terms[0].count = 200;
        let roll = DiceOp::Roll {
            expr: big,
            context: String::new(),
            character: None,
            visibility: Visibility::ToDm,
            targets: Vec::new(),
        };
        assert_eq!(roll.check(), Err(DiceError::TooBig));
    }

    #[test]
    fn sheet_values_become_expressions() {
        let damage: Expr = Roll {
            count: 1,
            sides: 8,
            bonus: 4,
        }
        .into();
        assert_eq!(damage.to_string(), "1d8 + 4");
        assert_eq!(damage.critical().to_string(), "2d8 + 4");
        assert_eq!(
            Expr::d20(6)
                .with_advantage(Advantage::Disadvantage)
                .to_string(),
            "2d20kl1 + 6"
        );
        assert!(Expr::d20(0).is_d20_test());
        let flat: Expr = Roll {
            count: 0,
            sides: 0,
            bonus: 3,
        }
        .into();
        assert_eq!(flat.to_string(), "3");
    }
}
