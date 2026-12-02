use beholder_core::actions::{Details, MonsterStats};
use beholder_core::character::HitPoints;
use beholder_core::character::{CharacterChange, CharacterOp};
use beholder_core::combat::{
    Combatant, Condition, Encounter, EncounterOp, Health, Source, TurnUse,
};
use beholder_core::compendium::{Hit, Kind, SearchQuery};
use beholder_core::dice::{DiceOp, Expr, Visibility};
use beholder_core::{
    CampaignId, CharacterId, CombatVisibility, CombatantId, CommandId, EncounterId, Role, UserId,
};
use leptos::prelude::*;
use leptos::task::spawn_local_scoped;
use serde::de::DeserializeOwned;

use crate::app::{AppCtx, error_key, use_app};
use crate::i18n::use_i18n;
use crate::screens::acting::ActingPanel;
use crate::screens::battle_map::{BattleMap, MapCtx};
use crate::screens::bicorne_combat::{
    AttackForm, QuickFoe, WoundCell, WoundControls, foe_from_sheet, is_bicorne,
};
use crate::screens::bicorne_roll::TestOptions;
use crate::screens::dice_view::{RollToast, Roller};
use crate::{icons, ipc};

#[derive(serde::Serialize)]
struct OpArgs {
    campaign_id: String,
    op: EncounterOp,
}

#[derive(serde::Serialize)]
struct AsArgs {
    campaign_id: String,
    encounter: EncounterId,
    player: UserId,
}

#[derive(serde::Serialize)]
struct CountArgs {
    count: usize,
}

#[derive(serde::Serialize)]
struct RollArgs {
    campaign_id: String,
    op: DiceOp,
}

#[derive(serde::Serialize)]
struct SearchArgs {
    query: SearchQuery,
}

#[derive(serde::Serialize)]
struct DetailsArgs {
    refs: Vec<(String, String)>,
}

const CONDITIONS: [&str; 15] = [
    "condition-blinded",
    "condition-charmed",
    "condition-deafened",
    "condition-exhaustion",
    "condition-frightened",
    "condition-grappled",
    "condition-incapacitated",
    "condition-invisible",
    "condition-paralyzed",
    "condition-petrified",
    "condition-poisoned",
    "condition-prone",
    "condition-restrained",
    "condition-stunned",
    "condition-unconscious",
];

pub(crate) fn send(campaign: CampaignId, op: EncounterOp) {
    let ctx = use_app();
    spawn_local_scoped(async move {
        let args = OpArgs {
            campaign_id: campaign.to_string(),
            op,
        };
        if let Err(e) = ipc::call::<()>("encounter_command", args).await {
            ctx.notify(error_key(e));
        }
    });
}

pub(crate) async fn fresh<T: DeserializeOwned>(count: usize) -> Vec<T> {
    ipc::call("new_ids", CountArgs { count })
        .await
        .unwrap_or_default()
}

async fn monster_stats(source: String, key: String) -> MonsterStats {
    let args = DetailsArgs {
        refs: vec![(source, key)],
    };
    ipc::call::<Vec<Option<Details>>>("sheet_details", args)
        .await
        .ok()
        .and_then(|d| d.into_iter().next().flatten())
        .and_then(|d| d.monster)
        .unwrap_or_default()
}

fn health_key(h: Health) -> &'static str {
    match h {
        Health::Healthy => "combat-health-healthy",
        Health::Bloodied => "combat-health-bloodied",
        Health::NearDeath => "combat-health-near-death",
        Health::Down => "combat-health-down",
    }
}

fn parse_num(ev: &leptos::ev::Event) -> Option<i16> {
    event_target_value(ev).trim().parse().ok()
}

#[derive(Clone, Copy)]
struct Tracker {
    campaign: CampaignId,
    encounter: EncounterId,
    source: Signal<Option<Encounter>>,
    is_dm: Signal<bool>,
    me: Signal<Option<UserId>>,
    interactive: bool,
    pending: RwSignal<Vec<(CommandId, EncounterId, CombatantId)>>,
    acting: RwSignal<Option<CombatantId>>,
    follow: RwSignal<bool>,
}

impl Tracker {
    fn send(&self, op: EncounterOp) {
        if self.interactive {
            send(self.campaign, op);
        }
    }

    fn own(&self, ctx: AppCtx, c: &Combatant) -> bool {
        let Source::Character(ch) = c.source else {
            return false;
        };
        let Some(me) = self.me.get_untracked() else {
            return false;
        };
        ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|x| x.campaign.id == self.campaign)
                .is_some_and(|x| {
                    x.campaign
                        .characters
                        .iter()
                        .any(|k| k.id == ch && k.owner == me)
                        || x.campaign.party.iter().any(|k| k.id == ch && k.owner == me)
                })
        })
    }

    fn roll_initiative(&self, c: Combatant, visibility: Visibility) {
        if !self.interactive {
            return;
        }
        let ctx = use_app();
        let i18n = use_i18n();
        let t = *self;
        let reflexes = match (&c.source, &c.bicorne) {
            (Source::Character(ch), _) => ctx.view.with_untracked(|v| {
                v.campaigns
                    .iter()
                    .find(|x| x.campaign.id == t.campaign)
                    .and_then(|x| x.campaign.character(*ch))
                    .and_then(|k| k.bicorne.as_ref().map(|b| b.attributes[0]))
            }),
            (_, Some(f)) => Some(f.reflexes),
            _ => None,
        };
        let character_bonus = match c.source {
            Source::Character(ch) => ctx.view.with_untracked(|v| {
                v.campaigns
                    .iter()
                    .find(|x| x.campaign.id == t.campaign)
                    .and_then(|x| x.campaign.characters.iter().find(|k| k.id == ch))
                    .map(|k| i32::from(k.initiative()))
            }),
            _ => None,
        };
        spawn_local_scoped(async move {
            let bonus = match (&c.source, character_bonus) {
                (_, Some(b)) => b,
                (Source::Monster { source, key }, None) => {
                    monster_stats(source.clone(), key.clone())
                        .await
                        .initiative
                        .map_or(0, i32::from)
                }
                _ => 0,
            };
            let expr = match reflexes {
                Some(r) => Expr {
                    terms: vec![beholder_core::dice::Term {
                        negative: false,
                        count: 2,
                        sides: 6,
                        keep: beholder_core::dice::Keep::All,
                    }],
                    modifier: i32::from(r),
                },
                None => Expr::d20(bonus),
            };
            let op = DiceOp::Roll {
                expr,
                context: i18n.tr("combat-initiative-of", &[("name", c.name.clone().into())]),
                character: Some(c.name.clone()),
                visibility,
                targets: Vec::new(),
            };
            let args = RollArgs {
                campaign_id: t.campaign.to_string(),
                op,
            };
            match ipc::call::<CommandId>("roll_dice", args).await {
                Ok(cmd) => t.pending.update(|p| p.push((cmd, t.encounter, c.id))),
                Err(e) => ctx.notify(error_key(e)),
            }
        });
    }
}

#[component]
pub fn Combat(id: CampaignId, focus: RwSignal<Option<EncounterId>>) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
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
    let encounters = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == id)
                .map(|c| {
                    c.campaign
                        .encounters
                        .iter()
                        .map(|e| (e.id, e.name.clone(), e.active))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let me = Memo::new(move |_| ctx.view.with(|v| v.user.as_ref().map(|u| u.id)));
    let roller = Roller::new(id);
    Effect::new(move |_| {
        if is_dm.get() {
            roller.visibility.set(Visibility::ToDm);
        }
    });
    let acting = RwSignal::new(None::<CombatantId>);
    let preview_as = RwSignal::new(None::<UserId>);
    let previewed = RwSignal::new(None::<Option<Encounter>>);
    let players = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == id)
                .map(|c| {
                    c.campaign
                        .members
                        .iter()
                        .filter(|m| m.role == Role::Player)
                        .map(|m| (m.user_id, m.display_name.as_str().to_owned()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    let asked = StoredValue::new(0_u32);
    let watched = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == id)
                .map(|c| (c.campaign.encounters.clone(), c.campaign.settings))
        })
    });
    let preview_state = Memo::new(move |_| {
        previewed.with(|p| match p {
            None => 0_u8,
            Some(None) => 1,
            Some(Some(_)) => 2,
        })
    });
    let follow = RwSignal::new(false);
    let selected = RwSignal::new(focus.get_untracked());
    let current = Memo::new(move |_| {
        encounters.with(|list| {
            selected
                .get()
                .filter(|s| list.iter().any(|e| e.0 == *s))
                .or_else(|| list.iter().find(|e| e.2).map(|e| e.0))
                .or_else(|| list.first().map(|e| e.0))
        })
    });
    let pending = RwSignal::new(Vec::<(CommandId, EncounterId, CombatantId)>::new());
    Effect::new(move |_| {
        if pending.with(Vec::is_empty) {
            return;
        }
        let waiting = pending.get();
        let done: Vec<(CommandId, EncounterId, CombatantId, i32)> = ctx.view.with(|v| {
            let Some(c) = v.campaigns.iter().find(|c| c.campaign.id == id) else {
                return Vec::new();
            };
            waiting
                .iter()
                .filter_map(|(cmd, e, k)| {
                    let r = c.campaign.rolls.iter().find(|r| r.id == *cmd)?;
                    Some((*cmd, *e, *k, r.outcome.total))
                })
                .collect()
        });
        if done.is_empty() {
            return;
        }
        pending.update(|p| p.retain(|(cmd, ..)| !done.iter().any(|d| d.0 == *cmd)));
        for (_, e, k, total) in done {
            send(
                id,
                EncounterOp::SetInitiative {
                    id: e,
                    combatant: k,
                    initiative: Some(total.clamp(-999, 999) as i16),
                },
            );
        }
    });

    Effect::new(move |_| {
        let (Some(player), Some(eid)) = (preview_as.get(), current.get()) else {
            previewed.set(None);
            return;
        };
        watched.track();
        asked.update_value(|n| *n += 1);
        let ticket = asked.get_value();
        spawn_local_scoped(async move {
            let args = AsArgs {
                campaign_id: id.to_string(),
                encounter: eid,
                player,
            };
            let result = ipc::call::<Option<Encounter>>("encounter_as", args).await;
            if asked.try_get_value() != Some(ticket) {
                return;
            }
            match result {
                Ok(e) => {
                    previewed.try_set(Some(e));
                }
                Err(e) => {
                    ctx.notify(error_key(e));
                    preview_as.try_set(None);
                }
            }
        });
    });
    let preview_picker = move || {
        let list = players.get();
        (!list.is_empty()).then(|| {
            let options = list
                .into_iter()
                .map(|(uid, name)| view! { <option value=uid.to_string()>{name}</option> })
                .collect_view();
            view! {
                <label class="filter"><span>{move || i18n.t("preview-as")}</span>
                    <select prop:value=move || preview_as.get().map(|u| u.to_string()).unwrap_or_default()
                        on:change=move |ev| preview_as.set(event_target_value(&ev).parse().ok().map(UserId))>
                        <option value="">{move || i18n.t("preview-dm")}</option>
                        {options}
                    </select>
                </label>
            }
        })
    };
    let new_name = RwSignal::new(String::new());
    let create = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked();
        spawn_local_scoped(async move {
            if let Some(eid) = fresh::<EncounterId>(1).await.into_iter().next() {
                send(id, EncounterOp::Create { id: eid, name });
                new_name.set(String::new());
                selected.set(Some(eid));
            }
        });
    };
    let picker = move || {
        let options = encounters
            .get()
            .into_iter()
            .map(|(eid, name, active)| {
                let label = if active {
                    format!("{name} · {}", i18n.t("combat-running"))
                } else {
                    name
                };
                view! { <option value=eid.to_string() selected=current.get() == Some(eid)>{label}</option> }
            })
            .collect_view();
        view! {
            <label class="filter"><span>{move || i18n.t("combat-encounter")}</span>
                <select on:change=move |ev| selected.set(event_target_value(&ev).parse().ok().map(EncounterId))>
                    {options}
                </select>
            </label>
        }
    };

    view! {
        <section class="home combat">
            <h1>{move || i18n.t("nav-combat")}</h1>
            {move || is_dm.get().then(|| view! {
                <div class="toolbar">
                    {move || (!encounters.with(Vec::is_empty)).then(picker)}
                    {preview_picker}
                    <form class="toolbar" on:submit=create>
                        <input type="text" required maxlength="80" bind:value=new_name
                            placeholder=move || i18n.t("combat-new-name") aria-label=move || i18n.t("combat-new-name")/>
                        <button type="submit">{icons::plus()}{move || i18n.t("combat-new")}</button>
                    </form>
                </div>
            })}
            {move || match (current.get(), preview_as.get()) {
                (Some(eid), Some(player)) => {
                    let source = Signal::derive(move || previewed.get().flatten());
                    let t = Tracker {
                        campaign: id,
                        encounter: eid,
                        source,
                        is_dm: Signal::stored(false),
                        me: Signal::stored(Some(player)),
                        interactive: false,
                        pending,
                        acting,
                        follow,
                    };
                    let m = MapCtx {
                        campaign: id,
                        encounter: source,
                        is_dm: Signal::stored(false),
                        me: Signal::stored(Some(player)),
                        interactive: false,
                        roller,
                        acting: None,
                    };
                    view! {
                        <p class="preview-banner" role="status">{move || i18n.t("preview-banner")}</p>
                        {move || match preview_state.get() {
                            0 => view! { <p class="muted">{move || i18n.t("preview-loading")}</p> }.into_any(),
                            1 => view! { <p class="empty">{move || i18n.t("combat-none")}</p> }.into_any(),
                            _ => view! {
                                <div class="combat-layout">
                                    <div class="tracker-col"><TrackerView t=t/></div>
                                    <BattleMap m=m/>
                                </div>
                            }.into_any(),
                        }}
                    }.into_any()
                }
                (Some(eid), None) => {
                    let encounter = Memo::new(move |_| ctx.view.with(|v| {
                        v.campaigns
                            .iter()
                            .find(|c| c.campaign.id == id)
                            .and_then(|c| c.campaign.encounters.iter().find(|e| e.id == eid))
                            .cloned()
                    }));
                    let t = Tracker {
                        campaign: id,
                        encounter: eid,
                        source: encounter.into(),
                        is_dm: is_dm.into(),
                        me: me.into(),
                        interactive: true,
                        pending,
                        acting,
                        follow,
                    };
                    let m = MapCtx {
                        campaign: id,
                        encounter: encounter.into(),
                        is_dm: is_dm.into(),
                        me: me.into(),
                        interactive: true,
                        roller,
                        acting: Some(acting),
                    };
                    let actor = Memo::new(move |_| {
                        let cid = acting.get()?;
                        encounter.with(|e| e.as_ref()?.combatants.iter().find(|c| c.id == cid).cloned())
                    });
                    let close = Callback::new(move |()| { acting.set(None); follow.set(false); });
                    view! {
                        <RollToast roller=roller/>
                        <div class="combat-layout">
                            <div class="tracker-col"><TrackerView t=t/></div>
                            <BattleMap m=m/>
                        </div>
                        {move || actor.with(Option::is_some).then(|| view! { <ActingPanel campaign=id combatant=actor on_close=close/> })}
                    }.into_any()
                }
                (None, _) => view! {
                    <p class="empty">{move || if is_dm.get() { i18n.t("combat-none-dm") } else { i18n.t("combat-none") }}</p>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn TrackerView(t: Tracker) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let encounter = Memo::new(move |_| {
        t.source.with(|e| {
            e.as_ref().map(|e| Encounter {
                shapes: Vec::new(),
                ..e.clone()
            })
        })
    });
    let visibility = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == t.campaign)
                .map(|c| c.campaign.settings.combat_visibility)
        })
    });
    let combatants = Memo::new(move |_| {
        encounter.with(|e| e.as_ref().map(|e| e.combatants.clone()).unwrap_or_default())
    });
    let turn = Memo::new(move |_| encounter.with(|e| e.as_ref().and_then(|e| e.turn)));
    Effect::new(move |_| {
        if let Some(cid) = turn.get()
            && t.follow.get()
        {
            t.acting.set(Some(cid));
        }
    });
    let round = Memo::new(move |_| encounter.with(|e| e.as_ref().map_or(0, |e| e.round)));
    let eid = t.encounter;

    let header = move || {
        let e = encounter.get()?;
        let active = e.active;
        let confirm = RwSignal::new(false);
        let rename = move |ev: leptos::ev::Event| {
            let name = event_target_value(&ev);
            if !name.trim().is_empty() {
                t.send(EncounterOp::Rename { id: eid, name });
            }
        };
        Some(view! {
            <div class="toolbar">
                <input type="text" class="grow" maxlength="80" prop:value=e.name.clone() on:change=rename
                    aria-label=move || i18n.t("combat-rename")/>
                {active.then(|| view! { <span class="badge">{move || i18n.t("combat-running")}</span> })}
                <button type="button" class:primary=!active
                    on:click=move |_| t.send(EncounterOp::Activate { id: eid, active: !active })>
                    {move || if active { i18n.t("combat-stop") } else { i18n.t("combat-run") }}
                </button>
                {move || if confirm.get() {
                    view! {
                        <button type="button" class="danger" on:click=move |_| t.send(EncounterOp::Delete { id: eid })>
                            {icons::trash()}{move || i18n.t("combat-delete-confirm")}
                        </button>
                        <button type="button" class="ghost" on:click=move |_| confirm.set(false)>{move || i18n.t("cancel")}</button>
                    }.into_any()
                } else {
                    view! {
                        <button type="button" class="ghost" on:click=move |_| confirm.set(true)>
                            {icons::trash()}{move || i18n.t("combat-delete")}
                        </button>
                    }.into_any()
                }}
            </div>
        })
    };

    let roll_others = move |_| {
        for c in combatants.get_untracked() {
            if c.initiative.is_none() && !matches!(c.source, Source::Character(_)) {
                t.roll_initiative(c, Visibility::ToDm);
            }
        }
    };
    let round_bar = move || {
        let r = round.get();
        let dm = t.is_dm.get();
        view! {
            <div class="toolbar round-bar">
                <strong class="grow">
                    {move || if r == 0 { i18n.t("combat-not-started") } else { i18n.tr("combat-round", &[("n", r.into())]) }}
                </strong>
                {dm.then(|| view! {
                    <label class="choice small">
                        <input type="checkbox" prop:checked=move || t.follow.get()
                            on:change=move |ev| t.follow.set(event_target_checked(&ev))/>
                        {move || i18n.t("acting-follow")}
                    </label>
                    <button type="button" class="ghost" on:click=roll_others>{icons::dice()}{move || i18n.t("combat-roll-others")}</button>
                    <button type="button" class="ghost" on:click=move |_| t.send(EncounterOp::ResetCombat { id: eid })>{move || i18n.t("combat-reset")}</button>
                    <button type="button" disabled=r == 0 on:click=move |_| t.send(EncounterOp::PreviousTurn { id: eid })>{move || i18n.t("combat-previous")}</button>
                    <button type="button" class="primary" on:click=move |_| t.send(EncounterOp::NextTurn { id: eid })>
                        {move || if r == 0 { i18n.t("combat-start") } else { i18n.t("combat-next") }}
                    </button>
                })}
            </div>
        }
    };

    let hidden_tracker = move || {
        !t.is_dm.get()
            && visibility.get() == Some(CombatVisibility::Hidden)
            && combatants.with(Vec::is_empty)
    };

    view! {
        {move || t.is_dm.get().then(header)}
        {move || if hidden_tracker() {
            view! { <p class="muted">{move || i18n.t("combat-hidden-tracker")}</p> }.into_any()
        } else {
            view! {
                {round_bar}
                <ul class="list plain tracker" aria-label=move || i18n.t("combat-order")>
                    <For each=move || combatants.get() key=|c| c.id let(c)>
                        <CombatantRow t=t cid=c.id combatants=combatants turn=turn/>
                    </For>
                </ul>
            }.into_any()
        }}
        {move || t.is_dm.get().then(|| view! { <AddCombatants t=t combatants=combatants/> })}
    }
}

#[component]
fn CombatantRow(
    t: Tracker,
    cid: CombatantId,
    combatants: Memo<Vec<Combatant>>,
    turn: Memo<Option<CombatantId>>,
) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let eid = t.encounter;
    let combatant =
        Memo::new(move |_| combatants.with(|l| l.iter().find(|c| c.id == cid).cloned()));
    let current = move || turn.get() == Some(cid);
    let amount = RwSignal::new(String::new());
    let put = move |f: &dyn Fn(&mut Combatant)| {
        if let Some(mut c) = combatant.get_untracked() {
            f(&mut c);
            t.send(EncounterOp::PutCombatant {
                id: eid,
                combatant: c,
            });
        }
    };
    let hit = move |sign: i16| {
        if !t.interactive {
            return;
        }
        if let (Ok(n), Some(c)) = (
            amount.get_untracked().trim().parse::<i16>(),
            combatant.get_untracked(),
        ) {
            amount.set(String::new());
            apply_amount(t.campaign, eid, &c, n.abs() * sign);
        }
    };
    let turn_use = move || {
        let c = combatant.get()?;
        let editable = t.interactive && (t.is_dm.get() || t.own(ctx, &c));
        let used = c.used;
        let set = move |next: TurnUse| {
            t.send(EncounterOp::UseTurn {
                id: eid,
                combatant: cid,
                used: next,
            })
        };
        let flag = move |on: bool, key: &'static str, next: TurnUse| {
            let text = move || format!("{}{}", if on { "✓ " } else { "" }, i18n.t(key));
            if editable {
                view! {
                    <button type="button" class="level-filter" class:active=on aria-pressed=on.to_string()
                        on:click=move |_| set(next)>{text}</button>
                }
                .into_any()
            } else {
                view! { <span class="chip private" class:used=on>{text}</span> }.into_any()
            }
        };
        let moved = match c.speed {
            Some(s) => i18n.tr(
                "turn-moved-of",
                &[("moved", used.moved.into()), ("speed", s.into())],
            ),
            None => i18n.tr("turn-moved", &[("moved", used.moved.into())]),
        };
        Some(view! {
            <span class="turn-use" role="group" aria-label=move || i18n.t("turn-label")>
                {flag(used.action, "turn-action", TurnUse { action: !used.action, ..used })}
                {flag(used.bonus, "turn-bonus", TurnUse { bonus: !used.bonus, ..used })}
                {flag(used.reaction, "turn-reaction", TurnUse { reaction: !used.reaction, ..used })}
                <span class="small">{moved}</span>
                {editable.then(|| view! {
                    <button type="button" class="icon-button" aria-label=move || i18n.t("turn-less")
                        on:click=move |_| set(TurnUse { moved: used.moved.saturating_sub(5), ..used })>"−5"</button>
                    <button type="button" class="icon-button" aria-label=move || i18n.t("turn-more")
                        on:click=move |_| set(TurnUse { moved: used.moved.saturating_add(5).min(10_000), ..used })>"+5"</button>
                })}
            </span>
        })
    };

    let initiative = move || {
        let c = combatant.get()?;
        let editable = t.is_dm.get() || t.own(ctx, &c);
        let value = c.initiative.map(|i| i.to_string()).unwrap_or_default();
        Some(if editable {
            let visibility = if t.is_dm.get() && !matches!(c.source, Source::Character(_)) {
                Visibility::ToDm
            } else {
                Visibility::Public
            };
            let stored = StoredValue::new(c);
            view! {
                <span class="init-cell">
                    <input type="number" class="init" min="-99" max="99" prop:value=value
                        aria-label=move || i18n.t("combat-initiative")
                        on:change=move |ev| t.send(EncounterOp::SetInitiative { id: eid, combatant: cid, initiative: parse_num(&ev) })/>
                    <button type="button" class="ghost icon-button" title=move || i18n.t("combat-roll-initiative")
                        aria-label=move || i18n.t("combat-roll-initiative")
                        on:click=move |_| t.roll_initiative(stored.get_value(), visibility)>
                        {icons::dice()}
                    </button>
                </span>
            }
            .into_any()
        } else {
            view! { <strong class="init-cell">{if value.is_empty() { "—".to_owned() } else { value }}</strong> }.into_any()
        })
    };

    let conditions = move || {
        let c = combatant.get()?;
        let dm = t.is_dm.get();
        let chips = c
            .conditions
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let label = match k.rounds {
                    Some(r) => format!("{} ({r})", k.name),
                    None => k.name.clone(),
                };
                if dm {
                    let name = k.name.clone();
                    view! {
                        <button type="button" class="chip private"
                            aria-label=move || i18n.tr("combat-remove-condition", &[("name", name.clone().into())])
                            on:click=move |_| put(&|c: &mut Combatant| { c.conditions.remove(i); })>
                            {label}" ✕"
                        </button>
                    }
                    .into_any()
                } else {
                    view! { <span class="chip private">{label}</span> }.into_any()
                }
            })
            .collect_view();
        Some(view! {
            <span class="chips">
                {c.hidden.then(|| view! { <span class="chip dm">{icons::eye()}{move || i18n.t("combat-hidden-badge")}</span> })}
                {c.concentration.then(|| view! { <span class="chip shared">{move || i18n.t("combat-concentration")}</span> })}
                {chips}
            </span>
        })
    };

    let bicorne = is_bicorne(ctx, t.campaign);
    let hp = move || {
        let c = combatant.get()?;
        if bicorne && (c.bicorne.is_some() || matches!(c.source, Source::Character(_))) {
            return Some(view! { <WoundCell campaign=t.campaign combatant=c/> }.into_any());
        }
        if let Some(h) = c.health {
            return Some(
                view! { <span class="health">{move || i18n.t(health_key(h))}</span> }.into_any(),
            );
        }
        let HitPoints { current, max, temp } = match c.source {
            Source::Character(ch) => character_hp(ctx, t.campaign, ch).unwrap_or(c.hp),
            _ => c.hp,
        };
        let down = current <= 0;
        let text = if temp > 0 {
            format!("{current}/{max} (+{temp})")
        } else {
            format!("{current}/{max}")
        };
        Some(view! {
            <span class="hp-cell">
                <span class="muted small">{move || i18n.t("combat-hp")}</span>" "
                <strong>{text}</strong>
                {down.then(|| view! { <span class="small">" · "{move || i18n.t("combat-health-down")}</span> })}
            </span>
        }
        .into_any())
    };

    let dm_controls = move || {
        t.is_dm.get().then(|| {
            let condition = RwSignal::new(String::new());
            let rounds = RwSignal::new(String::new());
            let add_condition = move |ev: leptos::ev::SubmitEvent| {
                ev.prevent_default();
                let name = condition.get_untracked().trim().to_owned();
                if name.is_empty() {
                    return;
                }
                let r = rounds.get_untracked().trim().parse::<u8>().ok().filter(|r| *r > 0);
                condition.set(String::new());
                rounds.set(String::new());
                put(&|c: &mut Combatant| c.conditions.push(Condition { name: name.clone(), rounds: r }));
            };
            let list_id = format!("conditions-{cid}");
            let options = CONDITIONS
                .iter()
                .map(|k| view! { <option value=move || i18n.t(k)></option> })
                .collect_view();
            let field = move |f: fn(&Combatant) -> String| {
                move || combatant.with(|c| c.as_ref().map(f).unwrap_or_default())
            };
            let flag = move |f: fn(&Combatant) -> bool| {
                move || combatant.with(|c| c.as_ref().is_some_and(f))
            };
            let foe_score = combatant.with_untracked(|c| {
                c.as_ref()
                    .filter(|c| !matches!(c.source, Source::Character(_)))
                    .and_then(|c| c.bicorne.as_ref().map(|f| f.combat))
            });
            view! {
                {if bicorne {
                    view! {
                        <WoundControls campaign=t.campaign encounter=eid combatant=cid/>
                        {foe_score.map(|score| view! {
                            <details class="combatant-edit">
                                <summary>{move || i18n.t("bic-attack")}</summary>
                                <AttackForm campaign=t.campaign character=None attacker=Some(cid)
                                    score=score options=TestOptions::new() last=None/>
                            </details>
                        })}
                    }.into_any()
                } else {
                    view! {
                        <span class="hp-controls">
                            <input type="number" class="hp-amount" min="0" bind:value=amount
                                aria-label=move || i18n.t("combat-amount")/>
                            <button type="button" on:click=move |_| hit(1)>{move || i18n.t("combat-damage")}</button>
                            <button type="button" on:click=move |_| hit(-1)>{move || i18n.t("combat-heal")}</button>
                        </span>
                    }.into_any()
                }}
                <details class="combatant-edit">
                    <summary>{icons::pencil()}{move || i18n.t("combat-edit")}</summary>
                    <form class="toolbar" on:submit=add_condition>
                        <input type="text" maxlength="80" list=list_id.clone() bind:value=condition
                            placeholder=move || i18n.t("combat-condition") aria-label=move || i18n.t("combat-condition")/>
                        <datalist id=list_id>{options}</datalist>
                        <input type="number" class="hp-amount" min="1" max="255" bind:value=rounds
                            placeholder=move || i18n.t("combat-rounds") aria-label=move || i18n.t("combat-rounds")/>
                        <button type="submit">{move || i18n.t("combat-add-condition")}</button>
                    </form>
                    <div class="toolbar">
                        <label class="choice small">
                            <input type="checkbox" prop:checked=flag(|c| c.concentration)
                                on:change=move |ev| { let v = event_target_checked(&ev); put(&|c: &mut Combatant| c.concentration = v) }/>
                            {move || i18n.t("combat-concentration")}
                        </label>
                        <label class="choice small">
                            <input type="checkbox" prop:checked=flag(|c| c.hidden)
                                on:change=move |ev| { let v = event_target_checked(&ev); put(&|c: &mut Combatant| c.hidden = v) }/>
                            {move || i18n.t("combat-hide")}
                        </label>
                        <label class="filter"><span>{move || i18n.t("combat-max-hp")}</span>
                            <input type="number" class="hp-amount" min="1" prop:value=field(|c| c.hp.max.to_string())
                                on:change=move |ev| if let Some(v) = parse_num(&ev) { put(&|c: &mut Combatant| c.hp.max = v.max(1)) }/>
                        </label>
                        <label class="filter"><span>{move || i18n.t("combat-ac")}</span>
                            <input type="number" class="hp-amount" min="0" prop:value=field(|c| c.ac.map(|a| a.to_string()).unwrap_or_default())
                                on:change=move |ev| { let v = parse_num(&ev); put(&|c: &mut Combatant| c.ac = v) }/>
                        </label>
                        <button type="button" class="ghost"
                            on:click=move |_| t.send(EncounterOp::RemoveCombatant { id: eid, combatant: cid })>
                            {icons::trash()}{move || i18n.t("combat-remove")}
                        </button>
                    </div>
                </details>
            }
        })
    };

    view! {
        <li class="row combatant" class:current=current aria-current=move || current().then_some("true")>
            <span class="turn-mark" aria-hidden="true">{move || if current() { "▶" } else { "" }}</span>
            {initiative}
            <span class="grow combatant-name">
                {move || {
                    let c = combatant.get()?;
                    let name = c.name.clone();
                    Some(if t.is_dm.get() || t.own(ctx, &c) {
                        view! {
                            <button type="button" class="link-row" aria-pressed=move || (t.acting.get() == Some(cid)).to_string()
                                title=move || i18n.t("acting-open") on:click=move |_| t.acting.set(Some(cid))>
                                <strong>{name.clone()}</strong>
                            </button>
                        }.into_any()
                    } else {
                        view! { <strong>{name}</strong> }.into_any()
                    })
                }}
                {move || current().then(|| view! { <span class="muted small">" · "{move || i18n.t("combat-turn")}</span> })}
                {conditions}
            </span>
            {move || combatant.get().and_then(|c| c.ac).map(|ac| view! {
                <span class="stat inline"><span class="muted small">{move || i18n.t("combat-ac")}</span><strong>{ac}</strong></span>
            })}
            {hp}
            {dm_controls}
            {turn_use}
        </li>
    }
}

#[component]
fn AddCombatants(t: Tracker, combatants: Memo<Vec<Combatant>>) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let eid = t.encounter;
    let add = move |make: Vec<Box<dyn FnOnce(CombatantId) -> Combatant>>| {
        spawn_local_scoped(async move {
            let ids = fresh::<CombatantId>(make.len()).await;
            for (id, f) in ids.into_iter().zip(make) {
                t.send(EncounterOp::PutCombatant {
                    id: eid,
                    combatant: f(id),
                });
            }
        });
    };
    let blank =
        |id: CombatantId, name: String, source: Source, hp: HitPoints, ac: Option<i16>| Combatant {
            id,
            name,
            source,
            initiative: None,
            hp,
            ac,
            conditions: Vec::new(),
            concentration: false,
            hidden: false,
            health: None,
            speed: None,
            used: beholder_core::combat::TurnUse::default(),
            bicorne: None,
        };
    let bicorne = is_bicorne(ctx, t.campaign);

    let add_party = move |_| {
        let present: Vec<_> = combatants.with_untracked(|l| {
            l.iter()
                .filter_map(|c| match c.source {
                    Source::Character(ch) => Some(ch),
                    _ => None,
                })
                .collect()
        });
        let party: Vec<Box<dyn FnOnce(CombatantId) -> Combatant>> = ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == t.campaign)
                .map(|c| {
                    c.campaign
                        .characters
                        .iter()
                        .filter(|k| k.active && !present.contains(&k.id))
                        .map(|k| {
                            let (name, ch, hp, ac, speed) =
                                (k.name.clone(), k.id, k.hp, k.armor_class(), k.speed);
                            let foe = k.bicorne.as_deref().map(foe_from_sheet);
                            Box::new(move |id| match foe {
                                Some(f) => Combatant {
                                    bicorne: Some(Box::new(f)),
                                    ..blank(
                                        id,
                                        name,
                                        Source::Character(ch),
                                        HitPoints::default(),
                                        None,
                                    )
                                },
                                None => Combatant {
                                    speed: Some(speed),
                                    ..blank(id, name, Source::Character(ch), hp, Some(ac))
                                },
                            })
                                as Box<dyn FnOnce(CombatantId) -> Combatant>
                        })
                        .collect()
                })
                .unwrap_or_default()
        });
        add(party);
    };

    let text = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<Hit>::new());
    let search = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (sources, hidden) = ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == t.campaign)
                .map(|c| {
                    (
                        c.campaign.sources.clone(),
                        c.campaign.hidden.iter().map(|h| h.to_string()).collect(),
                    )
                })
                .unwrap_or_default()
        });
        let query = SearchQuery {
            text: text.get_untracked(),
            kind: Some(Kind::Monster),
            sources,
            hidden,
            ..SearchQuery::default()
        };
        spawn_local_scoped(async move {
            match ipc::call::<Vec<Hit>>("compendium_search", SearchArgs { query }).await {
                Ok(h) => {
                    hits.try_set(h.into_iter().take(20).collect());
                }
                Err(e) => ctx.notify(error_key(e)),
            }
        });
    };
    let add_monster = move |h: Hit| {
        let same = combatants.with_untracked(|l| {
            l.iter()
                .filter(|c| matches!(&c.source, Source::Monster { key, .. } if *key == h.key))
                .count()
        });
        let name = if same == 0 {
            h.name.clone()
        } else {
            format!("{} {}", h.name, same + 1)
        };
        spawn_local_scoped(async move {
            let stats = monster_stats(h.source.clone(), h.key.clone()).await;
            let max = stats.hp.unwrap_or(1).max(1);
            let source = Source::Monster {
                source: h.source,
                key: h.key,
            };
            let hp = HitPoints {
                current: max,
                max,
                temp: 0,
            };
            add(vec![Box::new(move |id| Combatant {
                speed: stats.speed,
                ..blank(id, name, source, hp, stats.ac)
            })]);
        });
    };
    let results = move || {
        hits.get()
            .into_iter()
            .map(|h| {
                let label = h.name.clone();
                let stored = StoredValue::new(h);
                view! {
                    <li class="row">
                        <span class="grow">{label}</span>
                        <button type="button" on:click=move |_| add_monster(stored.get_value())>
                            {icons::plus()}{move || i18n.t("combat-add-monster")}
                        </button>
                    </li>
                }
            })
            .collect_view()
    };

    let quick_name = RwSignal::new(String::new());
    let quick_hp = RwSignal::new(String::new());
    let quick_ac = RwSignal::new(String::new());
    let quick = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = quick_name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let max = quick_hp
            .get_untracked()
            .trim()
            .parse::<i16>()
            .unwrap_or(1)
            .max(1);
        let ac = quick_ac.get_untracked().trim().parse::<i16>().ok();
        quick_name.set(String::new());
        let hp = HitPoints {
            current: max,
            max,
            temp: 0,
        };
        add(vec![Box::new(move |id| {
            blank(id, name, Source::Custom, hp, ac)
        })]);
    };

    view! {
        <details class="add-combatants" open=move || combatants.with(Vec::is_empty)>
            <summary><h2>{move || i18n.t("combat-add")}</h2></summary>
            <div class="toolbar">
                <button type="button" on:click=add_party>{icons::users()}{move || i18n.t("combat-add-party")}</button>
            </div>
            {bicorne.then(|| view! {
                <QuickFoe on_add=Callback::new(move |(name, foe): (String, beholder_core::bicorne::Foe)| {
                    add(vec![Box::new(move |id| Combatant {
                        bicorne: Some(Box::new(foe)),
                        ..blank(id, name, Source::Custom, HitPoints::default(), None)
                    })]);
                })/>
            })}
            <form class="toolbar" on:submit=search hidden=bicorne>
                <input type="search" class="grow" bind:value=text
                    placeholder=move || i18n.t("combat-search-monsters") aria-label=move || i18n.t("combat-search-monsters")/>
                <button type="submit">{move || i18n.t("combat-search")}</button>
            </form>
            <ul class="list plain">{results}</ul>
            <form class="toolbar" on:submit=quick hidden=bicorne>
                <input type="text" class="grow" required maxlength="80" bind:value=quick_name
                    placeholder=move || i18n.t("combat-quick-name") aria-label=move || i18n.t("combat-quick-name")/>
                <input type="number" class="hp-amount" min="1" bind:value=quick_hp
                    placeholder=move || i18n.t("combat-hp") aria-label=move || i18n.t("combat-max-hp")/>
                <input type="number" class="hp-amount" min="0" bind:value=quick_ac
                    placeholder=move || i18n.t("combat-ac") aria-label=move || i18n.t("combat-ac")/>
                <button type="submit">{icons::plus()}{move || i18n.t("combat-quick-add")}</button>
            </form>
        </details>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Economy {
    Action,
    Bonus,
    Reaction,
}

impl Economy {
    pub fn of_casting_time(text: &str) -> Option<Self> {
        let t = text.to_lowercase();
        if t.contains("bonus") {
            Some(Self::Bonus)
        } else if t.contains("reaction") {
            Some(Self::Reaction)
        } else if t.contains("action") {
            Some(Self::Action)
        } else {
            None
        }
    }

    fn set(self, used: &mut TurnUse) {
        match self {
            Self::Action => used.action = true,
            Self::Bonus => used.bonus = true,
            Self::Reaction => used.reaction = true,
        }
    }
}

fn running(campaign: CampaignId) -> Option<Encounter> {
    use_app().view.with_untracked(|v| {
        v.campaigns
            .iter()
            .find(|c| c.campaign.id == campaign)?
            .campaign
            .encounters
            .iter()
            .find(|e| e.active)
            .cloned()
    })
}

pub(crate) fn target_names(campaign: CampaignId, targets: &[CombatantId]) -> String {
    if targets.is_empty() {
        return String::new();
    }
    running(campaign)
        .map(|e| {
            e.combatants
                .iter()
                .filter(|c| targets.contains(&c.id))
                .map(|c| c.name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

pub(crate) fn mark_combatant(campaign: CampaignId, combatant: CombatantId, which: Economy) {
    let Some(e) = running(campaign) else {
        return;
    };
    let Some(c) = e.combatants.iter().find(|c| c.id == combatant) else {
        return;
    };
    let mut used = c.used;
    which.set(&mut used);
    if used != c.used {
        send(
            campaign,
            EncounterOp::UseTurn {
                id: e.id,
                combatant,
                used,
            },
        );
    }
}

pub(crate) fn mark_character(campaign: CampaignId, ch: CharacterId, which: Economy) {
    let found = running(campaign).and_then(|e| {
        e.combatants
            .iter()
            .find(|c| c.source == Source::Character(ch))
            .map(|c| c.id)
    });
    if let Some(cid) = found {
        mark_combatant(campaign, cid, which);
    }
}

fn character_hp(ctx: AppCtx, campaign: CampaignId, ch: CharacterId) -> Option<HitPoints> {
    ctx.view.with(|v| {
        let c = v.campaigns.iter().find(|c| c.campaign.id == campaign)?;
        c.campaign
            .characters
            .iter()
            .find(|k| k.id == ch)
            .map(|k| k.hp)
            .or_else(|| c.campaign.party.iter().find(|k| k.id == ch).map(|k| k.hp))
    })
}

pub(crate) fn apply_amount(
    campaign: CampaignId,
    encounter: EncounterId,
    c: &Combatant,
    amount: i16,
) {
    let ctx = use_app();
    if let Source::Character(ch) = c.source
        && let Some(hp) = ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|x| x.campaign.id == campaign)?
                .campaign
                .characters
                .iter()
                .find(|k| k.id == ch)
                .map(|k| k.hp)
        })
    {
        crate::screens::sheet::send(
            campaign,
            CharacterOp::Change {
                id: ch,
                change: CharacterChange::Hp(hp.apply(amount)),
            },
        );
        return;
    }
    send(
        campaign,
        EncounterOp::Damage {
            id: encounter,
            combatant: c.id,
            amount,
        },
    );
}

#[component]
pub fn TargetPicker(campaign: CampaignId, targets: RwSignal<Vec<CombatantId>>) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let list = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .and_then(|c| c.campaign.encounters.iter().find(|e| e.active))
                .map(|e| {
                    e.combatants
                        .iter()
                        .map(|c| (c.id, c.name.clone()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
    });
    move || {
        let items = list.get();
        (!items.is_empty()).then(|| {
            let chips = items
                .into_iter()
                .map(|(id, name)| {
                    let on = move || targets.with(|t| t.contains(&id));
                    view! {
                        <button type="button" class="level-filter" class:active=on
                            aria-pressed=move || on().to_string()
                            on:click=move |_| targets.update(|t| {
                                if let Some(i) = t.iter().position(|x| *x == id) {
                                    t.remove(i);
                                } else if t.len() < beholder_core::dice::MAX_TARGETS {
                                    t.push(id);
                                }
                            })>
                            {move || if on() { "✓ " } else { "" }}{name.clone()}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="toolbar targets" role="group" aria-label=move || i18n.t("target-label")>
                    <span class="muted small">{move || i18n.t("target-label")}</span>
                    {chips}
                </div>
            }
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Factor {
    Normal,
    Half,
    Double,
}

#[component]
pub fn ApplyRoll(campaign: CampaignId, roll: beholder_core::dice::RollRecord) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let is_dm = Memo::new(move |_| {
        ctx.view.with(|v| {
            let me = v.user.as_ref()?.id;
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)?
                .campaign
                .role_of(me)
        }) == Some(Role::Dm)
    });
    let test = roll.expr.terms.iter().any(|t| t.sides == 20);
    let total = i16::try_from(roll.outcome.total.max(0)).unwrap_or(i16::MAX);
    let open = RwSignal::new(false);
    let applied = RwSignal::new(false);
    let chosen = RwSignal::new(
        roll.targets
            .iter()
            .map(|t| (*t, Factor::Normal))
            .collect::<Vec<_>>(),
    );
    let running_now = Memo::new(move |_| {
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .is_some_and(|c| c.campaign.encounters.iter().any(|e| e.active))
        })
    });
    let apply = move |sign: i16| {
        let Some(e) = running(campaign) else {
            return;
        };
        for (cid, factor) in chosen.get_untracked() {
            let amount = match factor {
                Factor::Normal => total,
                Factor::Half => total / 2,
                Factor::Double => total.saturating_mul(2),
            };
            if let Some(c) = e.combatants.iter().find(|c| c.id == cid) {
                apply_amount(campaign, e.id, c, amount.saturating_mul(sign));
            }
        }
        open.set(false);
        applied.set(true);
    };
    move || {
        if test || !is_dm.get() || !running_now.get() {
            return None;
        }
        if applied.get() {
            return Some(
                view! { <span class="muted small">{move || i18n.t("apply-done")}</span> }
                    .into_any(),
            );
        }
        if !open.get() {
            return Some(
                view! { <button type="button" on:click=move |_| open.set(true)>{move || i18n.t("apply-open")}</button> }
                    .into_any(),
            );
        }
        let rows = running(campaign)
            .map(|e| e.combatants)
            .unwrap_or_default()
            .into_iter()
            .map(|c| {
                let id = c.id;
                let current = move || chosen.with(|l| l.iter().find(|x| x.0 == id).map(|x| x.1));
                let set = move |f: Option<Factor>| {
                    chosen.update(|l| {
                        l.retain(|x| x.0 != id);
                        if let Some(f) = f {
                            l.push((id, f));
                        }
                    })
                };
                let factor = |f: Factor, key: &'static str| {
                    view! {
                        <button type="button" class="level-filter" class:active=move || current() == Some(f)
                            aria-pressed=move || (current() == Some(f)).to_string()
                            on:click=move |_| set(if current() == Some(f) { None } else { Some(f) })>
                            {move || i18n.t(key)}
                        </button>
                    }
                };
                view! {
                    <li class="toolbar">
                        <span class="grow">{move || if current().is_some() { "✓ " } else { "" }}{c.name.clone()}</span>
                        {factor(Factor::Normal, "apply-full")}
                        {factor(Factor::Half, "apply-half")}
                        {factor(Factor::Double, "apply-double")}
                    </li>
                }
            })
            .collect_view();
        Some(
            view! {
                <div class="apply-roll">
                    <ul class="list plain">{rows}</ul>
                    <div class="toolbar">
                        <button type="button" class="primary" on:click=move |_| apply(1)>
                            {move || i18n.tr("apply-damage", &[("n", total.into())])}
                        </button>
                        <button type="button" on:click=move |_| apply(-1)>
                            {move || i18n.tr("apply-heal", &[("n", total.into())])}
                        </button>
                        <button type="button" class="ghost" on:click=move |_| open.set(false)>{move || i18n.t("cancel")}</button>
                    </div>
                </div>
            }
            .into_any(),
        )
    }
}
