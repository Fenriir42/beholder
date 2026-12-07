use beholder_core::combat::EncounterOp;
use beholder_core::explore::{
    Anchor, Cell, CellKind, Edge, Element, ElementKind, ElementLabel, ExploreMap, FloorIndex,
    MAX_BATCH, MAX_LABEL, MAX_NOTE, MapNote, MapOp, NoteKind, Side, Way, room_battle_map,
};
use beholder_core::{CampaignId, EncounterId, MapId, Role, RoomId, ShapeId, UserId};
use leptos::prelude::*;
use leptos::task::spawn_local_scoped;
use wasm_bindgen::JsCast;

use crate::app::{error_key, use_app};
use crate::i18n::{I18n, use_i18n};
use crate::screens::combat::fresh;
use crate::{icons, ipc};

const VIEW_COLS: f64 = 40.0;
const VIEW_ROWS: f64 = 26.0;
const CELL: f64 = 1.0;

#[derive(serde::Serialize)]
struct OpArgs {
    campaign_id: String,
    op: MapOp,
}

#[derive(serde::Serialize)]
struct ExportArgs {
    campaign_id: String,
    map: MapId,
    floor: i16,
    title: String,
    include_hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Pan,
    Reveal,
    Cover,
}

#[derive(Clone, Copy)]
struct Ctx {
    campaign: CampaignId,
    is_dm: Memo<bool>,
    me: Memo<Option<UserId>>,
    open_encounter: Callback<EncounterId>,
}

impl Ctx {
    fn send(&self, op: MapOp) {
        let ctx = use_app();
        let campaign = self.campaign;
        spawn_local_scoped(async move {
            let args = OpArgs {
                campaign_id: campaign.to_string(),
                op,
            };
            if let Err(e) = ipc::call::<()>("map_command", args).await {
                ctx.notify(error_key(e));
            }
        });
    }
}

fn floor_label(i18n: I18n, floor: i16) -> String {
    match floor {
        0 => i18n.t("explore-ground"),
        f => i18n.tr("explore-floor", &[("n", format!("{f:+}").into())]),
    }
}

fn element_key(k: ElementKind) -> &'static str {
    match k {
        ElementKind::Chest => "element-chest",
        ElementKind::Trap => "element-trap",
        ElementKind::Lever => "element-lever",
        ElementKind::Statue => "element-statue",
        ElementKind::Altar => "element-altar",
        ElementKind::Light => "element-light",
        ElementKind::Mark => "element-mark",
    }
}

fn element_glyph(e: Element, x: f64, y: f64) -> AnyView {
    let class = if e.hidden {
        "explore-element explore-element-hidden"
    } else {
        "explore-element"
    };
    let (cx, cy) = (x + 0.5, y + 0.5);
    match e.kind {
        ElementKind::Chest => view! {
            <g class=class>
                <rect x=x + 0.22 y=y + 0.3 width="0.56" height="0.4"></rect>
                <line x1=x + 0.22 y1=y + 0.45 x2=x + 0.78 y2=y + 0.45></line>
            </g>
        }
        .into_any(),
        ElementKind::Trap => view! {
            <g class=class>
                <circle cx=cx cy=cy r="0.3" class="explore-element-ring"></circle>
                <line x1=cx - 0.18 y1=cy - 0.18 x2=cx + 0.18 y2=cy + 0.18></line>
                <line x1=cx + 0.18 y1=cy - 0.18 x2=cx - 0.18 y2=cy + 0.18></line>
            </g>
        }
        .into_any(),
        ElementKind::Lever => view! {
            <g class=class>
                <line x1=cx y1=y + 0.75 x2=cx + 0.2 y2=y + 0.28></line>
                <circle cx=cx + 0.2 cy=y + 0.28 r="0.08"></circle>
                <line x1=cx - 0.2 y1=y + 0.75 x2=cx + 0.2 y2=y + 0.75></line>
            </g>
        }
        .into_any(),
        ElementKind::Statue => view! {
            <g class=class>
                <circle cx=cx cy=y + 0.32 r="0.13"></circle>
                <rect x=cx - 0.18 y=y + 0.5 width="0.36" height="0.25"></rect>
            </g>
        }
        .into_any(),
        ElementKind::Altar => view! {
            <g class=class>
                <rect x=x + 0.2 y=y + 0.42 width="0.6" height="0.22"></rect>
                <line x1=cx y1=y + 0.2 x2=cx y2=y + 0.42></line>
            </g>
        }
        .into_any(),
        ElementKind::Light => view! {
            <g class=class>
                <circle cx=cx cy=cy r="0.12"></circle>
                <circle cx=cx cy=cy r="0.3" class="explore-element-ring"></circle>
            </g>
        }
        .into_any(),
        ElementKind::Mark => view! {
            <g class=class>
                <path d=format!("M{cx} {}L{} {cy}L{cx} {}L{} {cy}Z", y + 0.2, x + 0.8, y + 0.8, x + 0.2)></path>
            </g>
        }
        .into_any(),
    }
}

fn way_key(w: Way) -> &'static str {
    match w {
        Way::Both => "explore-way-both",
        Way::Forward => "explore-way-forward",
        Way::Back => "explore-way-back",
    }
}

fn edge_key(e: Edge) -> &'static str {
    match e {
        Edge::Auto => "explore-edge-auto",
        Edge::Open => "explore-edge-open",
        Edge::Door => "explore-edge-door",
        Edge::Wall => "explore-edge-wall",
    }
}

fn side_key(s: Side) -> &'static str {
    match s {
        Side::North => "explore-side-north",
        Side::East => "explore-side-east",
        Side::South => "explore-side-south",
        Side::West => "explore-side-west",
    }
}

#[component]
pub fn Explore(id: CampaignId, open_encounter: Callback<EncounterId>) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let me = Memo::new(move |_| ctx.view.with(|v| v.user.as_ref().map(|u| u.id)));
    let is_dm = Memo::new(move |_| {
        ctx.view.with(|v| {
            let me = v.user.as_ref()?.id;
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == id)?
                .campaign
                .role_of(me)
        }) == Some(Role::Dm)
    });
    let c = Ctx {
        campaign: id,
        is_dm,
        me,
        open_encounter,
    };
    let list = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == id)
                .map(|c| {
                    c.campaign
                        .maps
                        .iter()
                        .map(|m| m.meta.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let chosen = RwSignal::new(None::<MapId>);
    let current = Memo::new(move |_| {
        list.with(|l| {
            chosen
                .get()
                .filter(|c| l.iter().any(|m| m.id == *c))
                .or_else(|| l.first().map(|m| m.id))
        })
    });
    let new_name = RwSignal::new(String::new());
    let new_shared = RwSignal::new(true);
    let create = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked();
        let shared = new_shared.get_untracked() || !is_dm.get_untracked();
        spawn_local_scoped(async move {
            if let Some(mid) = fresh::<MapId>(1).await.into_iter().next() {
                c.send(MapOp::Create {
                    id: mid,
                    name,
                    shared,
                });
                new_name.set(String::new());
                chosen.set(Some(mid));
            }
        });
    };
    let picker = move || {
        let options = list
            .get()
            .into_iter()
            .map(|m| {
                let label = if m.shared {
                    m.name.clone()
                } else {
                    format!("{} · {}", m.name, i18n.t("explore-dm-only"))
                };
                view! { <option value=m.id.to_string() selected=current.get() == Some(m.id)>{label}</option> }
            })
            .collect_view();
        view! {
            <label class="filter"><span>{move || i18n.t("explore-map")}</span>
                <select on:change=move |ev| chosen.set(event_target_value(&ev).parse().ok().map(MapId))>{options}</select>
            </label>
        }
    };
    view! {
        <section class="home explore">
            <h1>{move || i18n.t("nav-maps")}</h1>
            <div class="toolbar">
                {move || (!list.with(Vec::is_empty)).then(picker)}
                <form class="toolbar" on:submit=create>
                    <input type="text" required maxlength="80" bind:value=new_name
                        placeholder=move || i18n.t("explore-new-name") aria-label=move || i18n.t("explore-new-name")/>
                    {move || is_dm.get().then(|| view! {
                        <label class="choice small">
                            <input type="checkbox" bind:checked=new_shared/>
                            {move || i18n.t("explore-shared")}
                        </label>
                    })}
                    <button type="submit">{icons::plus()}{move || i18n.t("explore-new")}</button>
                </form>
            </div>
            {move || match current.get() {
                Some(mid) => view! { <MapView c=c id=mid/> }.into_any(),
                None => view! { <p class="empty">{move || i18n.t("explore-none")}</p> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn MapView(c: Ctx, id: MapId) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let map = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|x| x.campaign.id == c.campaign)?
                .campaign
                .maps
                .iter()
                .find(|m| m.meta.id == id)
                .cloned()
        })
    });
    let floor = RwSignal::new(0_i16);
    let origin = RwSignal::new((-VIEW_COLS / 2.0, -VIEW_ROWS / 2.0));
    let scale = RwSignal::new(1.0_f64);
    let tool = RwSignal::new(Tool::Select);
    let selection = RwSignal::new(Vec::<(i32, i32)>::new());
    let anchor = RwSignal::new(None::<(i32, i32)>);
    let pan_from = RwSignal::new(None::<(f64, f64, f64, f64, (f64, f64))>);
    let hide_new = RwSignal::new(false);
    let fog = Memo::new(move |_| map.with(|m| m.as_ref().is_some_and(|m| m.meta.fog)));
    Effect::new(move |_| hide_new.set(fog.get()));

    let size = move || (VIEW_COLS / scale.get(), VIEW_ROWS / scale.get());
    let cell_at = move |ev: &leptos::ev::PointerEvent| -> Option<(f64, f64)> {
        let el = ev.current_target()?.dyn_into::<web_sys::Element>().ok()?;
        let r = el.get_bounding_client_rect();
        if r.width() <= 0.0 {
            return None;
        }
        let (ox, oy) = origin.get_untracked();
        let (w, h) = (
            VIEW_COLS / scale.get_untracked(),
            VIEW_ROWS / scale.get_untracked(),
        );
        Some((
            ox + (f64::from(ev.client_x()) - r.left()) / r.width() * w,
            oy + (f64::from(ev.client_y()) - r.top()) / r.height() * h,
        ))
    };
    let rect = |a: (i32, i32), b: (i32, i32)| -> Vec<(i32, i32)> {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .take(MAX_BATCH)
            .collect()
    };
    let down = move |ev: leptos::ev::PointerEvent| {
        let Some((fx, fy)) = cell_at(&ev) else {
            return;
        };
        if let Some(el) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        if tool.get_untracked() == Tool::Pan || ev.button() == 1 {
            let (pw, ph) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| {
                    let r = el.get_bounding_client_rect();
                    (r.width(), r.height())
                })
                .unwrap_or((1.0, 1.0));
            pan_from.set(Some((
                f64::from(ev.client_x()),
                f64::from(ev.client_y()),
                pw.max(1.0),
                ph.max(1.0),
                origin.get_untracked(),
            )));
            return;
        }
        let cell = (fx.floor() as i32, fy.floor() as i32);
        if ev.ctrl_key() || ev.shift_key() {
            selection.update(|s| match s.iter().position(|c| *c == cell) {
                Some(i) => {
                    s.remove(i);
                }
                None if s.len() < MAX_BATCH => s.push(cell),
                None => {}
            });
            return;
        }
        anchor.set(Some(cell));
        selection.set(vec![cell]);
    };
    let moved = move |ev: leptos::ev::PointerEvent| {
        if let Some((sx, sy, pw, ph, (ox, oy))) = pan_from.get_untracked() {
            let (w, h) = (
                VIEW_COLS / scale.get_untracked(),
                VIEW_ROWS / scale.get_untracked(),
            );
            let dx = (f64::from(ev.client_x()) - sx) / pw * w;
            let dy = (f64::from(ev.client_y()) - sy) / ph * h;
            origin.set((ox - dx, oy - dy));
            return;
        }
        let Some((fx, fy)) = cell_at(&ev) else {
            return;
        };
        if let Some(a) = anchor.get_untracked() {
            let cell = (fx.floor() as i32, fy.floor() as i32);
            let next = rect(a, cell);
            if selection.with_untracked(|s| *s != next) {
                selection.set(next);
            }
        }
    };
    let up = move |_| {
        let dragged = anchor.get_untracked().is_some();
        anchor.set(None);
        pan_from.set(None);
        let hidden = match tool.get_untracked() {
            Tool::Reveal => false,
            Tool::Cover => true,
            Tool::Select | Tool::Pan => return,
        };
        if !dragged {
            return;
        }
        let f = floor.get_untracked();
        let picked = selection.get_untracked();
        let (rooms, cells) = map.with_untracked(|m| {
            let mut rooms: Vec<RoomId> = Vec::new();
            let mut cells = Vec::new();
            if let Some(m) = m {
                for &(x, y) in &picked {
                    match m.cell(f, x, y).map(|c| c.kind) {
                        Some(CellKind::Room(r)) => {
                            if !rooms.contains(&r) {
                                rooms.push(r);
                            }
                        }
                        Some(_) => cells.push((x, y)),
                        None => {}
                    }
                }
            }
            (rooms, cells)
        });
        for room in rooms {
            c.send(MapOp::HideRoom { id, room, hidden });
        }
        if !cells.is_empty() {
            c.send(MapOp::Hide {
                id,
                floor: f,
                cells,
                hidden,
            });
        }
        selection.set(Vec::new());
    };
    let zoom = move |factor: f64| scale.update(|s| *s = (*s * factor).clamp(0.25, 4.0));

    let drawn = move || {
        let m = map.get()?;
        let f = floor.get();
        let (ox, oy) = origin.get();
        let (w, h) = size();
        let index = FloorIndex::new(&m, f);
        let visible = |c: &&Cell| {
            c.floor == f
                && f64::from(c.x) >= ox - 1.0
                && f64::from(c.x) <= ox + w
                && f64::from(c.y) >= oy - 1.0
                && f64::from(c.y) <= oy + h
        };
        let cells: Vec<Cell> = m.cells.iter().filter(visible).copied().collect();
        let mut out = Vec::new();
        for cell in &cells {
            let (x, y) = (f64::from(cell.x), f64::from(cell.y));
            let class = match cell.kind {
                CellKind::Corridor => "explore-corridor",
                CellKind::Room(_) => "explore-room",
                CellKind::Stairs { .. } => "explore-stairs",
            };
            let class = if cell.hidden {
                format!("{class} explore-hidden")
            } else {
                class.to_owned()
            };
            out.push(view! { <rect x=x y=y width=CELL height=CELL class=class></rect> }.into_any());
            if let CellKind::Stairs { to, way } = cell.kind {
                let glyph = match (to > f, way) {
                    (_, Way::Both) => "⇅",
                    (true, Way::Forward) | (false, Way::Back) => "↑",
                    _ => "↓",
                };
                out.push(
                    view! { <text x=x + 0.5 y=y + 0.5 class="explore-glyph">{glyph}</text> }
                        .into_any(),
                );
            }
            if let Some(e) = cell.element {
                out.push(element_glyph(e, x, y));
            }
            for side in Side::ALL {
                let edge = index.edge(cell, side);
                if edge == Edge::Open {
                    continue;
                }
                let (x1, y1, x2, y2) = match side {
                    Side::North => (x, y, x + 1.0, y),
                    Side::East => (x + 1.0, y, x + 1.0, y + 1.0),
                    Side::South => (x, y + 1.0, x + 1.0, y + 1.0),
                    Side::West => (x, y, x, y + 1.0),
                };
                let class = if edge == Edge::Door {
                    "explore-door"
                } else {
                    "explore-wall"
                };
                out.push(view! { <line x1=x1 y1=y1 x2=x2 y2=y2 class=class></line> }.into_any());
            }
        }
        if m.meta.fog {
            for cell in cells.iter().filter(|c| c.hidden) {
                out.push(
                    view! { <rect x=f64::from(cell.x) y=f64::from(cell.y) width=CELL height=CELL class="explore-fog"></rect> }
                        .into_any(),
                );
            }
        }
        for room in &m.rooms {
            let first = cells
                .iter()
                .filter(|c| c.kind == CellKind::Room(room.id))
                .min_by_key(|c| (c.y, c.x));
            if let (Some(c0), false) = (first, room.name.is_empty()) {
                out.push(
                    view! { <text x=f64::from(c0.x) + 0.1 y=f64::from(c0.y) + 0.35 class="explore-label">{room.name.clone()}</text> }
                        .into_any(),
                );
            }
        }
        for (sx, sy) in selection.get() {
            out.push(
                view! { <rect x=f64::from(sx) y=f64::from(sy) width=CELL height=CELL class="explore-selected"></rect> }
                    .into_any(),
            );
        }
        Some(out)
    };

    let grid = move || {
        let (ox, oy) = origin.get();
        let (w, h) = size();
        let mut d = String::new();
        let (x0, y0) = (ox.floor() as i32, oy.floor() as i32);
        for i in 0..=(w.ceil() as i32 + 1) {
            let x = x0 + i;
            d.push_str(&format!("M{x} {y0}V{}", y0 + h.ceil() as i32 + 1));
        }
        for j in 0..=(h.ceil() as i32 + 1) {
            let y = y0 + j;
            d.push_str(&format!("M{x0} {y}H{}", x0 + w.ceil() as i32 + 1));
        }
        d
    };

    let selected_cells = move || selection.get();
    let act = move |op: MapOp| c.send(op);
    let cells_op = move |f: &dyn Fn(i16, Vec<(i32, i32)>) -> MapOp| {
        let cells = selection.get_untracked();
        if !cells.is_empty() {
            act(f(floor.get_untracked(), cells));
        }
    };
    let room_name = RwSignal::new(String::new());
    let stairs_to = RwSignal::new(String::from("-1"));
    let stairs_way = RwSignal::new(Way::Both);
    let make_room = move |_| {
        let cells = selection.get_untracked();
        if cells.is_empty() {
            return;
        }
        let name = room_name.get_untracked();
        let f = floor.get_untracked();
        let hidden = hide_new.get_untracked();
        spawn_local_scoped(async move {
            if let Some(room) = fresh::<RoomId>(1).await.into_iter().next() {
                c.send(MapOp::Room {
                    id,
                    room,
                    name,
                    floor: f,
                    cells,
                    hidden,
                });
                room_name.set(String::new());
            }
        });
    };
    let place_stairs = move |_| {
        let Some(&(x, y)) = selection.with_untracked(|s| s.first().copied()).as_ref() else {
            return;
        };
        let Ok(to) = stairs_to.get_untracked().trim().parse::<i16>() else {
            return;
        };
        act(MapOp::Stairs {
            id,
            floor: floor.get_untracked(),
            x,
            y,
            to,
            way: stairs_way.get_untracked(),
            hidden: hide_new.get_untracked(),
        });
    };

    let floors_panel = move || {
        let mut floors = map.with(|m| m.as_ref().map(ExploreMap::floors).unwrap_or_default());
        let f = floor.get();
        if !floors.contains(&f) {
            floors.push(f);
            floors.sort_unstable();
        }
        let buttons = floors
            .into_iter()
            .rev()
            .map(|n| {
                view! {
                    <button type="button" class="level-filter" class:active=move || floor.get() == n
                        aria-pressed=move || (floor.get() == n).to_string()
                        on:click=move |_| { floor.set(n); selection.set(Vec::new()); }>
                        {floor_label(i18n, n)}
                    </button>
                }
            })
            .collect_view();
        view! {
            <nav class="explore-floors" aria-label=move || i18n.t("explore-floors")>
                <button type="button" aria-label=move || i18n.t("explore-floor-up")
                    on:click=move |_| { floor.update(|f| *f = f.saturating_add(1)); selection.set(Vec::new()); }>"▲"</button>
                {buttons}
                <button type="button" aria-label=move || i18n.t("explore-floor-down")
                    on:click=move |_| { floor.update(|f| *f = f.saturating_sub(1)); selection.set(Vec::new()); }>"▼"</button>
            </nav>
        }
    };

    let export_hidden = RwSignal::new(false);
    let exported = RwSignal::new(None::<String>);
    let export = move |_| {
        let Some(name) = map.with_untracked(|m| m.as_ref().map(|m| m.meta.name.clone())) else {
            return;
        };
        let f = floor.get_untracked();
        let args = ExportArgs {
            campaign_id: c.campaign.to_string(),
            map: id,
            floor: f,
            title: format!("{name} · {}", floor_label(i18n, f)),
            include_hidden: export_hidden.get_untracked(),
        };
        let app = use_app();
        spawn_local_scoped(async move {
            match crate::ipc::call::<String>("map_export", args).await {
                Ok(path) => {
                    exported.try_set(Some(i18n.tr("explore-exported", &[("path", path.into())])));
                }
                Err(e) => app.notify(crate::app::error_key(e)),
            }
        });
    };
    let header = move || {
        let m = map.get()?;
        let manage = c.is_dm.get() || Some(m.meta.owner) == c.me.get();
        let shared = m.meta.shared;
        let confirm = RwSignal::new(false);
        Some(view! {
            <div class="toolbar">
                {manage.then(|| view! {
                    <input type="text" class="grow" maxlength="80" prop:value=m.meta.name.clone()
                        aria-label=move || i18n.t("explore-rename")
                        on:change=move |ev| {
                            let name = event_target_value(&ev);
                            if !name.trim().is_empty() { act(MapOp::Rename { id, name }); }
                        }/>
                })}
                {c.is_dm.get().then(|| view! {
                    <label class="choice small">
                        <input type="checkbox" prop:checked=shared on:change=move |ev| act(MapOp::Share { id, shared: event_target_checked(&ev) })/>
                        {move || i18n.t("explore-shared")}
                    </label>
                    <label class="choice small">
                        <input type="checkbox" bind:checked=hide_new/>
                        {move || i18n.t("explore-draw-hidden")}
                    </label>
                    <label class="choice small">
                        <input type="checkbox" prop:checked=move || fog.get()
                            on:change=move |ev| act(MapOp::Fog { id, fog: event_target_checked(&ev) })/>
                        {move || i18n.t("explore-fog")}
                    </label>
                    <button type="button" class="ghost" on:click=move |_| act(MapOp::Cover { id, hidden: true })>{move || i18n.t("explore-cover-all")}</button>
                    <button type="button" class="ghost" on:click=move |_| act(MapOp::Cover { id, hidden: false })>{move || i18n.t("explore-reveal-all")}</button>
                })}
                <button type="button" class="ghost" on:click=export>{move || i18n.t("explore-export")}</button>
                {c.is_dm.get().then(|| view! {
                    <label class="choice small">
                        <input type="checkbox" bind:checked=export_hidden/>
                        {move || i18n.t("explore-export-hidden")}
                    </label>
                })}
                {move || exported.get().map(|p| view! { <span class="muted small">{p}</span> })}
                {manage.then_some(move || if confirm.get() {
                    view! {
                        <button type="button" class="danger" on:click=move |_| act(MapOp::Delete { id })>{icons::trash()}{move || i18n.t("explore-delete-confirm")}</button>
                        <button type="button" class="ghost" on:click=move |_| confirm.set(false)>{move || i18n.t("cancel")}</button>
                    }.into_any()
                } else {
                    view! { <button type="button" class="ghost" on:click=move |_| confirm.set(true)>{icons::trash()}{move || i18n.t("explore-delete")}</button> }.into_any()
                })}
            </div>
        })
    };

    let tools = move || {
        let has = !selection.with(Vec::is_empty);
        let single = selection.with(|s| s.len() == 1);
        let hidden_new = hide_new.get();
        let ways = [Way::Both, Way::Forward, Way::Back];
        view! {
            <div class="toolbar map-tools" role="group" aria-label=move || i18n.t("map-tools")>
                <button type="button" class="level-filter" class:active=move || tool.get() == Tool::Select
                    aria-pressed=move || (tool.get() == Tool::Select).to_string()
                    on:click=move |_| tool.set(Tool::Select)>{move || i18n.t("map-select")}</button>
                <button type="button" class="level-filter" class:active=move || tool.get() == Tool::Pan
                    aria-pressed=move || (tool.get() == Tool::Pan).to_string()
                    on:click=move |_| tool.set(Tool::Pan)>{move || i18n.t("explore-pan")}</button>
                {move || c.is_dm.get().then(|| view! {
                    <button type="button" class="level-filter" class:active=move || tool.get() == Tool::Reveal
                        aria-pressed=move || (tool.get() == Tool::Reveal).to_string()
                        title=move || i18n.t("explore-brush-hint")
                        on:click=move |_| tool.set(Tool::Reveal)>{move || i18n.t("explore-brush-reveal")}</button>
                    <button type="button" class="level-filter" class:active=move || tool.get() == Tool::Cover
                        aria-pressed=move || (tool.get() == Tool::Cover).to_string()
                        title=move || i18n.t("explore-brush-hint")
                        on:click=move |_| tool.set(Tool::Cover)>{move || i18n.t("explore-brush-cover")}</button>
                })}
                <button type="button" aria-label=move || i18n.t("map-zoom-out") on:click=move |_| zoom(0.8)>"−"</button>
                <button type="button" aria-label=move || i18n.t("map-zoom-in") on:click=move |_| zoom(1.25)>"+"</button>
                <span class="muted small">{move || i18n.tr("explore-selected", &[("n", selection.with(Vec::len).into())])}</span>
            </div>
            <div class="toolbar map-tools">
                <button type="button" disabled=!has
                    on:click=move |_| cells_op(&|floor, cells| MapOp::Corridor { id, floor, cells, hidden: hidden_new })>
                    {move || i18n.t("explore-corridor")}
                </button>
                <input type="text" class="hp-amount" maxlength="80" bind:value=room_name
                    placeholder=move || i18n.t("explore-room-name") aria-label=move || i18n.t("explore-room-name")/>
                <button type="button" disabled=!has on:click=make_room>{move || i18n.t("explore-room")}</button>
                <button type="button" class="ghost" disabled=!has
                    on:click=move |_| cells_op(&|floor, cells| MapOp::Erase { id, floor, cells })>
                    {move || i18n.t("explore-erase")}
                </button>
                {move || c.is_dm.get().then(|| view! {
                    <button type="button" class="ghost" disabled=!has
                        on:click=move |_| cells_op(&|floor, cells| MapOp::Hide { id, floor, cells, hidden: true })>
                        {move || i18n.t("explore-hide")}
                    </button>
                    <button type="button" class="ghost" disabled=!has
                        on:click=move |_| cells_op(&|floor, cells| MapOp::Hide { id, floor, cells, hidden: false })>
                        {move || i18n.t("explore-reveal")}
                    </button>
                })}
            </div>
            <div class="toolbar map-tools">
                <label class="filter"><span>{move || i18n.t("explore-stairs-to")}</span>
                    <input type="number" class="hp-amount" bind:value=stairs_to aria-label=move || i18n.t("explore-stairs-to")/></label>
                <select aria-label=move || i18n.t("explore-way")
                    on:change=move |ev| {
                        let picked = event_target_value(&ev).parse::<usize>().ok().and_then(|i| ways.get(i).copied());
                        if let Some(w) = picked { stairs_way.set(w) }
                    }>
                    {ways.iter().enumerate().map(|(i, w)| view! {
                        <option value=i.to_string() selected=stairs_way.get_untracked() == *w>{i18n.t(way_key(*w))}</option>
                    }).collect_view()}
                </select>
                <button type="button" disabled=!single on:click=place_stairs>{move || i18n.t("explore-stairs")}</button>
            </div>
        }
    };

    let board = move || {
        let (ox, oy) = origin.get();
        let (w, h) = size();
        view! {
            <div class="explore-board">
                <svg class="explore-canvas" viewBox=format!("{ox} {oy} {w} {h}")
                    preserveAspectRatio="none" role="application" aria-label=move || i18n.t("explore-canvas")
                    class:panning=move || tool.get() == Tool::Pan
                    on:pointerdown=down on:pointermove=moved on:pointerup=up on:pointercancel=up>
                    <rect x=ox y=oy width=w height=h class="explore-bg"></rect>
                    <path d=grid() class="explore-grid"></path>
                    {drawn}
                </svg>
            </div>
        }
    };

    view! {
        {header}
        {tools}
        <div class="explore-layout">
            {floors_panel}
            {board}
            <CellPanel c=c id=id map=map floor=floor selection=Signal::derive(selected_cells)/>
        </div>
    }
}

#[component]
fn CellPanel(
    c: Ctx,
    id: MapId,
    map: Memo<Option<ExploreMap>>,
    floor: RwSignal<i16>,
    selection: Signal<Vec<(i32, i32)>>,
) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let focus = Memo::new(move |_| {
        let sel = selection.get();
        let [(x, y)] = sel.as_slice() else {
            return None;
        };
        map.with(|m| {
            m.as_ref()
                .and_then(|m| m.cell(floor.get(), *x, *y).copied())
        })
    });
    let players = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|x| x.campaign.id == c.campaign)
                .map(|x| {
                    x.campaign
                        .members
                        .iter()
                        .filter(|m| m.role == Role::Player)
                        .map(|m| (m.user_id, m.display_name.as_str().to_owned()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    move || {
        let cell = focus.get()?;
        let m = map.get()?;
        let anchor = match cell.kind {
            CellKind::Room(r) => Anchor::Room(r),
            _ => Anchor::Cell {
                floor: cell.floor,
                x: cell.x,
                y: cell.y,
            },
        };
        let room = match cell.kind {
            CellKind::Room(r) => m.rooms.iter().find(|x| x.id == r).cloned(),
            _ => None,
        };
        let text_of = |kind: NoteKind| {
            m.notes
                .iter()
                .find(|n| n.anchor == anchor && n.kind == kind)
                .map(|n| n.text.clone())
                .unwrap_or_default()
        };
        let note_box = move |kind: NoteKind, label: String, text: String| {
            view! {
                <label class="filter explore-note"><span>{label}</span>
                    <textarea rows="3" maxlength=MAX_NOTE prop:value=text
                        on:change=move |ev| c.send(MapOp::Note { id, note: MapNote { anchor, kind, text: event_target_value(&ev) } })></textarea>
                </label>
            }
        };
        let dm = c.is_dm.get();
        let personal = if dm {
            players
                .get()
                .into_iter()
                .map(|(u, name)| {
                    let kind = NoteKind::Personal(u);
                    note_box(
                        kind,
                        i18n.tr("explore-note-for", &[("name", name.into())]),
                        text_of(kind),
                    )
                })
                .collect::<Vec<_>>()
        } else {
            c.me.get()
                .map(|u| {
                    let kind = NoteKind::Personal(u);
                    vec![note_box(kind, i18n.t("explore-note-mine"), text_of(kind))]
                })
                .unwrap_or_default()
        };
        let stairs = match cell.kind {
            CellKind::Stairs { to, way } => Some(view! {
                <div class="toolbar">
                    <span class="small">{i18n.tr("explore-stairs-info", &[("floor", floor_label(i18n, to).into()), ("way", i18n.t(way_key(way)).into())])}</span>
                    <button type="button" class="primary" on:click=move |_| floor.set(to)>{move || i18n.t("explore-go")}</button>
                </div>
            }),
            _ => None,
        };
        let edges = Side::ALL
            .iter()
            .map(|side| {
                let side = *side;
                let current = cell.edges[side.index()];
                let options = [Edge::Auto, Edge::Open, Edge::Door, Edge::Wall];
                view! {
                    <label class="filter"><span>{i18n.t(side_key(side))}</span>
                        <select on:change=move |ev| {
                            let picked = event_target_value(&ev).parse::<usize>().ok().and_then(|i| options.get(i).copied());
                            if let Some(edge) = picked {
                                c.send(MapOp::Edge { id, floor: cell.floor, x: cell.x, y: cell.y, side, edge });
                            }
                        }>
                            {options.iter().enumerate().map(|(i, e)| view! {
                                <option value=i.to_string() selected=*e == current>{i18n.t(edge_key(*e))}</option>
                            }).collect_view()}
                        </select>
                    </label>
                }
            })
            .collect_view();
        let title = room
            .as_ref()
            .map(|r| r.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| match cell.kind {
                CellKind::Corridor => i18n.t("explore-corridor"),
                CellKind::Room(_) => i18n.t("explore-room"),
                CellKind::Stairs { .. } => i18n.t("explore-stairs"),
            });
        let battle = room.as_ref().filter(|_| dm).map(|r| {
            view! { <RoomBattle c=c id=id map=map room=r.id linked=r.encounter name=r.name.clone()/> }
        });
        let room_controls = room.map(|r| {
            let rid = r.id;
            let hidden = r.hidden;
            view! {
                <input type="text" maxlength="80" prop:value=r.name.clone()
                    aria-label=move || i18n.t("explore-room-name") placeholder=move || i18n.t("explore-room-name")
                    on:change=move |ev| c.send(MapOp::RenameRoom { id, room: rid, name: event_target_value(&ev) })/>
                {dm.then(|| view! {
                    <button type="button" class="ghost" on:click=move |_| c.send(MapOp::HideRoom { id, room: rid, hidden: !hidden })>
                        {move || if hidden { i18n.t("explore-reveal-room") } else { i18n.t("explore-hide-room") }}
                    </button>
                })}
            }
        });
        Some(view! {
            <aside class="explore-panel" aria-label=move || i18n.t("explore-panel")>
                <h2>{title}</h2>
                {cell.hidden.then(|| view! { <span class="chip dm">{icons::eye()}{move || i18n.t("combat-hidden-badge")}</span> })}
                {room_controls}
                {battle}
                {stairs}
                <ElementEditor c=c id=id cell=cell/>
                <details class="explore-edges">
                    <summary>{move || i18n.t("explore-edges")}</summary>
                    <div class="toolbar">{edges}</div>
                </details>
                {note_box(NoteKind::Public, i18n.t("explore-note-public"), text_of(NoteKind::Public))}
                {dm.then(|| note_box(NoteKind::Dm, i18n.t("explore-note-dm"), text_of(NoteKind::Dm)))}
                {personal}
            </aside>
        })
    }
}

#[component]
fn ElementEditor(c: Ctx, id: MapId, cell: Cell) -> impl IntoView {
    let i18n = use_i18n();
    let dm = c.is_dm.get_untracked();
    let current = cell.element;
    let kind = RwSignal::new(current.map_or(ElementKind::Chest, |e| e.kind));
    let label = RwSignal::new(
        current
            .map(|e| e.label.as_str().to_owned())
            .unwrap_or_default(),
    );
    let hidden = RwSignal::new(current.is_some_and(|e| e.hidden));
    let at = (cell.floor, cell.x, cell.y);
    let place = move |element: Option<Element>| {
        c.send(MapOp::Element {
            id,
            floor: at.0,
            x: at.1,
            y: at.2,
            element,
        })
    };
    let save = move |_| {
        let Some(text) = ElementLabel::new(&label.get_untracked()) else {
            return;
        };
        place(Some(Element {
            kind: kind.get_untracked(),
            label: text,
            hidden: dm && hidden.get_untracked(),
        }));
    };
    view! {
        <fieldset class="shape-editor">
            <legend>{move || i18n.t("explore-element")}</legend>
            {current.map(|e| view! {
                <p class="small">
                    <strong>{i18n.t(element_key(e.kind))}</strong>
                    {(!e.label.as_str().is_empty()).then(|| format!(" · {}", e.label.as_str()))}
                    {e.hidden.then(|| view! { " " <span class="chip dm">{icons::eye()}{move || i18n.t("combat-hidden-badge")}</span> })}
                </p>
            })}
            <div class="toolbar">
                <select aria-label=move || i18n.t("explore-element")
                    on:change=move |ev| {
                        let picked = event_target_value(&ev).parse::<usize>().ok().and_then(|i| ElementKind::ALL.get(i).copied());
                        if let Some(k) = picked {
                            kind.set(k);
                            if dm && k == ElementKind::Trap { hidden.set(true); }
                        }
                    }>
                    {ElementKind::ALL.iter().enumerate().map(|(i, k)| view! {
                        <option value=i.to_string() selected=kind.get_untracked() == *k>{i18n.t(element_key(*k))}</option>
                    }).collect_view()}
                </select>
                <input type="text" class="grow" maxlength=MAX_LABEL bind:value=label
                    placeholder=move || i18n.t("map-shape-label") aria-label=move || i18n.t("map-shape-label")/>
                {dm.then(|| view! {
                    <label class="choice small">
                        <input type="checkbox" bind:checked=hidden/>
                        {move || i18n.t("combat-hide")}
                    </label>
                })}
            </div>
            <div class="toolbar">
                <button type="button" on:click=save>{move || i18n.t("explore-element-place")}</button>
                {current.is_some().then(|| view! {
                    <button type="button" class="ghost" on:click=move |_| place(None)>{move || i18n.t("explore-element-remove")}</button>
                })}
            </div>
        </fieldset>
    }
}

#[component]
fn RoomBattle(
    c: Ctx,
    id: MapId,
    map: Memo<Option<ExploreMap>>,
    room: RoomId,
    linked: Option<EncounterId>,
    name: String,
) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let encounters = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|x| x.campaign.id == c.campaign)
                .map(|x| {
                    x.campaign
                        .encounters
                        .iter()
                        .map(|e| (e.id, e.name.clone()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let scale = RwSignal::new(2_u8);
    let busy = RwSignal::new(false);
    let link = move |encounter: Option<EncounterId>| {
        c.send(MapOp::LinkRoom {
            id,
            room,
            encounter,
        })
    };
    let title = if name.trim().is_empty() {
        i18n.t("explore-room")
    } else {
        name.clone()
    };
    let create = move |_| {
        let Some(m) = map.get_untracked() else {
            return;
        };
        let title = title.clone();
        let s = scale.get_untracked();
        busy.set(true);
        spawn_local_scoped(async move {
            let shape_ids = fresh::<ShapeId>(beholder_core::combat::MAX_SHAPES).await;
            let encounter = fresh::<EncounterId>(1).await.into_iter().next();
            busy.set(false);
            let (Some(encounter), Some(layout)) = (
                encounter,
                room_battle_map(&m, room, s, &mut shape_ids.into_iter()),
            ) else {
                use_app().notify("explore-too-big");
                return;
            };
            crate::screens::combat::send(
                c.campaign,
                EncounterOp::Build {
                    id: encounter,
                    name: title,
                    width: layout.width,
                    height: layout.height,
                    shapes: layout.shapes,
                },
            );
            link(Some(encounter));
        });
    };
    let linked_name = move || {
        let e = linked?;
        encounters.with(|l| l.iter().find(|(i, _)| *i == e).map(|(_, n)| n.clone()))
    };
    view! {
        <fieldset class="shape-editor">
            <legend>{move || i18n.t("explore-battle")}</legend>
            {move || match (linked, linked_name()) {
                (Some(e), Some(n)) => view! {
                    <div class="toolbar">
                        <span class="grow small">{n}</span>
                        <button type="button" class="primary" on:click=move |_| c.open_encounter.run(e)>{move || i18n.t("explore-battle-open")}</button>
                    </div>
                }.into_any(),
                _ => view! { <p class="muted small">{move || i18n.t("explore-battle-none")}</p> }.into_any(),
            }}
            <label class="filter"><span>{move || i18n.t("explore-battle-link")}</span>
                <select on:change=move |ev| link(event_target_value(&ev).parse().ok().map(EncounterId))>
                    <option value="" selected=linked.is_none()>{move || i18n.t("explore-battle-unlinked")}</option>
                    {move || encounters.get().into_iter().map(|(e, n)| view! {
                        <option value=e.to_string() selected=linked == Some(e)>{n}</option>
                    }).collect_view()}
                </select>
            </label>
            <div class="toolbar">
                <label class="filter"><span>{move || i18n.t("explore-battle-scale")}</span>
                    <select on:change=move |ev| scale.set(event_target_value(&ev).parse().unwrap_or(2))>
                        {[1u8, 2, 3, 4].into_iter().map(|n| view! {
                            <option value=n.to_string() selected=n == 2>{i18n.tr("explore-battle-squares", &[("n", n.into())])}</option>
                        }).collect_view()}
                    </select>
                </label>
                <button type="button" disabled=move || busy.get() on:click=create>{move || i18n.t("explore-battle-create")}</button>
            </div>
        </fieldset>
    }
}
