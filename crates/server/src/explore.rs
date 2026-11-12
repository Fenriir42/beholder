use std::collections::HashMap;

use beholder_core::explore::{ExploreMap, MapOp};
use beholder_core::{CampaignEvent, CampaignId, MapId};
use beholder_protocol::RejectReason;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::db::DbError;
use crate::permissions::{self, Viewer};

pub(crate) fn decide(
    tx: &Transaction<'_>,
    viewer: Viewer,
    campaign_id: CampaignId,
    op: &MapOp,
) -> Result<Result<Vec<CampaignEvent>, RejectReason>, DbError> {
    let maps = campaign_maps(tx, campaign_id)?;
    if let Err(reason) = permissions::check_map_op(viewer, &maps, op) {
        return Ok(Err(reason));
    }
    Ok(op.events(&maps, viewer.user).map_err(RejectReason::Invalid))
}

fn load(conn: &Connection, id: MapId) -> Result<Option<ExploreMap>, DbError> {
    conn.query_row(
        "SELECT body FROM maps WHERE id = ?1",
        [id.as_bytes()],
        |r| r.get::<_, Vec<u8>>(0),
    )
    .optional()?
    .map(|b| Ok(postcard::from_bytes(&b)?))
    .transpose()
}

fn save(tx: &Transaction<'_>, campaign_id: CampaignId, m: &ExploreMap) -> Result<(), DbError> {
    tx.execute(
        "INSERT INTO maps (id, campaign_id, body) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET body = excluded.body",
        params![
            m.meta.id.as_bytes(),
            campaign_id.as_bytes(),
            postcard::to_stdvec(m)?
        ],
    )?;
    Ok(())
}

fn event_map(event: &CampaignEvent) -> Option<MapId> {
    match event {
        CampaignEvent::MapSaved { meta } => Some(meta.id),
        CampaignEvent::MapDeleted { id } => Some(*id),
        CampaignEvent::CellsSet { map, .. }
        | CampaignEvent::CellsCleared { map, .. }
        | CampaignEvent::RoomSaved { map, .. }
        | CampaignEvent::RoomDeleted { map, .. }
        | CampaignEvent::MapNoteSaved { map, .. } => Some(*map),
        CampaignEvent::MapReplaced { map } => Some(map.meta.id),
        _ => None,
    }
}

pub(crate) fn project(
    tx: &Transaction<'_>,
    campaign_id: CampaignId,
    event: &CampaignEvent,
) -> Result<(), DbError> {
    match event {
        CampaignEvent::MapDeleted { id } => {
            tx.execute("DELETE FROM maps WHERE id = ?1", [id.as_bytes()])?;
        }
        CampaignEvent::MapSaved { meta } => {
            let m = match load(tx, meta.id)? {
                Some(mut m) => {
                    m.apply(event);
                    m
                }
                None => ExploreMap::new(meta.clone()),
            };
            save(tx, campaign_id, &m)?;
        }
        _ => {
            if let Some(id) = event_map(event)
                && let Some(mut m) = load(tx, id)?
            {
                m.apply(event);
                save(tx, campaign_id, &m)?;
            }
        }
    }
    Ok(())
}

pub fn campaign_maps(
    conn: &Connection,
    campaign_id: CampaignId,
) -> Result<Vec<ExploreMap>, DbError> {
    let mut stmt =
        conn.prepare_cached("SELECT body FROM maps WHERE campaign_id = ?1 ORDER BY id")?;
    stmt.query_map([campaign_id.as_bytes()], |r| r.get::<_, Vec<u8>>(0))?
        .map(|row| Ok(postcard::from_bytes(&row?)?))
        .collect()
}

pub fn touched_maps<'a>(
    conn: &Connection,
    events: impl IntoIterator<Item = &'a CampaignEvent>,
) -> Result<HashMap<MapId, ExploreMap>, DbError> {
    let mut out = HashMap::new();
    for e in events {
        if let Some(id) = event_map(e)
            && !out.contains_key(&id)
            && let Some(found) = load(conn, id)?
        {
            out.insert(id, found);
        }
    }
    Ok(out)
}
