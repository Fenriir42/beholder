use beholder_core::bicorne::{Adjust, BicorneRoll, BicorneSheet, Cause, Step, Verdict};
use beholder_core::dice::{DiceOp, RollRecord, Visibility};
use beholder_core::{CampaignId, CharacterId, CommandId, Role};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::{error_key, use_app};
use crate::i18n::{I18n, use_i18n};
use crate::ipc;
use crate::screens::bicorne_combat::WoundControls;

#[derive(serde::Serialize)]
struct RollArgs {
    campaign_id: String,
    op: DiceOp,
}

const DIFFICULTIES: [u8; 6] = [9, 12, 15, 18, 21, 24];

pub fn send_dice(campaign: CampaignId, op: DiceOp, on_id: Option<RwSignal<Option<CommandId>>>) {
    let ctx = use_app();
    spawn_local(async move {
        let args = RollArgs {
            campaign_id: campaign.to_string(),
            op,
        };
        match ipc::call::<String>("roll_dice", args).await {
            Ok(id) => {
                if let (Some(sig), Ok(u)) = (on_id, id.parse()) {
                    sig.try_set(Some(CommandId(u)));
                }
            }
            Err(e) => ctx.notify(error_key(e)),
        }
    });
}

#[derive(Clone, Copy)]
pub struct TestOptions {
    pub dice: RwSignal<u8>,
    pub difficulty: RwSignal<Option<u8>>,
    pub physical: RwSignal<bool>,
    pub to_dm: RwSignal<bool>,
}

impl TestOptions {
    pub fn new() -> Self {
        Self {
            dice: RwSignal::new(3),
            difficulty: RwSignal::new(Some(15)),
            physical: RwSignal::new(false),
            to_dm: RwSignal::new(false),
        }
    }

    pub fn op(&self, score: i16, context: String, character: Option<CharacterId>) -> DiceOp {
        DiceOp::Bicorne {
            dice: self.dice.get_untracked(),
            score,
            difficulty: self.difficulty.get_untracked(),
            context,
            character,
            physical: self.physical.get_untracked(),
            visibility: if self.to_dm.get_untracked() {
                Visibility::ToDm
            } else {
                Visibility::Public
            },
            attack: None,
        }
    }
}

#[component]
pub fn TestOptionsBar(options: TestOptions) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        <div class="filters">
            <label class="filter">
                <span>{move || i18n.t("bic-test-dice")}</span>
                <select prop:value=move || options.dice.get().to_string()
                    on:change=move |ev| {
                        if let Ok(n) = event_target_value(&ev).parse() {
                            options.dice.set(n);
                        }
                    }>
                    {(2..=6u8).map(|n| view! { <option value=n.to_string()>{n.to_string()}</option> }).collect_view()}
                </select>
            </label>
            <label class="filter">
                <span>{move || i18n.t("bic-test-difficulty")}</span>
                <select prop:value=move || options.difficulty.get().map(|d| d.to_string()).unwrap_or_default()
                    on:change=move |ev| options.difficulty.set(event_target_value(&ev).parse().ok())>
                    <option value="">{move || i18n.t("bic-difficulty-none")}</option>
                    {DIFFICULTIES.map(|d| view! { <option value=d.to_string()>{d.to_string()}</option> }).into_iter().collect_view()}
                </select>
            </label>
            <label class="choice small">
                <input type="checkbox" prop:checked=move || options.physical.get()
                    on:change=move |ev| options.physical.set(event_target_checked(&ev))/>
                {move || i18n.t("bic-test-physical")}
            </label>
            <label class="choice small">
                <input type="checkbox" prop:checked=move || options.to_dm.get()
                    on:change=move |ev| options.to_dm.set(event_target_checked(&ev))/>
                {move || i18n.t("dice-to-dm-toggle")}
            </label>
        </div>
    }
}

fn verdict_key(v: Verdict) -> &'static str {
    match v {
        Verdict::Berezina => "bic-verdict-berezina",
        Verdict::Failure => "bic-verdict-failure",
        Verdict::Success => "bic-verdict-success",
        Verdict::Triomphe => "bic-verdict-triomphe",
    }
}

fn cause_text(i18n: I18n, c: &Cause) -> String {
    match c {
        Cause::Trait(n) => i18n.tr("bic-cause-trait", &[("name", n.clone().into())]),
        Cause::Specialisation(n) => i18n.tr("bic-cause-spec", &[("name", n.clone().into())]),
        Cause::NegativeTrait(n) => i18n.tr("bic-cause-negative", &[("name", n.clone().into())]),
        Cause::Filouterie => i18n.t("bic-filouterie"),
    }
}

fn step_text(i18n: I18n, campaign: CampaignId, s: &Step) -> String {
    let who = crate::screens::dice_view::member_name(campaign, s.by);
    let n = |d: u8| u32::from(d) + 1;
    let line = match &s.adjust {
        Adjust::Reroll { die, cause } => i18n.tr(
            "bic-step-reroll",
            &[
                ("die", n(*die).into()),
                ("cause", cause_text(i18n, cause).into()),
            ],
        ),
        Adjust::Turn { die, to, cause } => i18n.tr(
            "bic-step-turn",
            &[
                ("die", n(*die).into()),
                ("to", (*to).into()),
                ("cause", cause_text(i18n, cause).into()),
            ],
        ),
        Adjust::Cancel { die } => i18n.tr("bic-step-cancel", &[("die", n(*die).into())]),
        Adjust::RerollAll => i18n.t("bic-step-all"),
        Adjust::Push { die, to } => i18n.tr(
            "bic-step-push",
            &[("die", n(*die).into()), ("to", (*to).into())],
        ),
        Adjust::Assume => i18n.t("bic-step-assume"),
    };
    let faces: Vec<String> = s.faces.iter().map(u8::to_string).collect();
    format!("{who} · {line} → {}", faces.join(" "))
}

fn adjacent(face: u8) -> Vec<u8> {
    (1..=6).filter(|t| *t != face && *t != 7 - face).collect()
}

fn used(b: &BicorneRoll, cause: &Cause) -> bool {
    b.steps.iter().any(|s| match &s.adjust {
        Adjust::Reroll { cause: c, .. } | Adjust::Turn { cause: c, .. } => c == cause,
        _ => false,
    })
}

#[component]
pub fn BicorneRollCard(campaign: CampaignId, roll: RollRecord) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let Some(b) = roll.bicorne.clone() else {
        return ().into_any();
    };
    let id = roll.id;
    let (me, is_dm, sheet, pool) = ctx.view.with_untracked(|v| {
        let me = v.user.as_ref().map(|u| u.id);
        let c = v.campaigns.iter().find(|c| c.campaign.id == campaign);
        let is_dm = c.and_then(|c| me.and_then(|m| c.campaign.role_of(m))) == Some(Role::Dm);
        let sheet: Option<BicorneSheet> = c.and_then(|c| {
            b.character
                .and_then(|ch| c.campaign.character(ch))
                .and_then(|ch| ch.bicorne.as_deref().cloned())
        });
        (me, is_dm, sheet, c.map_or(0, |c| c.campaign.gm_pool))
    });
    let mine = me == Some(roll.roller) || is_dm;
    let selected = RwSignal::new(None::<u8>);
    let adjust = move |a: Adjust| {
        selected.set(None);
        send_dice(
            campaign,
            DiceOp::BicorneAdjust {
                roll: id,
                adjust: a,
            },
            None,
        );
    };
    let dice = b
        .dice
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let i = i as u8;
            let (face, cancelled) = (d.face, d.cancelled);
            let label = move || {
                i18n.tr(
                    if cancelled { "bic-die-cancelled" } else { "bic-die" },
                    &[("n", (u32::from(i) + 1).into()), ("face", face.into())],
                )
            };
            view! {
                <button type="button" class="pip" class:used=cancelled disabled=cancelled || !mine
                    aria-pressed=move || (selected.get() == Some(i)).to_string()
                    aria-label=label
                    on:click=move |_| selected.update(|s| *s = if *s == Some(i) { None } else { Some(i) })>
                    {move || if selected.get() == Some(i) { format!("[{face}]") } else if cancelled { format!("({face})") } else { face.to_string() }}
                </button>
            }
        })
        .collect_view();
    let verdict = b.verdict();
    let summary = {
        let total = b.total();
        let against = b
            .difficulty
            .map(|d| i18n.tr("bic-against", &[("difficulty", d.into())]))
            .unwrap_or_default();
        format!("{total}{against}")
    };
    let wound = b
        .wound_face
        .map(|f| i18n.tr("bic-wound-die", &[("face", f.into())]));
    let steps = b
        .steps
        .iter()
        .map(|s| view! { <li class="small">{step_text(i18n, campaign, s)}</li> })
        .collect_view();

    let faces: Vec<u8> = b.dice.iter().map(|d| d.face).collect();
    let b_store = StoredValue::new(b.clone());
    let sheet = StoredValue::new(sheet);
    let die_actions = move || {
        let i = selected.get()?;
        let face = *faces.get(usize::from(i))?;
        let b = b_store.get_value();
        let sheet = sheet.get_value();
        let traits: Vec<String> = sheet
            .iter()
            .flat_map(|s| s.traits.iter())
            .filter(|t| !t.negative && !used(&b, &Cause::Trait(t.name.clone())))
            .map(|t| t.name.clone())
            .collect();
        let negatives: Vec<String> = sheet
            .iter()
            .flat_map(|s| s.traits.iter())
            .filter(|t| t.negative && !used(&b, &Cause::NegativeTrait(t.name.clone())))
            .map(|t| t.name.clone())
            .collect();
        let specs: Vec<String> = sheet
            .iter()
            .flat_map(|s| s.specialisations.iter())
            .filter(|sp| !used(&b, &Cause::Specialisation(sp.name.clone())))
            .map(|sp| sp.name.clone())
            .collect();
        let filou = sheet.as_ref().map_or(0, |s| s.filouterie);
        let turns = adjacent(face);
        let trait_buttons = traits
            .into_iter()
            .map(|t| {
                let label = i18n.tr("bic-reroll-trait", &[("name", t.clone().into())]);
                view! {
                    <button type="button" on:click=move |_| adjust(Adjust::Reroll { die: i, cause: Cause::Trait(t.clone()) })>
                        {label}
                    </button>
                }
            })
            .collect_view();
        let spec_buttons = specs
            .into_iter()
            .flat_map(|sp| turns.clone().into_iter().map(move |to| (sp.clone(), to)))
            .map(|(sp, to)| {
                let label = i18n.tr("bic-turn-spec", &[("name", sp.clone().into()), ("to", to.into())]);
                view! {
                    <button type="button" on:click=move |_| adjust(Adjust::Turn { die: i, to, cause: Cause::Specialisation(sp.clone()) })>
                        {label}
                    </button>
                }
            })
            .collect_view();
        let filou_buttons = (filou > 0).then(|| {
            let turn_buttons = turns
                .iter()
                .map(|&to| {
                    view! {
                        <button type="button" on:click=move |_| adjust(Adjust::Turn { die: i, to, cause: Cause::Filouterie })>
                            {move || i18n.tr("bic-filou-turn", &[("to", to.into())])}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <button type="button" on:click=move |_| adjust(Adjust::Reroll { die: i, cause: Cause::Filouterie })>
                    {move || i18n.t("bic-filou-reroll")}
                </button>
                <button type="button" on:click=move |_| adjust(Adjust::Cancel { die: i })>
                    {move || i18n.t("bic-filou-cancel")}
                </button>
                {turn_buttons}
            }
        });
        let gm_buttons = is_dm.then(|| {
            let forced = negatives
                .into_iter()
                .map(|t| {
                    let label = i18n.tr("bic-gm-force", &[("name", t.clone().into())]);
                    view! {
                        <button type="button" on:click=move |_| adjust(Adjust::Reroll { die: i, cause: Cause::NegativeTrait(t.clone()) })>
                            {label}
                        </button>
                    }
                })
                .collect_view();
            let pushes = (1..=6u8)
                .filter(|to| *to != face && u16::from(to.abs_diff(face)) <= pool)
                .map(|to| {
                    let cost = to.abs_diff(face);
                    view! {
                        <button type="button" on:click=move |_| adjust(Adjust::Push { die: i, to })>
                            {move || i18n.tr("bic-gm-push", &[("to", to.into()), ("cost", cost.into())])}
                        </button>
                    }
                })
                .collect_view();
            view! { {forced}{pushes} }
        });
        Some(view! {
            <div class="chips">
                {trait_buttons}
                {spec_buttons}
                {filou_buttons}
                {gm_buttons}
            </div>
        })
    };
    let can_reroll_all = mine && sheet.with_value(|s| s.as_ref().is_some_and(|s| s.filouterie > 0));
    let can_assume =
        mine && verdict == Some(Verdict::Berezina) && !b.assumed && b.character.is_some();
    let hit = b.attack.zip(b.damage()).map(|(a, damage)| {
        let target = ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .and_then(|c| c.campaign.encounters.iter().find(|e| e.id == a.encounter))
                .and_then(|e| e.combatants.iter().find(|c| c.id == a.target))
                .map(|c| c.name.clone())
                .unwrap_or_default()
        });
        view! {
            <div class="toolbar">
                <strong>{move || i18n.tr("bic-hit", &[("damage", damage.into()), ("target", target.clone().into())])}</strong>
                {is_dm.then(|| view! {
                    <WoundControls campaign=campaign encounter=a.encounter combatant=a.target preset=damage/>
                })}
            </div>
        }
    });
    view! {
        <div class="bicorne-roll">
            <div class="slot-row">
                {dice}
                {wound.map(|w| view! { <span class="small muted">{w}</span> })}
                <strong class="roll-total">{summary}</strong>
                {verdict.map(|v| view! { <strong>{move || i18n.t(verdict_key(v))}</strong> })}
            </div>
            {move || (mine && selected.get().is_none()).then(|| view! {
                <p class="muted small">{move || i18n.t("bic-pick-die")}</p>
            })}
            {die_actions}
            <div class="chips">
                {can_reroll_all.then(|| view! {
                    <button type="button" on:click=move |_| adjust(Adjust::RerollAll)>{move || i18n.t("bic-filou-all")}</button>
                })}
                {can_assume.then(|| view! {
                    <button type="button" on:click=move |_| adjust(Adjust::Assume)>{move || i18n.t("bic-assume")}</button>
                })}
            </div>
            {hit}
            <ul class="plain-list">{steps}</ul>
        </div>
    }
    .into_any()
}

#[component]
pub fn NpcTest(campaign: CampaignId) -> impl IntoView {
    let i18n = use_i18n();
    let options = TestOptions::new();
    let score = RwSignal::new(0i16);
    let context = RwSignal::new(String::new());
    let pool = Memo::new(move |_| {
        use_app().view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .map_or(0, |c| c.campaign.gm_pool)
        })
    });
    view! {
        <fieldset class="sheet-section">
            <legend>{move || i18n.t("bic-npc-test")}</legend>
            <p class="muted small">{move || i18n.tr("bic-pool", &[("pool", pool.get().into())])}</p>
            <div class="filters">
                <label class="filter">
                    <span>{move || i18n.t("dice-context")}</span>
                    <input type="text" maxlength="120" bind:value=context/>
                </label>
                <label class="filter">
                    <span>{move || i18n.t("bic-score")}</span>
                    <input type="number" min="-20" max="60" prop:value=move || score.get().to_string()
                        on:change=move |ev| score.set(event_target_value(&ev).parse().unwrap_or(0))/>
                </label>
            </div>
            <TestOptionsBar options=options/>
            <div class="toolbar">
                <button type="button" class="primary"
                    on:click=move |_| send_dice(campaign, options.op(score.get_untracked(), context.get_untracked(), None), None)>
                    {move || i18n.t("bic-roll")}
                </button>
            </div>
        </fieldset>
    }
}
