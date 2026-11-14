use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::campaign::CampaignEvent;
use crate::combat::{Colour, Door, MAX_MAP, MAX_SHAPES, Object, Shape, ShapeKind};
use crate::ids::{EncounterId, MapId, RoomId, ShapeId, UserId};
use crate::user::ValidationError;

pub const MAX_MAPS: usize = 50;
pub const MAX_CELLS: usize = 20_000;
pub const MAX_BATCH: usize = 2_000;
pub const MAX_NOTES: usize = 5_000;
pub const MAX_NAME: usize = 80;
pub const MAX_NOTE: usize = 4_000;
pub const MAX_COORD: i32 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

// Only append variants: these enums are postcard-encoded on the wire and in storage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edge {
    #[default]
    Auto,
    Open,
    Door,
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    Both,
    Forward,
    Back,
}

impl Way {
    pub fn reversed(self) -> Self {
        match self {
            Self::Both => Self::Both,
            Self::Forward => Self::Back,
            Self::Back => Self::Forward,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellKind {
    Corridor,
    Room(RoomId),
    Stairs { to: i16, way: Way },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub floor: i16,
    pub x: i32,
    pub y: i32,
    pub kind: CellKind,
    pub edges: [Edge; 4],
    pub hidden: bool,
    pub element: Option<Element>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementKind {
    Chest,
    Trap,
    Lever,
    Statue,
    Altar,
    Light,
    Mark,
}

impl ElementKind {
    pub const ALL: [Self; 7] = [
        Self::Chest,
        Self::Trap,
        Self::Lever,
        Self::Statue,
        Self::Altar,
        Self::Light,
        Self::Mark,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Element {
    pub kind: ElementKind,
    pub label: ElementLabel,
    pub hidden: bool,
}

pub const MAX_LABEL: usize = 24;

// Fixed size keeps Cell `Copy`; text is UTF-8, zero-padded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementLabel([u8; MAX_LABEL]);

impl ElementLabel {
    pub fn new(s: &str) -> Option<Self> {
        let s = s.trim();
        let bytes = s.as_bytes();
        if bytes.len() > MAX_LABEL {
            return None;
        }
        let mut out = [0; MAX_LABEL];
        out[..bytes.len()].copy_from_slice(bytes);
        Some(Self(out))
    }

    pub fn as_str(&self) -> &str {
        let end = self.0.iter().position(|b| *b == 0).unwrap_or(MAX_LABEL);
        std::str::from_utf8(&self.0[..end]).unwrap_or("")
    }
}

impl Cell {
    pub fn at(&self) -> (i16, i32, i32) {
        (self.floor, self.x, self.y)
    }

    fn room(&self) -> Option<RoomId> {
        match self.kind {
            CellKind::Room(r) => Some(r),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub name: String,
    pub hidden: bool,
    pub encounter: Option<EncounterId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Room(RoomId),
    Cell { floor: i16, x: i32, y: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    Public,
    Dm,
    Personal(UserId),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapNote {
    pub anchor: Anchor,
    pub kind: NoteKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapMeta {
    pub id: MapId,
    pub name: String,
    pub shared: bool,
    pub owner: UserId,
    pub fog: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExploreMap {
    pub meta: MapMeta,
    pub rooms: Vec<Room>,
    pub cells: Vec<Cell>,
    pub notes: Vec<MapNote>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapOp {
    Create {
        id: MapId,
        name: String,
        shared: bool,
    },
    Rename {
        id: MapId,
        name: String,
    },
    Share {
        id: MapId,
        shared: bool,
    },
    Delete {
        id: MapId,
    },
    Corridor {
        id: MapId,
        floor: i16,
        cells: Vec<(i32, i32)>,
        hidden: bool,
    },
    Room {
        id: MapId,
        room: RoomId,
        name: String,
        floor: i16,
        cells: Vec<(i32, i32)>,
        hidden: bool,
    },
    Erase {
        id: MapId,
        floor: i16,
        cells: Vec<(i32, i32)>,
    },
    Edge {
        id: MapId,
        floor: i16,
        x: i32,
        y: i32,
        side: Side,
        edge: Edge,
    },
    Stairs {
        id: MapId,
        floor: i16,
        x: i32,
        y: i32,
        to: i16,
        way: Way,
        hidden: bool,
    },
    Hide {
        id: MapId,
        floor: i16,
        cells: Vec<(i32, i32)>,
        hidden: bool,
    },
    HideRoom {
        id: MapId,
        room: RoomId,
        hidden: bool,
    },
    RenameRoom {
        id: MapId,
        room: RoomId,
        name: String,
    },
    Note {
        id: MapId,
        note: MapNote,
    },
    Element {
        id: MapId,
        floor: i16,
        x: i32,
        y: i32,
        element: Option<Element>,
    },
    LinkRoom {
        id: MapId,
        room: RoomId,
        encounter: Option<EncounterId>,
    },
    Fog {
        id: MapId,
        fog: bool,
    },
    Cover {
        id: MapId,
        hidden: bool,
    },
}

fn name_ok(s: &str) -> bool {
    s.chars().count() <= MAX_NAME
}

fn coord_ok(x: i32, y: i32) -> bool {
    x.abs() <= MAX_COORD && y.abs() <= MAX_COORD
}

pub struct FloorIndex<'a> {
    cells: HashMap<(i32, i32), &'a Cell>,
}

impl<'a> FloorIndex<'a> {
    pub fn new(map: &'a ExploreMap, floor: i16) -> Self {
        Self {
            cells: map
                .cells
                .iter()
                .filter(|c| c.floor == floor)
                .map(|c| ((c.x, c.y), c))
                .collect(),
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&'a Cell> {
        self.cells.get(&(x, y)).copied()
    }

    fn neighbour(&self, c: &Cell, side: Side) -> Option<&'a Cell> {
        let (dx, dy) = side.delta();
        self.get(c.x + dx, c.y + dy)
    }

    pub fn sides(&self, c: &Cell) -> [Edge; 4] {
        Side::ALL.map(|s| self.edge(c, s))
    }

    // Symmetric: both cells sharing a side always resolve it to the same edge.
    pub fn edge(&self, c: &Cell, side: Side) -> Edge {
        let other = self.neighbour(c, side);
        if c.edges[side.index()] != Edge::Auto {
            return c.edges[side.index()];
        }
        let Some(o) = other else {
            return Edge::Wall;
        };
        if o.edges[side.opposite().index()] != Edge::Auto {
            return o.edges[side.opposite().index()];
        }
        match (c.room(), o.room()) {
            (Some(a), Some(b)) if a == b => Edge::Open,
            (Some(_), Some(_)) => Edge::Wall,
            (None, None) => Edge::Open,
            (None, Some(_)) => self.leads_in(c, side),
            (Some(_), None) => self.leads_in(o, side.opposite()),
        }
    }

    fn leads_in(&self, corridor: &Cell, toward_room: Side) -> Edge {
        match self.neighbour(corridor, toward_room.opposite()) {
            Some(behind) if behind.room().is_none() => Edge::Open,
            _ => Edge::Wall,
        }
    }
}

impl ExploreMap {
    pub fn new(meta: MapMeta) -> Self {
        Self {
            meta,
            rooms: Vec::new(),
            cells: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn cell(&self, floor: i16, x: i32, y: i32) -> Option<&Cell> {
        self.cells
            .iter()
            .find(|c| c.floor == floor && c.x == x && c.y == y)
    }

    pub fn floors(&self) -> Vec<i16> {
        let mut f: Vec<i16> = self.cells.iter().map(|c| c.floor).collect();
        f.push(0);
        f.sort_unstable();
        f.dedup();
        f
    }

    pub fn apply(&mut self, event: &CampaignEvent) {
        match event {
            CampaignEvent::MapSaved { meta } => self.meta = meta.clone(),
            CampaignEvent::CellsSet { cells, .. } => {
                for c in cells {
                    match self.cells.iter_mut().find(|x| x.at() == c.at()) {
                        Some(x) => *x = *c,
                        None => self.cells.push(*c),
                    }
                }
            }
            CampaignEvent::CellsCleared { cells, .. } => {
                self.cells.retain(|c| !cells.contains(&c.at()));
                self.notes.retain(|n| match n.anchor {
                    Anchor::Cell { floor, x, y } => !cells.contains(&(floor, x, y)),
                    Anchor::Room(_) => true,
                });
            }
            CampaignEvent::RoomSaved { room, .. } => {
                match self.rooms.iter_mut().find(|r| r.id == room.id) {
                    Some(r) => *r = room.clone(),
                    None => self.rooms.push(room.clone()),
                }
            }
            CampaignEvent::RoomDeleted { room, .. } => {
                self.rooms.retain(|r| r.id != *room);
                self.notes.retain(|n| n.anchor != Anchor::Room(*room));
            }
            CampaignEvent::MapNoteSaved { note, .. } => {
                self.notes
                    .retain(|n| !(n.anchor == note.anchor && n.kind == note.kind));
                if !note.text.trim().is_empty() {
                    self.notes.push(note.clone());
                }
            }
            _ => {}
        }
    }
}

pub struct BattleLayout {
    pub width: u16,
    pub height: u16,
    pub shapes: Vec<Shape>,
}

fn element_shape(e: &Element) -> (ShapeKind, Colour) {
    match e.kind {
        ElementKind::Chest => (ShapeKind::Object(Object::Chest), Colour::Palette(6)),
        ElementKind::Lever => (ShapeKind::Object(Object::Lever), Colour::Palette(6)),
        ElementKind::Statue => (ShapeKind::Object(Object::Statue), Colour::Palette(6)),
        ElementKind::Light => (ShapeKind::Object(Object::Light), Colour::Palette(2)),
        ElementKind::Trap => (ShapeKind::Hazard, Colour::Palette(1)),
        ElementKind::Altar | ElementKind::Mark => (ShapeKind::Zone, Colour::Palette(5)),
    }
}

pub fn room_battle_map(
    map: &ExploreMap,
    room: RoomId,
    scale: u8,
    ids: &mut impl Iterator<Item = ShapeId>,
) -> Option<BattleLayout> {
    let cells: Vec<&Cell> = map
        .cells
        .iter()
        .filter(|c| c.kind == CellKind::Room(room))
        .collect();
    let floor = cells.first()?.floor;
    let cells: Vec<&Cell> = cells.into_iter().filter(|c| c.floor == floor).collect();
    let s = i32::from(scale.clamp(1, 4));
    let x0 = cells.iter().map(|c| c.x).min()? - 1;
    let y0 = cells.iter().map(|c| c.y).min()? - 1;
    let x1 = cells.iter().map(|c| c.x).max()? + 1;
    let y1 = cells.iter().map(|c| c.y).max()? + 1;
    let (cols, rows) = (x1 - x0 + 1, y1 - y0 + 1);
    let width = u16::try_from(cols * s).ok().filter(|w| *w <= MAX_MAP)?;
    let height = u16::try_from(rows * s).ok().filter(|h| *h <= MAX_MAP)?;
    let index = FloorIndex::new(map, floor);
    let mut open: Vec<(i32, i32)> = cells.iter().map(|c| (c.x, c.y)).collect();
    let mut doors = Vec::new();
    for c in &cells {
        for side in Side::ALL {
            let (dx, dy) = side.delta();
            let at = (c.x + dx, c.y + dy);
            let Some(n) = index.get(at.0, at.1) else {
                continue;
            };
            if n.room() == Some(room) {
                continue;
            }
            match index.edge(c, side) {
                Edge::Open => open.push(at),
                Edge::Door => {
                    open.push(at);
                    doors.push(at);
                }
                Edge::Auto | Edge::Wall => {}
            }
        }
    }
    let local = |(x, y): (i32, i32)| -> Option<(i16, i16)> {
        Some((
            i16::try_from((x - x0) * s).ok()?,
            i16::try_from((y - y0) * s).ok()?,
        ))
    };
    let size = u8::try_from(s).ok()?;
    let base = |id: ShapeId, kind, (x, y): (i16, i16), colour| Shape {
        id,
        kind,
        x,
        y,
        w: size,
        h: size,
        label: String::new(),
        colour,
        hidden: false,
        combatant: None,
        owner: None,
        note: String::new(),
    };
    let mut shapes = Vec::new();
    for y in y0..=y1 {
        let mut x = x0;
        while x <= x1 {
            if open.contains(&(x, y)) {
                x += 1;
                continue;
            }
            let start = x;
            while x <= x1 && !open.contains(&(x, y)) && x - start < 50 {
                x += 1;
            }
            let w = u8::try_from((x - start) * s).ok()?;
            shapes.push(Shape {
                w,
                ..base(
                    ids.next()?,
                    ShapeKind::Wall,
                    local((start, y))?,
                    Colour::Palette(0),
                )
            });
        }
    }
    for at in doors {
        shapes.push(base(
            ids.next()?,
            ShapeKind::Object(Object::Door(Door::Closed)),
            local(at)?,
            Colour::Palette(6),
        ));
    }
    for c in &cells {
        if let Some(e) = &c.element {
            let (kind, colour) = element_shape(e);
            shapes.push(Shape {
                label: e.label.as_str().to_owned(),
                hidden: e.hidden,
                ..base(ids.next()?, kind, local((c.x, c.y))?, colour)
            });
        }
    }
    (shapes.len() <= MAX_SHAPES).then_some(BattleLayout {
        width,
        height,
        shapes,
    })
}

struct Draft<'a> {
    map: &'a ExploreMap,
    set: HashMap<(i16, i32, i32), Cell>,
    cleared: Vec<(i16, i32, i32)>,
}

impl<'a> Draft<'a> {
    fn new(map: &'a ExploreMap) -> Self {
        Self {
            map,
            set: HashMap::new(),
            cleared: Vec::new(),
        }
    }

    fn current(&self, at: (i16, i32, i32)) -> Option<Cell> {
        if self.cleared.contains(&at) {
            return None;
        }
        self.set
            .get(&at)
            .copied()
            .or_else(|| self.map.cell(at.0, at.1, at.2).copied())
    }

    fn release(&mut self, at: (i16, i32, i32)) {
        if let Some(Cell {
            kind: CellKind::Stairs { to, .. },
            ..
        }) = self.current(at)
        {
            let partner = (to, at.1, at.2);
            if partner != at {
                self.clear(partner);
            }
        }
    }

    fn put(&mut self, kind: CellKind, at: (i16, i32, i32), hidden: bool) {
        self.release(at);
        let (edges, element) = self
            .current(at)
            .map_or(([Edge::Auto; 4], None), |c| (c.edges, c.element));
        self.cleared.retain(|c| *c != at);
        self.set.insert(
            at,
            Cell {
                floor: at.0,
                x: at.1,
                y: at.2,
                kind,
                edges,
                hidden,
                element,
            },
        );
    }

    fn clear(&mut self, at: (i16, i32, i32)) {
        self.set.remove(&at);
        if self.map.cell(at.0, at.1, at.2).is_some() && !self.cleared.contains(&at) {
            self.cleared.push(at);
        }
    }

    fn events(self, id: MapId) -> Result<Vec<CampaignEvent>, ValidationError> {
        let added = self
            .set
            .keys()
            .filter(|k| self.map.cell(k.0, k.1, k.2).is_none())
            .count();
        if self.map.cells.len() + added - self.cleared.len().min(self.map.cells.len()) > MAX_CELLS {
            return Err(ValidationError::Length);
        }
        let mut rooms_before: Vec<RoomId> = self.map.cells.iter().filter_map(Cell::room).collect();
        rooms_before.sort_unstable();
        rooms_before.dedup();
        let survives = |r: RoomId| {
            self.set.values().any(|c| c.room() == Some(r))
                || self.map.cells.iter().any(|c| {
                    c.room() == Some(r)
                        && !self.cleared.contains(&c.at())
                        && !self.set.contains_key(&c.at())
                })
        };
        let gone: Vec<RoomId> = rooms_before.into_iter().filter(|r| !survives(*r)).collect();
        let mut out = Vec::new();
        if !self.cleared.is_empty() {
            out.push(CampaignEvent::CellsCleared {
                map: id,
                cells: self.cleared.clone(),
            });
        }
        if !self.set.is_empty() {
            let mut cells: Vec<Cell> = self.set.into_values().collect();
            cells.sort_by_key(Cell::at);
            out.push(CampaignEvent::CellsSet { map: id, cells });
        }
        out.extend(
            gone.into_iter()
                .map(|room| CampaignEvent::RoomDeleted { map: id, room }),
        );
        Ok(out)
    }
}

impl MapOp {
    pub fn id(&self) -> MapId {
        match self {
            Self::Create { id, .. }
            | Self::Rename { id, .. }
            | Self::Share { id, .. }
            | Self::Delete { id }
            | Self::Corridor { id, .. }
            | Self::Room { id, .. }
            | Self::Erase { id, .. }
            | Self::Edge { id, .. }
            | Self::Stairs { id, .. }
            | Self::Hide { id, .. }
            | Self::HideRoom { id, .. }
            | Self::RenameRoom { id, .. }
            | Self::Note { id, .. }
            | Self::Element { id, .. }
            | Self::LinkRoom { id, .. }
            | Self::Fog { id, .. }
            | Self::Cover { id, .. } => *id,
        }
    }

    pub fn cells(&self) -> Vec<(i16, i32, i32)> {
        match self {
            Self::Corridor { floor, cells, .. }
            | Self::Room { floor, cells, .. }
            | Self::Erase { floor, cells, .. }
            | Self::Hide { floor, cells, .. } => {
                cells.iter().map(|(x, y)| (*floor, *x, *y)).collect()
            }
            Self::Element { floor, x, y, .. } => vec![(*floor, *x, *y)],
            Self::Edge {
                floor, x, y, side, ..
            } => {
                let (dx, dy) = side.delta();
                vec![(*floor, *x, *y), (*floor, x + dx, y + dy)]
            }
            Self::Stairs {
                floor, x, y, to, ..
            } => vec![(*floor, *x, *y), (*to, *x, *y)],
            _ => Vec::new(),
        }
    }

    pub fn events(
        &self,
        maps: &[ExploreMap],
        actor: UserId,
    ) -> Result<Vec<CampaignEvent>, ValidationError> {
        let current = maps.iter().find(|m| m.meta.id == self.id());
        if let Self::Create { id, name, shared } = self {
            if current.is_some() || maps.len() >= MAX_MAPS || !Self::name_valid(name) {
                return Err(ValidationError::Length);
            }
            return Ok(vec![CampaignEvent::MapSaved {
                meta: MapMeta {
                    id: *id,
                    name: name.trim().to_owned(),
                    shared: *shared,
                    owner: actor,
                    fog: false,
                },
            }]);
        }
        let map = current.ok_or(ValidationError::Length)?;
        let id = map.meta.id;
        let batch_ok = self.cells().len() <= MAX_BATCH
            && self.cells().iter().all(|(_, x, y)| coord_ok(*x, *y));
        if !batch_ok {
            return Err(ValidationError::Length);
        }
        let mut draft = Draft::new(map);
        match self {
            Self::Create { .. } => return Err(ValidationError::Length),
            Self::Rename { name, .. } => {
                if !Self::name_valid(name) {
                    return Err(ValidationError::Length);
                }
                return Ok(vec![CampaignEvent::MapSaved {
                    meta: MapMeta {
                        name: name.trim().to_owned(),
                        ..map.meta.clone()
                    },
                }]);
            }
            Self::Share { shared, .. } => {
                return Ok(vec![CampaignEvent::MapSaved {
                    meta: MapMeta {
                        shared: *shared,
                        ..map.meta.clone()
                    },
                }]);
            }
            Self::Delete { .. } => return Ok(vec![CampaignEvent::MapDeleted { id }]),
            Self::Fog { fog, .. } => {
                return Ok(vec![CampaignEvent::MapSaved {
                    meta: MapMeta {
                        fog: *fog,
                        ..map.meta.clone()
                    },
                }]);
            }
            Self::Cover { hidden, .. } => {
                for c in map.cells.iter().filter(|c| c.hidden != *hidden) {
                    draft.set.insert(
                        c.at(),
                        Cell {
                            hidden: *hidden,
                            ..*c
                        },
                    );
                }
                let mut events = draft.events(id)?;
                events.extend(map.rooms.iter().filter(|r| r.hidden != *hidden).map(|r| {
                    CampaignEvent::RoomSaved {
                        map: id,
                        room: Room {
                            hidden: *hidden,
                            ..r.clone()
                        },
                    }
                }));
                return Ok(events);
            }
            Self::Corridor {
                floor,
                cells,
                hidden,
                ..
            } => {
                for (x, y) in cells {
                    draft.put(CellKind::Corridor, (*floor, *x, *y), *hidden);
                }
            }
            Self::Room {
                room,
                name,
                floor,
                cells,
                hidden,
                ..
            } => {
                if !name_ok(name) || cells.is_empty() {
                    return Err(ValidationError::Length);
                }
                for (x, y) in cells {
                    draft.put(CellKind::Room(*room), (*floor, *x, *y), *hidden);
                }
                let mut events = draft.events(id)?;
                let existing = map.rooms.iter().find(|r| r.id == *room);
                events.push(CampaignEvent::RoomSaved {
                    map: id,
                    room: Room {
                        id: *room,
                        name: name.trim().to_owned(),
                        hidden: existing.map_or(*hidden, |r| r.hidden),
                        encounter: existing.and_then(|r| r.encounter),
                    },
                });
                return Ok(events);
            }
            Self::Element {
                floor,
                x,
                y,
                element,
                ..
            } => {
                let c = map.cell(*floor, *x, *y).ok_or(ValidationError::Length)?;
                draft.set.insert(
                    c.at(),
                    Cell {
                        element: *element,
                        ..*c
                    },
                );
            }
            Self::LinkRoom {
                room, encounter, ..
            } => {
                let r = map
                    .rooms
                    .iter()
                    .find(|r| r.id == *room)
                    .ok_or(ValidationError::Length)?;
                return Ok(vec![CampaignEvent::RoomSaved {
                    map: id,
                    room: Room {
                        encounter: *encounter,
                        ..r.clone()
                    },
                }]);
            }
            Self::Erase { floor, cells, .. } => {
                for (x, y) in cells {
                    draft.release((*floor, *x, *y));
                    draft.clear((*floor, *x, *y));
                }
            }
            Self::Edge {
                floor,
                x,
                y,
                side,
                edge,
                ..
            } => {
                let here = map.cell(*floor, *x, *y).ok_or(ValidationError::Length)?;
                let mut a = *here;
                a.edges[side.index()] = *edge;
                draft.set.insert(a.at(), a);
                let (dx, dy) = side.delta();
                if let Some(other) = map.cell(*floor, x + dx, y + dy) {
                    let mut b = *other;
                    b.edges[side.opposite().index()] = *edge;
                    draft.set.insert(b.at(), b);
                }
            }
            Self::Stairs {
                floor,
                x,
                y,
                to,
                way,
                hidden,
                ..
            } => {
                if floor == to {
                    return Err(ValidationError::Length);
                }
                draft.put(
                    CellKind::Stairs { to: *to, way: *way },
                    (*floor, *x, *y),
                    *hidden,
                );
                draft.put(
                    CellKind::Stairs {
                        to: *floor,
                        way: way.reversed(),
                    },
                    (*to, *x, *y),
                    *hidden,
                );
            }
            Self::Hide {
                floor,
                cells,
                hidden,
                ..
            } => {
                for (x, y) in cells {
                    if let Some(c) = map.cell(*floor, *x, *y) {
                        draft.set.insert(
                            c.at(),
                            Cell {
                                hidden: *hidden,
                                ..*c
                            },
                        );
                    }
                }
            }
            Self::HideRoom { room, hidden, .. } => {
                let r = map
                    .rooms
                    .iter()
                    .find(|r| r.id == *room)
                    .ok_or(ValidationError::Length)?;
                for c in map.cells.iter().filter(|c| c.room() == Some(*room)) {
                    draft.set.insert(
                        c.at(),
                        Cell {
                            hidden: *hidden,
                            ..*c
                        },
                    );
                }
                let mut events = draft.events(id)?;
                events.push(CampaignEvent::RoomSaved {
                    map: id,
                    room: Room {
                        hidden: *hidden,
                        ..r.clone()
                    },
                });
                return Ok(events);
            }
            Self::RenameRoom { room, name, .. } => {
                let r = map
                    .rooms
                    .iter()
                    .find(|r| r.id == *room)
                    .ok_or(ValidationError::Length)?;
                if !name_ok(name) {
                    return Err(ValidationError::Length);
                }
                return Ok(vec![CampaignEvent::RoomSaved {
                    map: id,
                    room: Room {
                        name: name.trim().to_owned(),
                        ..r.clone()
                    },
                }]);
            }
            Self::Note { note, .. } => {
                let anchored = match note.anchor {
                    Anchor::Room(r) => map.rooms.iter().any(|x| x.id == r),
                    Anchor::Cell { floor, x, y } => map.cell(floor, x, y).is_some(),
                };
                let fresh = !map
                    .notes
                    .iter()
                    .any(|n| n.anchor == note.anchor && n.kind == note.kind);
                if !anchored
                    || note.text.chars().count() > MAX_NOTE
                    || (fresh && map.notes.len() >= MAX_NOTES)
                {
                    return Err(ValidationError::Length);
                }
                return Ok(vec![CampaignEvent::MapNoteSaved {
                    map: id,
                    note: note.clone(),
                }]);
            }
        }
        draft.events(id)
    }

    fn name_valid(name: &str) -> bool {
        !name.trim().is_empty() && name_ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn user(n: u8) -> UserId {
        UserId(Uuid::from_bytes([n; 16]))
    }

    fn setup() -> (Vec<ExploreMap>, MapId) {
        let id = MapId(Uuid::from_bytes([1; 16]));
        let mut maps = Vec::new();
        run(
            &mut maps,
            MapOp::Create {
                id,
                name: "Crypt".into(),
                shared: true,
            },
        );
        (maps, id)
    }

    fn run(maps: &mut Vec<ExploreMap>, op: MapOp) {
        for ev in op.events(maps, user(9)).unwrap() {
            match &ev {
                CampaignEvent::MapSaved { meta } => {
                    match maps.iter_mut().find(|m| m.meta.id == meta.id) {
                        Some(m) => m.apply(&ev),
                        None => maps.push(ExploreMap::new(meta.clone())),
                    }
                }
                CampaignEvent::MapDeleted { id } => maps.retain(|m| m.meta.id != *id),
                _ => {
                    for m in maps.iter_mut() {
                        m.apply(&ev);
                    }
                }
            }
        }
    }

    fn sides(map: &ExploreMap, x: i32, y: i32) -> [Edge; 4] {
        let index = FloorIndex::new(map, 0);
        index.sides(index.get(x, y).unwrap())
    }

    const O: Edge = Edge::Open;
    const W: Edge = Edge::Wall;

    #[test]
    fn corridors_take_their_shape_from_neighbours() {
        let (mut maps, id) = setup();
        run(
            &mut maps,
            MapOp::Corridor {
                id,
                floor: 0,
                cells: vec![(0, 0), (1, 0), (2, 0), (1, 1), (2, -1)],
                hidden: false,
            },
        );
        let m = &maps[0];
        assert_eq!(sides(m, 0, 0), [W, O, W, W], "dead end facing east");
        assert_eq!(sides(m, 1, 0), [W, O, O, O], "T opening south");
        assert_eq!(sides(m, 2, 0), [O, W, W, O], "bend north-west");
        assert_eq!(sides(m, 1, 1), [O, W, W, W], "dead end facing north");
        run(
            &mut maps,
            MapOp::Corridor {
                id,
                floor: 0,
                cells: vec![(1, -1)],
                hidden: false,
            },
        );
        assert_eq!(sides(&maps[0], 1, 0), [O, O, O, O], "crossing");
    }

    #[test]
    fn rooms_have_walls_and_corridors_lead_in() {
        let (mut maps, id) = setup();
        let room = RoomId(Uuid::from_bytes([5; 16]));
        let cells = (0..3).flat_map(|x| (0..2).map(move |y| (x, y))).collect();
        run(
            &mut maps,
            MapOp::Room {
                id,
                room,
                name: "Guard room".into(),
                floor: 0,
                cells,
                hidden: false,
            },
        );
        run(
            &mut maps,
            MapOp::Corridor {
                id,
                floor: 0,
                cells: vec![(1, -1), (1, -2), (3, 0), (3, 1)],
                hidden: false,
            },
        );
        let m = &maps[0];
        assert_eq!(sides(m, 0, 0), [W, O, O, W], "room corner");
        assert_eq!(sides(m, 1, 0), [O, O, O, O], "the north corridor leads in");
        assert_eq!(sides(m, 1, -1)[Side::South.index()], O);
        assert_eq!(
            sides(m, 2, 0)[Side::East.index()],
            W,
            "a corridor along the wall stays outside"
        );
        run(
            &mut maps,
            MapOp::Edge {
                id,
                floor: 0,
                x: 2,
                y: 1,
                side: Side::East,
                edge: Edge::Door,
            },
        );
        assert_eq!(sides(&maps[0], 2, 1)[Side::East.index()], Edge::Door);
        assert_eq!(
            sides(&maps[0], 3, 1)[Side::West.index()],
            Edge::Door,
            "both cells share the door"
        );
        assert_eq!(maps[0].rooms[0].name, "Guard room");
        run(
            &mut maps,
            MapOp::Erase {
                id,
                floor: 0,
                cells: (0..3).flat_map(|x| (0..2).map(move |y| (x, y))).collect(),
            },
        );
        assert!(maps[0].rooms.is_empty(), "an emptied room goes away");
    }

    #[test]
    fn stairs_link_floors_both_ways() {
        let (mut maps, id) = setup();
        run(
            &mut maps,
            MapOp::Stairs {
                id,
                floor: 0,
                x: 4,
                y: 4,
                to: -1,
                way: Way::Forward,
                hidden: false,
            },
        );
        let m = &maps[0];
        assert_eq!(
            m.cell(0, 4, 4).unwrap().kind,
            CellKind::Stairs {
                to: -1,
                way: Way::Forward
            }
        );
        assert_eq!(
            m.cell(-1, 4, 4).unwrap().kind,
            CellKind::Stairs {
                to: 0,
                way: Way::Back
            },
            "the other end is one-way the other way round"
        );
        assert_eq!(m.floors(), [-1, 0]);
        run(
            &mut maps,
            MapOp::Erase {
                id,
                floor: -1,
                cells: vec![(4, 4)],
            },
        );
        assert!(maps[0].cells.is_empty(), "erasing one end removes both");
        let same = MapOp::Stairs {
            id,
            floor: 0,
            x: 0,
            y: 0,
            to: 0,
            way: Way::Both,
            hidden: false,
        };
        assert!(same.events(&maps, user(9)).is_err());
    }

    #[test]
    fn elements_stay_put_and_rooms_become_battle_maps() {
        let (mut maps, id) = setup();
        let room = RoomId(Uuid::from_bytes([5; 16]));
        run(
            &mut maps,
            MapOp::Room {
                id,
                room,
                name: "Vault".into(),
                floor: 0,
                cells: vec![(0, 0), (1, 0), (0, 1), (1, 1)],
                hidden: false,
            },
        );
        run(
            &mut maps,
            MapOp::Corridor {
                id,
                floor: 0,
                cells: vec![(0, -1), (0, -2)],
                hidden: false,
            },
        );
        run(
            &mut maps,
            MapOp::Edge {
                id,
                floor: 0,
                x: 0,
                y: 0,
                side: Side::North,
                edge: Edge::Door,
            },
        );
        let element = |kind, label: &str, hidden| Element {
            kind,
            label: ElementLabel::new(label).unwrap(),
            hidden,
        };
        let place = |x, y, e| MapOp::Element {
            id,
            floor: 0,
            x,
            y,
            element: Some(e),
        };
        run(
            &mut maps,
            place(1, 1, element(ElementKind::Chest, "Gold", false)),
        );
        run(
            &mut maps,
            place(0, 1, element(ElementKind::Trap, "Pit", true)),
        );
        run(
            &mut maps,
            MapOp::Room {
                id,
                room,
                name: "Treasury".into(),
                floor: 0,
                cells: vec![(1, 1)],
                hidden: false,
            },
        );
        let chest = maps[0].cell(0, 1, 1).unwrap().element.unwrap();
        assert_eq!(
            (chest.kind, chest.label.as_str()),
            (ElementKind::Chest, "Gold"),
            "redrawing a cell keeps its element"
        );
        assert!(
            place(9, 9, element(ElementKind::Mark, "x", false))
                .events(&maps, user(9))
                .is_err(),
            "elements go on drawn cells"
        );
        assert!(ElementLabel::new(&"x".repeat(MAX_LABEL + 1)).is_none());
        let encounter = EncounterId(Uuid::from_bytes([7; 16]));
        run(
            &mut maps,
            MapOp::LinkRoom {
                id,
                room,
                encounter: Some(encounter),
            },
        );
        run(
            &mut maps,
            MapOp::RenameRoom {
                id,
                room,
                name: "Hoard".into(),
            },
        );
        assert_eq!(
            maps[0].rooms[0].encounter,
            Some(encounter),
            "the link survives a rename"
        );
        let mut ids = (1..=200u8).map(|n| ShapeId(Uuid::from_bytes([n; 16])));
        let layout = room_battle_map(&maps[0], room, 2, &mut ids).unwrap();
        assert_eq!(
            (layout.width, layout.height),
            (8, 8),
            "the room plus a ring, two squares per cell"
        );
        let kinds: Vec<ShapeKind> = layout.shapes.iter().map(|s| s.kind).collect();
        assert!(kinds.contains(&ShapeKind::Object(Object::Door(Door::Closed))));
        assert!(kinds.contains(&ShapeKind::Object(Object::Chest)));
        let trap = layout
            .shapes
            .iter()
            .find(|s| s.kind == ShapeKind::Hazard)
            .unwrap();
        assert!(trap.hidden, "a hidden trap stays hidden on the battle map");
        let walls: u32 = layout
            .shapes
            .iter()
            .filter(|s| s.kind == ShapeKind::Wall)
            .map(|s| u32::from(s.w) * u32::from(s.h))
            .sum();
        assert_eq!(
            walls,
            64 - 16 - 4,
            "everything but the room and its doorway is wall"
        );
        let build = crate::combat::EncounterOp::Build {
            id: encounter,
            name: "Hoard".into(),
            width: layout.width,
            height: layout.height,
            shapes: layout.shapes,
        };
        let events = build.events(&[]).unwrap();
        assert!(
            matches!(&events[..], [CampaignEvent::EncounterSaved { encounter }] if encounter.shapes.len() == kinds.len())
        );
    }

    #[test]
    fn fog_covers_and_reveals_everything() {
        let (mut maps, id) = setup();
        let room = RoomId(Uuid::from_bytes([5; 16]));
        run(
            &mut maps,
            MapOp::Room {
                id,
                room,
                name: "Hall".into(),
                floor: 0,
                cells: vec![(0, 0), (1, 0)],
                hidden: false,
            },
        );
        run(
            &mut maps,
            MapOp::Corridor {
                id,
                floor: -1,
                cells: vec![(3, 3)],
                hidden: false,
            },
        );
        run(&mut maps, MapOp::Fog { id, fog: true });
        assert!(maps[0].meta.fog);
        run(&mut maps, MapOp::Cover { id, hidden: true });
        assert!(
            maps[0].cells.iter().all(|c| c.hidden),
            "every floor is covered"
        );
        assert!(maps[0].rooms.iter().all(|r| r.hidden));
        let again = MapOp::Cover { id, hidden: true }
            .events(&maps, user(9))
            .unwrap();
        assert!(again.is_empty(), "covering twice changes nothing");
        run(&mut maps, MapOp::Cover { id, hidden: false });
        assert!(maps[0].cells.iter().all(|c| !c.hidden) && !maps[0].rooms[0].hidden);
    }

    #[test]
    fn notes_hiding_and_limits() {
        let (mut maps, id) = setup();
        let room = RoomId(Uuid::from_bytes([5; 16]));
        run(
            &mut maps,
            MapOp::Room {
                id,
                room,
                name: "Vault".into(),
                floor: 0,
                cells: vec![(0, 0), (1, 0)],
                hidden: false,
            },
        );
        let note = |kind, text: &str| MapOp::Note {
            id,
            note: MapNote {
                anchor: Anchor::Room(room),
                kind,
                text: text.into(),
            },
        };
        run(&mut maps, note(NoteKind::Public, "Smells of sulphur"));
        run(&mut maps, note(NoteKind::Dm, "Mimic in the chest"));
        run(&mut maps, note(NoteKind::Public, "Smells of rot"));
        assert_eq!(maps[0].notes.len(), 2, "one note per kind, replaced");
        run(&mut maps, note(NoteKind::Dm, ""));
        assert_eq!(maps[0].notes.len(), 1, "an empty note is removed");
        run(
            &mut maps,
            MapOp::HideRoom {
                id,
                room,
                hidden: true,
            },
        );
        assert!(maps[0].rooms[0].hidden && maps[0].cells.iter().all(|c| c.hidden));
        let far = MapOp::Corridor {
            id,
            floor: 0,
            cells: vec![(MAX_COORD + 1, 0)],
            hidden: false,
        };
        assert!(far.events(&maps, user(9)).is_err());
        let big = MapOp::Corridor {
            id,
            floor: 0,
            cells: (0..=MAX_BATCH as i32).map(|x| (x, 9)).collect(),
            hidden: false,
        };
        assert!(big.events(&maps, user(9)).is_err());
        let lost = MapOp::Note {
            id,
            note: MapNote {
                anchor: Anchor::Cell {
                    floor: 0,
                    x: 50,
                    y: 50,
                },
                kind: NoteKind::Public,
                text: "x".into(),
            },
        };
        assert!(
            lost.events(&maps, user(9)).is_err(),
            "notes need a cell or room"
        );
    }
}
