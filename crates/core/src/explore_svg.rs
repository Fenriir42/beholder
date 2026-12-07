use core::fmt::Write;

use crate::explore::{Cell, CellKind, Edge, ElementKind, ExploreMap, FloorIndex, Side, Way};

const UNIT: i64 = 24;

fn escape(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

fn glyph(k: ElementKind) -> &'static str {
    match k {
        ElementKind::Chest => "▣",
        ElementKind::Trap => "✱",
        ElementKind::Lever => "⊸",
        ElementKind::Statue => "♜",
        ElementKind::Altar => "⊓",
        ElementKind::Light => "☀",
        ElementKind::Mark => "★",
    }
}

pub fn floor_svg(map: &ExploreMap, floor: i16, title: &str, include_hidden: bool) -> String {
    let mut shown = map.clone();
    if !include_hidden {
        let hidden_rooms: Vec<_> = map
            .rooms
            .iter()
            .filter(|r| r.hidden)
            .map(|r| r.id)
            .collect();
        shown.cells.retain(|c| {
            !c.hidden && !matches!(c.kind, CellKind::Room(r) if hidden_rooms.contains(&r))
        });
        for c in &mut shown.cells {
            if c.element.is_some_and(|e| e.hidden) {
                c.element = None;
            }
        }
        shown.rooms.retain(|r| !r.hidden);
    }
    let index = FloorIndex::new(&shown, floor);
    let cells: Vec<&Cell> = shown.cells.iter().filter(|c| c.floor == floor).collect();
    let (min_x, max_x, min_y, max_y) = cells.iter().fold(
        (i32::MAX, i32::MIN, i32::MAX, i32::MIN),
        |(a, b, c, d), k| (a.min(k.x), b.max(k.x), c.min(k.y), d.max(k.y)),
    );
    let (min_x, max_x, min_y, max_y) = if cells.is_empty() {
        (0, 0, 0, 0)
    } else {
        (min_x, max_x, min_y, max_y)
    };
    let px = |x: i32| (i64::from(x) - i64::from(min_x) + 1) * UNIT;
    let py = |y: i32| (i64::from(y) - i64::from(min_y) + 2) * UNIT;
    let width = (i64::from(max_x) - i64::from(min_x) + 3) * UNIT;
    let height = (i64::from(max_y) - i64::from(min_y) + 4) * UNIT;

    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" font-family="sans-serif">"#
    );
    let _ = write!(
        out,
        r##"<rect width="100%" height="100%" fill="#ffffff"/><text x="{UNIT}" y="{}" font-size="16" font-weight="bold" fill="#111111">{}</text>"##,
        UNIT,
        escape(title)
    );
    for c in &cells {
        let fill = match c.kind {
            CellKind::Room(_) => "#e4e4e4",
            CellKind::Corridor => "#f4f4f4",
            CellKind::Stairs { .. } => "#d8d8d8",
        };
        let _ = write!(
            out,
            r#"<rect x="{}" y="{}" width="{UNIT}" height="{UNIT}" fill="{fill}"/>"#,
            px(c.x),
            py(c.y)
        );
    }
    for c in &cells {
        let (x, y) = (px(c.x), py(c.y));
        for side in Side::ALL {
            let (x1, y1, x2, y2) = match side {
                Side::North => (x, y, x + UNIT, y),
                Side::East => (x + UNIT, y, x + UNIT, y + UNIT),
                Side::South => (x, y + UNIT, x + UNIT, y + UNIT),
                Side::West => (x, y, x, y + UNIT),
            };
            match index.edge(c, side) {
                Edge::Wall => {
                    let _ = write!(
                        out,
                        r##"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="#111111" stroke-width="3" stroke-linecap="square"/>"##
                    );
                }
                Edge::Door => {
                    let (mx, my) = ((x1 + x2) / 2, (y1 + y2) / 2);
                    let (w, h) = if y1 == y2 {
                        (UNIT / 2, 6)
                    } else {
                        (6, UNIT / 2)
                    };
                    let _ = write!(
                        out,
                        r##"<rect x="{}" y="{}" width="{w}" height="{h}" fill="#ffffff" stroke="#111111" stroke-width="2"/>"##,
                        mx - w / 2,
                        my - h / 2
                    );
                }
                Edge::Open | Edge::Auto => {}
            }
        }
        if let CellKind::Stairs { to, way } = c.kind {
            let arrow = match way {
                Way::Both => "↕",
                Way::Forward => "→",
                Way::Back => "←",
            };
            let _ = write!(
                out,
                r##"<text x="{}" y="{}" font-size="10" text-anchor="middle" fill="#111111">{arrow}{to}</text>"##,
                x + UNIT / 2,
                y + UNIT * 2 / 3
            );
        }
        if let Some(e) = c.element {
            let _ = write!(
                out,
                r##"<text x="{}" y="{}" font-size="14" text-anchor="middle" fill="#111111">{}</text>"##,
                x + UNIT / 2,
                y + UNIT * 3 / 4,
                glyph(e.kind)
            );
            if !e.label.as_str().is_empty() {
                let _ = write!(
                    out,
                    r##"<text x="{}" y="{}" font-size="9" fill="#333333">{}</text>"##,
                    x + UNIT,
                    y + UNIT / 3,
                    escape(e.label.as_str())
                );
            }
        }
    }
    for room in &shown.rooms {
        let own: Vec<&&Cell> = cells
            .iter()
            .filter(|c| c.kind == CellKind::Room(room.id))
            .collect();
        if own.is_empty() || room.name.trim().is_empty() {
            continue;
        }
        let n = own.len() as i64;
        let cx = own.iter().map(|c| px(c.x)).sum::<i64>() / n + UNIT / 2;
        let cy = own.iter().map(|c| py(c.y)).sum::<i64>() / n + UNIT / 2;
        let _ = write!(
            out,
            r##"<text x="{cx}" y="{cy}" font-size="12" font-weight="bold" text-anchor="middle" fill="#111111">{}</text>"##,
            escape(&room.name)
        );
    }
    out.push_str("</svg>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::{Element, ElementLabel, MapMeta, Room};
    use crate::ids::{MapId, RoomId, UserId};

    fn cell(x: i32, y: i32, kind: CellKind, hidden: bool) -> Cell {
        Cell {
            floor: 0,
            x,
            y,
            kind,
            edges: [Edge::Auto; 4],
            hidden,
            element: None,
        }
    }

    #[test]
    fn floors_export_with_walls_names_and_without_secrets() {
        let hall = RoomId::from_bytes([1; 16]);
        let vault = RoomId::from_bytes([2; 16]);
        let mut map = ExploreMap::new(MapMeta {
            id: MapId::from_bytes([3; 16]),
            name: "Crypt".into(),
            shared: true,
            owner: UserId::from_bytes([4; 16]),
            fog: false,
        });
        map.rooms = vec![
            Room {
                id: hall,
                name: "Hall & <Tombs>".into(),
                hidden: false,
                encounter: None,
            },
            Room {
                id: vault,
                name: "Secret vault".into(),
                hidden: true,
                encounter: None,
            },
        ];
        let mut trapped = cell(2, 0, CellKind::Corridor, false);
        trapped.element = Some(Element {
            kind: ElementKind::Trap,
            label: ElementLabel::new("Pit").unwrap(),
            hidden: true,
        });
        map.cells = vec![
            cell(0, 0, CellKind::Room(hall), false),
            cell(1, 0, CellKind::Room(hall), false),
            trapped,
            cell(5, 5, CellKind::Room(vault), false),
            cell(3, 0, CellKind::Corridor, true),
        ];
        let dm = floor_svg(&map, 0, "Crypt", true);
        assert!(dm.contains("Secret vault") && dm.contains("Pit"));
        let players = floor_svg(&map, 0, "Crypt", false);
        assert!(players.starts_with("<svg") && players.ends_with("</svg>"));
        assert!(
            players.contains("Hall &amp; &lt;Tombs&gt;"),
            "names are escaped"
        );
        assert!(!players.contains("Secret vault") && !players.contains("Pit"));
        assert_eq!(
            players.matches("<rect x=").count(),
            3,
            "only the three shown cells"
        );
        assert!(players.contains("stroke-width=\"3\""), "walls are drawn");
        assert!(floor_svg(&map, 4, "Empty", true).contains("Empty"));
    }
}
