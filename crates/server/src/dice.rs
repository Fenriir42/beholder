use beholder_core::bicorne::{Adjust, Attack, AttackInfo, BicorneDie, BicorneRoll, Cost, MAX_DICE};
use beholder_core::combat::Source;
use beholder_core::compendium::GameSystem;
use beholder_core::dice::{
    DiceError, DiceOp, Expr, LOG_SIZE, Outcome, RollRecord, Visibility, roll,
};
use beholder_core::{
    CampaignEvent, CampaignId, CharacterId, CommandId, Role, Seq, UnixMillis, ValidationError,
};
use beholder_protocol::RejectReason;
use rusqlite::{Connection, Transaction, params};

use crate::db::DbError;
use crate::permissions::{self, Viewer};

fn die(sides: u16) -> Result<u16, DbError> {
    let sides = u32::from(sides);
    // Rejection sampling: drawing below a multiple of `sides` keeps every face equally likely.
    let zone = u32::MAX - (u32::MAX % sides);
    loop {
        let v = u32::from_le_bytes(crate::random_bytes::<4>()?);
        if v < zone {
            return Ok(u16::try_from(v % sides + 1).unwrap_or(1));
        }
    }
}

pub(crate) fn decide(
    tx: &Transaction<'_>,
    viewer: Viewer,
    campaign_id: CampaignId,
    cmd_id: CommandId,
    op: &DiceOp,
    now: UnixMillis,
) -> Result<Result<Vec<CampaignEvent>, RejectReason>, DbError> {
    if let Err(e) = op.check() {
        return Ok(Err(RejectReason::Invalid(match e {
            DiceError::Syntax => ValidationError::Character,
            DiceError::TooBig => ValidationError::Length,
        })));
    }
    let (expr, context, character, visibility, physical, results, targets) = match op {
        DiceOp::Roll {
            expr,
            context,
            character,
            visibility,
            targets,
        } => {
            let mut results = Vec::with_capacity(expr.dice_count());
            for t in &expr.terms {
                for _ in 0..t.count {
                    results.push(die(t.sides)?);
                }
            }
            (
                expr, context, character, visibility, false, results, targets,
            )
        }
        DiceOp::Physical {
            expr,
            results,
            context,
            character,
            visibility,
            targets,
        } => (
            expr,
            context,
            character,
            visibility,
            true,
            results.clone(),
            targets,
        ),
        DiceOp::Bicorne {
            dice,
            score,
            difficulty,
            context,
            character,
            physical,
            visibility,
            attack,
        } => {
            let test = Test {
                attack: *attack,
                dice: *dice,
                score: *score,
                difficulty: *difficulty,
                context,
                character: *character,
                physical: *physical,
                visibility: *visibility,
            };
            return bicorne_test(tx, viewer, campaign_id, cmd_id, test, now);
        }
        DiceOp::BicorneAdjust { roll, adjust } => {
            return bicorne_adjust(tx, viewer, campaign_id, *roll, adjust);
        }
    };
    let mut next = results.into_iter();
    let outcome = roll(expr, |_| next.next().unwrap_or(1));
    Ok(Ok(vec![CampaignEvent::Rolled {
        roll: Box::new(RollRecord {
            id: cmd_id,
            roller: viewer.user,
            at: now,
            character: character.clone(),
            context: context.clone(),
            expr: expr.clone(),
            outcome,
            visibility: *visibility,
            physical,
            targets: targets.clone(),
            bicorne: None,
        }),
    }]))
}

struct Test<'a> {
    dice: u8,
    score: i16,
    difficulty: Option<u8>,
    context: &'a str,
    character: Option<CharacterId>,
    physical: bool,
    visibility: Visibility,
    attack: Option<Attack>,
}

const BROKEN_RULE: RejectReason = RejectReason::Invalid(ValidationError::Character);
const MAX_POOL: u16 = 999;

fn bicorne_test(
    tx: &Transaction<'_>,
    viewer: Viewer,
    campaign_id: CampaignId,
    cmd_id: CommandId,
    test: Test<'_>,
    now: UnixMillis,
) -> Result<Result<Vec<CampaignEvent>, RejectReason>, DbError> {
    if crate::campaigns::campaign_system(tx, campaign_id)? != GameSystem::Bicorne {
        return Ok(Err(BROKEN_RULE));
    }
    let (name, wound_face) = match test.character {
        Some(id) => {
            let characters = crate::characters::campaign_characters(tx, campaign_id)?;
            let Some(c) = characters.iter().find(|c| c.id == id) else {
                return Ok(Err(RejectReason::NotFound));
            };
            if !permissions::can_edit_character(viewer, c) {
                return Ok(Err(RejectReason::Forbidden));
            }
            let Some(sheet) = &c.bicorne else {
                return Ok(Err(BROKEN_RULE));
            };
            (
                Some(c.name.clone()),
                sheet.wound_face().filter(|_| test.physical),
            )
        }
        None => (None, None),
    };
    let mut difficulty = test.difficulty;
    let attack = match test.attack {
        None => None,
        Some(a) => {
            let dm = viewer.role == Role::Dm;
            let encounters = crate::combat::campaign_encounters(tx, campaign_id)?;
            let Some(target) = encounters
                .iter()
                .find(|e| e.id == a.encounter && (e.active || dm))
                .and_then(|e| {
                    e.combatants
                        .iter()
                        .find(|c| c.id == a.target && (!c.hidden || dm))
                })
            else {
                return Ok(Err(RejectReason::NotFound));
            };
            let stats = match &target.source {
                Source::Character(ch) => crate::characters::campaign_characters(tx, campaign_id)?
                    .into_iter()
                    .find(|c| c.id == *ch)
                    .and_then(|c| c.bicorne)
                    .map(|s| (s.attributes[0], s.attributes[1], false)),
                _ => target
                    .bicorne
                    .as_ref()
                    .map(|f| (f.reflexes, f.defense, true)),
            };
            let Some((reflexes, defense, hidden)) = stats else {
                return Ok(Err(BROKEN_RULE));
            };
            difficulty = Some(a.difficulty(reflexes, defense));
            Some(AttackInfo {
                encounter: a.encounter,
                target: a.target,
                weapon: a.weapon,
                hidden,
            })
        }
    };
    let mut dice = Vec::with_capacity(usize::from(test.dice));
    for _ in 0..test.dice {
        dice.push(BicorneDie {
            face: face()?,
            cancelled: false,
        });
    }
    let mut record = RollRecord {
        id: cmd_id,
        roller: viewer.user,
        at: now,
        character: name,
        context: test.context.to_owned(),
        expr: Expr::default(),
        outcome: Outcome {
            terms: Vec::new(),
            modifier: 0,
            total: 0,
        },
        visibility: test.visibility,
        physical: false,
        targets: attack.map(|a| a.target).into_iter().collect(),
        bicorne: Some(Box::new(BicorneRoll {
            character: test.character,
            score: test.score,
            difficulty,
            dice,
            wound_face,
            steps: Vec::new(),
            assumed: false,
            attack,
        })),
    };
    record.sync_bicorne();
    Ok(Ok(vec![CampaignEvent::Rolled {
        roll: Box::new(record),
    }]))
}

fn face() -> Result<u8, DbError> {
    Ok(u8::try_from(die(6)?).unwrap_or(1))
}

fn bicorne_adjust(
    tx: &Transaction<'_>,
    viewer: Viewer,
    campaign_id: CampaignId,
    roll_id: CommandId,
    adjust: &Adjust,
) -> Result<Result<Vec<CampaignEvent>, RejectReason>, DbError> {
    let Some(mut record) = campaign_rolls(tx, campaign_id)?
        .into_iter()
        .find(|r| r.id == roll_id && permissions::can_see_roll(viewer, r))
    else {
        return Ok(Err(RejectReason::NotFound));
    };
    if !permissions::can_adjust_roll(viewer, &record, adjust) {
        return Ok(Err(RejectReason::Forbidden));
    }
    let Some(mut test) = record.bicorne.take() else {
        return Ok(Err(RejectReason::NotFound));
    };
    let mut owner = match test.character {
        Some(id) => crate::characters::campaign_characters(tx, campaign_id)?
            .into_iter()
            .find(|c| c.id == id),
        None => None,
    };
    let mut fresh = Vec::with_capacity(usize::from(MAX_DICE));
    for _ in 0..MAX_DICE {
        fresh.push(face()?);
    }
    let mut fresh = fresh.into_iter();
    let sheet = owner.as_ref().and_then(|c| c.bicorne.as_deref());
    let Ok(cost) = test.adjust(adjust, viewer.user, sheet, || fresh.next().unwrap_or(1)) else {
        return Ok(Err(BROKEN_RULE));
    };
    let pool: u16 = tx.query_row(
        "SELECT gm_pool FROM campaigns WHERE id = ?1",
        [campaign_id.as_bytes()],
        |r| r.get(0),
    )?;
    let mut extra = Vec::new();
    let saved = |c: &beholder_core::character::Character| CampaignEvent::CharacterSaved {
        character: Box::new(c.clone()),
    };
    match cost {
        Cost::Free => {}
        Cost::Filouterie => {
            let Some(c) = owner.as_mut() else {
                return Ok(Err(BROKEN_RULE));
            };
            match c.bicorne.as_mut() {
                Some(s) if s.filouterie > 0 => s.filouterie -= 1,
                _ => return Ok(Err(BROKEN_RULE)),
            }
            extra.push(saved(c));
            extra.push(CampaignEvent::PoolChanged {
                pool: (pool + 1).min(MAX_POOL),
            });
        }
        Cost::Gain => {
            if let Some(c) = owner.as_mut()
                && let Some(s) = c.bicorne.as_mut()
                && s.filouterie < s.filouterie_max
            {
                s.filouterie += 1;
                extra.push(saved(c));
            }
        }
        Cost::Pool(n) => {
            if pool < u16::from(n) {
                return Ok(Err(BROKEN_RULE));
            }
            extra.push(CampaignEvent::PoolChanged {
                pool: pool - u16::from(n),
            });
        }
    }
    record.bicorne = Some(test);
    record.sync_bicorne();
    let mut events = vec![CampaignEvent::RollAdjusted {
        roll: Box::new(record),
    }];
    events.extend(extra);
    Ok(Ok(events))
}

pub(crate) fn replace(
    tx: &Transaction<'_>,
    campaign_id: CampaignId,
    roll: &RollRecord,
) -> Result<(), DbError> {
    let mut stmt =
        tx.prepare_cached("SELECT seq, body FROM rolls WHERE campaign_id = ?1 ORDER BY seq")?;
    let rows = stmt
        .query_map([campaign_id.as_bytes()], |r| {
            Ok((r.get::<_, u64>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (seq, body) in rows {
        if decode(&body).is_some_and(|r| r.id == roll.id) {
            tx.execute(
                "UPDATE rolls SET body = ?3 WHERE campaign_id = ?1 AND seq = ?2",
                params![campaign_id.as_bytes(), seq, postcard::to_stdvec(roll)?],
            )?;
        }
    }
    Ok(())
}

fn exact(body: &[u8]) -> Option<RollRecord> {
    let (r, rest) = postcard::take_from_bytes::<RollRecord>(body).ok()?;
    rest.is_empty().then_some(r)
}

fn decode(body: &[u8]) -> Option<RollRecord> {
    exact(body).or_else(|| exact(&[body, &[0]].concat()))
}

pub(crate) fn project(
    tx: &Transaction<'_>,
    campaign_id: CampaignId,
    seq: Seq,
    roll: &RollRecord,
) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO rolls (campaign_id, seq, body) VALUES (?1, ?2, ?3)",
        params![campaign_id.as_bytes(), seq.0, postcard::to_stdvec(roll)?],
    )?;
    tx.execute(
        "DELETE FROM rolls WHERE campaign_id = ?1 AND seq NOT IN
         (SELECT seq FROM rolls WHERE campaign_id = ?1 ORDER BY seq DESC LIMIT ?2)",
        params![campaign_id.as_bytes(), LOG_SIZE as i64],
    )?;
    Ok(())
}

pub fn campaign_rolls(
    conn: &Connection,
    campaign_id: CampaignId,
) -> Result<Vec<RollRecord>, DbError> {
    let mut stmt =
        conn.prepare_cached("SELECT body FROM rolls WHERE campaign_id = ?1 ORDER BY seq")?;
    stmt.query_map([campaign_id.as_bytes()], |r| r.get::<_, Vec<u8>>(0))?
        .filter_map(|row| match row {
            Ok(body) => decode(&body).map(Ok),
            Err(e) => Some(Err(e.into())),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_stay_within_their_faces() {
        let mut seen = [false; 6];
        for _ in 0..600 {
            let v = die(6).unwrap();
            assert!((1..=6).contains(&v));
            seen[usize::from(v - 1)] = true;
        }
        assert!(seen.iter().all(|s| *s), "every face comes up in 600 rolls");
    }
}
