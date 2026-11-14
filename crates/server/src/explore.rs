use std::collections::HashMap;

use beholder_core::RoomId;
use beholder_core::explore::{Cell, CellKind, Edge, ExploreMap, MapMeta, MapNote, MapOp, Room};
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

#[derive(serde::Deserialize)]
struct LegacyCell {
    floor: i16,
    x: i32,
    y: i32,
    kind: CellKind,
    edges: [Edge; 4],
    hidden: bool,
}

#[derive(serde::Deserialize)]
struct LegacyRoom {
    id: RoomId,
    name: String,
    hidden: bool,
}

#[derive(serde::Deserialize)]
struct Legacy {
    meta: LegacyMeta,
    rooms: Vec<LegacyRoom>,
    cells: Vec<LegacyCell>,
    notes: Vec<MapNote>,
}

#[derive(serde::Deserialize)]
struct LegacyMeta {
    id: MapId,
    name: String,
    shared: bool,
    owner: beholder_core::UserId,
}

impl From<LegacyMeta> for MapMeta {
    fn from(m: LegacyMeta) -> Self {
        Self {
            id: m.id,
            name: m.name,
            shared: m.shared,
            owner: m.owner,
            fog: false,
        }
    }
}

#[derive(serde::Deserialize)]
struct BeforeFog {
    meta: LegacyMeta,
    rooms: Vec<Room>,
    cells: Vec<Cell>,
    notes: Vec<MapNote>,
}

// Maps stored by protocol 12 (before fog) and 11 (before elements and battle-map links).
fn decode(body: &[u8]) -> Result<ExploreMap, DbError> {
    if let Ok(m) = postcard::from_bytes::<ExploreMap>(body) {
        return Ok(m);
    }
    if let Ok(m) = postcard::from_bytes::<BeforeFog>(body) {
        return Ok(ExploreMap {
            meta: m.meta.into(),
            rooms: m.rooms,
            cells: m.cells,
            notes: m.notes,
        });
    }
    let l: Legacy = postcard::from_bytes(body)?;
    Ok(ExploreMap {
        meta: l.meta.into(),
        rooms: l
            .rooms
            .into_iter()
            .map(|r| Room {
                id: r.id,
                name: r.name,
                hidden: r.hidden,
                encounter: None,
            })
            .collect(),
        cells: l
            .cells
            .into_iter()
            .map(|c| Cell {
                floor: c.floor,
                x: c.x,
                y: c.y,
                kind: c.kind,
                edges: c.edges,
                hidden: c.hidden,
                element: None,
            })
            .collect(),
        notes: l.notes,
    })
}

fn load(conn: &Connection, id: MapId) -> Result<Option<ExploreMap>, DbError> {
    conn.query_row(
        "SELECT body FROM maps WHERE id = ?1",
        [id.as_bytes()],
        |r| r.get::<_, Vec<u8>>(0),
    )
    .optional()?
    .map(|b| decode(&b))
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
        .map(|row| decode(&row?))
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

#[cfg(test)]
mod tests {
    use super::*;
    use beholder_core::UserId;
    use uuid::Uuid;

    #[test]
    fn maps_saved_before_fog_still_load() {
        #[derive(serde::Serialize)]
        struct OldMeta {
            id: MapId,
            name: String,
            shared: bool,
            owner: UserId,
        }
        #[derive(serde::Serialize)]
        struct Old {
            meta: OldMeta,
            rooms: Vec<Room>,
            cells: Vec<Cell>,
            notes: Vec<MapNote>,
        }
        let old = Old {
            meta: OldMeta {
                id: MapId(Uuid::from_bytes([1; 16])),
                name: "Keep".into(),
                shared: false,
                owner: UserId(Uuid::from_bytes([3; 16])),
            },
            rooms: Vec::new(),
            cells: vec![Cell {
                floor: 2,
                x: 1,
                y: 1,
                kind: CellKind::Corridor,
                edges: [Edge::Auto; 4],
                hidden: false,
                element: None,
            }],
            notes: Vec::new(),
        };
        let m = decode(&postcard::to_stdvec(&old).unwrap()).unwrap();
        assert_eq!(
            (m.meta.name.as_str(), m.meta.fog, m.cells.len()),
            ("Keep", false, 1)
        );
    }

    #[test]
    fn maps_saved_before_elements_still_load() {
        #[derive(serde::Serialize)]
        struct OldCell {
            floor: i16,
            x: i32,
            y: i32,
            kind: CellKind,
            edges: [Edge; 4],
            hidden: bool,
        }
        #[derive(serde::Serialize)]
        struct OldRoom {
            id: RoomId,
            name: String,
            hidden: bool,
        }
        #[derive(serde::Serialize)]
        struct OldMeta {
            id: MapId,
            name: String,
            shared: bool,
            owner: UserId,
        }
        #[derive(serde::Serialize)]
        struct Old {
            meta: OldMeta,
            rooms: Vec<OldRoom>,
            cells: Vec<OldCell>,
            notes: Vec<MapNote>,
        }
        let room = RoomId(Uuid::from_bytes([2; 16]));
        let old = Old {
            meta: OldMeta {
                id: MapId(Uuid::from_bytes([1; 16])),
                name: "Crypt".into(),
                shared: true,
                owner: UserId(Uuid::from_bytes([3; 16])),
            },
            rooms: vec![OldRoom {
                id: room,
                name: "Hall".into(),
                hidden: false,
            }],
            cells: vec![OldCell {
                floor: -1,
                x: 4,
                y: 5,
                kind: CellKind::Room(room),
                edges: [Edge::Door, Edge::Auto, Edge::Auto, Edge::Wall],
                hidden: true,
            }],
            notes: Vec::new(),
        };
        let m = decode(&postcard::to_stdvec(&old).unwrap()).unwrap();
        assert_eq!(
            (m.rooms[0].name.as_str(), m.rooms[0].encounter),
            ("Hall", None)
        );
        assert_eq!(m.cells[0].edges[0], Edge::Door);
        assert_eq!((m.cells[0].hidden, m.cells[0].element), (true, None));
    }
}
