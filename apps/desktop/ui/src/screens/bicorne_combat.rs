use beholder_core::bicorne::{Attack, BicorneSheet, Foe, capacity};
use beholder_core::combat::{Combatant, EncounterOp, Source};
use beholder_core::compendium::{Facets, GameSystem, Hit, Kind, SearchQuery};
use beholder_core::dice::{DiceOp, Visibility};
use beholder_core::{CampaignId, CharacterId, CombatantId, CommandId, EncounterId};
use leptos::prelude::*;
use leptos::task::spawn_local_scoped;

use crate::app::{AppCtx, use_app};
use crate::i18n::use_i18n;
use crate::ipc;
use crate::screens::bicorne_roll::{TestOptions, send_dice};

#[derive(serde::Serialize)]
struct SearchArgs {
    query: SearchQuery,
}

pub fn is_bicorne(ctx: AppCtx, campaign: CampaignId) -> bool {
    ctx.view.with_untracked(|v| {
        v.campaigns
            .iter()
            .find(|c| c.campaign.id == campaign)
            .is_some_and(|c| c.campaign.system == GameSystem::Bicorne)
    })
}

pub fn foe_from_sheet(s: &BicorneSheet) -> Foe {
    Foe {
        combat: s.skills[0],
        reflexes: s.attributes[0],
        defense: s.attributes[1],
        observation: s.skills[5],
        wounds: Vec::new(),
        out: s.out,
    }
}

pub fn wound_state(ctx: AppCtx, campaign: CampaignId, c: &Combatant) -> Option<(u16, u16, bool)> {
    match c.source {
        Source::Character(ch) => ctx.view.with(|v| {
            let sheet = v
                .campaigns
                .iter()
                .find(|x| x.campaign.id == campaign)?
                .campaign
                .character(ch)?
                .bicorne
                .clone()?;
            let (free, total) = capacity(&sheet.wounds);
            Some((free, total, sheet.out))
        }),
        _ => c.bicorne.as_ref().map(|f| {
            let (free, total) = capacity(&f.wounds);
            (free, total, f.out)
        }),
    }
}

#[component]
pub fn WoundCell(campaign: CampaignId, combatant: Combatant) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let state = wound_state(ctx, campaign, &combatant);
    state.map(|(free, total, out)| {
        view! {
            <span class="hp-cell">
                <span class="muted small">{move || i18n.t("bic-wounds")}</span>" "
                <strong>{format!("{free}/{total}")}</strong>
                {out.then(|| view! { <span class="small">" · "{move || i18n.t("bic-out")}</span> })}
            </span>
        }
    })
}

#[component]
pub fn WoundControls(
    campaign: CampaignId,
    encounter: EncounterId,
    combatant: CombatantId,
    #[prop(optional)] preset: Option<u8>,
) -> impl IntoView {
    let i18n = use_i18n();
    let damage = RwSignal::new(preset.map(|d| d.to_string()).unwrap_or_default());
    let light = RwSignal::new(0u8);
    let serious = RwSignal::new(0u8);
    let apply = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Ok(d) = damage.get_untracked().trim().parse::<u8>() else {
            return;
        };
        damage.set(String::new());
        crate::screens::combat::send(
            campaign,
            EncounterOp::Wound {
                id: encounter,
                combatant,
                damage: d,
                light: light.get_untracked(),
                serious: serious.get_untracked(),
            },
        );
        light.set(0);
        serious.set(0);
    };
    let count = move |sig: RwSignal<u8>, key: &'static str| {
        view! {
            <label class="filter">
                <span>{move || i18n.t(key)}</span>
                <select prop:value=move || sig.get().to_string()
                    on:change=move |ev| sig.set(event_target_value(&ev).parse().unwrap_or(0))>
                    {(0..=3u8).map(|n| view! { <option value=n.to_string()>{n.to_string()}</option> }).collect_view()}
                </select>
            </label>
        }
    };
    view! {
        <form class="hp-controls" on:submit=apply>
            <input type="number" class="hp-amount" min="0" max="60" bind:value=damage
                aria-label=move || i18n.t("bic-damage")/>
            {count(light, "bic-absorb-light")}
            {count(serious, "bic-absorb-serious")}
            <button type="submit">{move || i18n.t("bic-apply-damage")}</button>
        </form>
    }
}

#[component]
pub fn QuickFoe(on_add: Callback<(String, Foe)>) -> impl IntoView {
    let i18n = use_i18n();
    let name = RwSignal::new(String::new());
    let stats = RwSignal::new([4u8, 6, 8, 3, 3, 1, 1]);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let n = name.get_untracked().trim().to_owned();
        if n.is_empty() {
            return;
        }
        let [
            combat,
            reflexes,
            defense,
            observation,
            scratches,
            light,
            serious,
        ] = stats.get_untracked();
        name.set(String::new());
        on_add.run((
            n,
            Foe {
                combat,
                reflexes,
                defense,
                observation,
                wounds: Foe::track(scratches, light, serious),
                out: false,
            },
        ));
    };
    let field = move |i: usize, key: &'static str, max: u8| {
        view! {
            <label class="filter">
                <span>{move || i18n.t(key)}</span>
                <input type="number" class="hp-amount" min="0" max=max.to_string()
                    prop:value=move || stats.with(|s| s[i].to_string())
                    on:change=move |ev| {
                        let v = event_target_value(&ev).parse::<u8>().unwrap_or(0).min(max);
                        stats.update(|s| s[i] = v);
                    }/>
            </label>
        }
    };
    view! {
        <form class="sheet-section" on:submit=submit>
            <input type="text" required maxlength="80" bind:value=name
                placeholder=move || i18n.t("combat-quick-name") aria-label=move || i18n.t("combat-quick-name")/>
            <div class="filters">
                {field(0, "bic-skill-combat", 20)}
                {field(1, "bic-attr-reflexes", 40)}
                {field(2, "bic-attr-defense", 40)}
                {field(3, "bic-skill-observation", 20)}
                {field(4, "bic-wound-scratch", 20)}
                {field(5, "bic-wound-light", 10)}
                {field(6, "bic-wound-serious", 10)}
            </div>
            <div class="toolbar">
                <button type="submit">{move || i18n.t("combat-quick-add")}</button>
            </div>
        </form>
    }
}

#[component]
pub fn AttackForm(
    campaign: CampaignId,
    character: Option<CharacterId>,
    attacker: Option<CombatantId>,
    score: u8,
    options: TestOptions,
    last: Option<RwSignal<Option<CommandId>>>,
) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let encounter = Memo::new(move |_| {
        ctx.view.with(|v| {
            let e = v
                .campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)?
                .campaign
                .encounters
                .iter()
                .find(|e| e.active)?;
            let targets: Vec<(CombatantId, String)> = e
                .combatants
                .iter()
                .filter(|c| Some(c.id) != attacker)
                .filter(|c| character.is_none_or(|ch| c.source != Source::Character(ch)))
                .map(|c| (c.id, c.name.clone()))
                .collect();
            Some((e.id, targets))
        })
    });
    let target = RwSignal::new(None::<CombatantId>);
    let reflexes = RwSignal::new(false);
    let steps = RwSignal::new(0u8);
    let weapon = RwSignal::new([1u8, 2, 3]);
    let weapons = RwSignal::new(Vec::<(String, [u8; 3])>::new());
    Effect::new(move |_| {
        let (sources, hidden) = ctx.view.with_untracked(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .map(|c| {
                    (
                        c.campaign.sources.clone(),
                        c.campaign.hidden.iter().map(|h| h.to_string()).collect(),
                    )
                })
                .unwrap_or_default()
        });
        let query = SearchQuery {
            kind: Some(Kind::BicorneWeapon),
            system: Some(GameSystem::Bicorne),
            sources,
            hidden,
            ..SearchQuery::default()
        };
        spawn_local_scoped(async move {
            if let Ok(hits) = ipc::call::<Vec<Hit>>("compendium_search", SearchArgs { query }).await
            {
                let list = hits
                    .into_iter()
                    .filter_map(|h| match h.facets {
                        Facets::BicorneWeapon {
                            odd, even, triumph, ..
                        } => Some((h.name, [odd, even, triumph])),
                        _ => None,
                    })
                    .collect();
                weapons.try_set(list);
            }
        });
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (Some((eid, targets)), Some(t)) = (encounter.get_untracked(), target.get_untracked())
        else {
            return;
        };
        let name = targets
            .iter()
            .find(|(id, _)| *id == t)
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let op = DiceOp::Bicorne {
            dice: options.dice.get_untracked(),
            score: i16::from(score),
            difficulty: None,
            context: format!("{} → {name}", i18n.t("bic-skill-combat"))
                .chars()
                .take(120)
                .collect(),
            character,
            physical: true,
            visibility: if options.to_dm.get_untracked() {
                Visibility::ToDm
            } else {
                Visibility::Public
            },
            attack: Some(Attack {
                encounter: eid,
                target: t,
                reflexes: reflexes.get_untracked(),
                steps: steps.get_untracked(),
                weapon: weapon.get_untracked(),
            }),
        };
        send_dice(campaign, op, last);
    };
    let damage_input = move |i: usize, key: &'static str| {
        view! {
            <label class="filter">
                <span>{move || i18n.t(key)}</span>
                <input type="number" class="hp-amount" min="0" max="30"
                    prop:value=move || weapon.with(|w| w[i].to_string())
                    on:change=move |ev| {
                        let v = event_target_value(&ev).parse::<u8>().unwrap_or(0).min(30);
                        weapon.update(|w| w[i] = v);
                    }/>
            </label>
        }
    };
    move || match encounter.get() {
        None => view! { <p class="muted small">{move || i18n.t("bic-no-fight")}</p> }.into_any(),
        Some((_, targets)) => {
            let options_view = targets
                .into_iter()
                .map(|(id, name)| view! { <option value=id.to_string()>{name}</option> })
                .collect_view();
            view! {
                <form class="sheet-section" on:submit=submit>
                    <div class="filters">
                        <label class="filter">
                            <span>{move || i18n.t("bic-target")}</span>
                            <select required prop:value=move || target.get().map(|t| t.to_string()).unwrap_or_default()
                                on:change=move |ev| target.set(event_target_value(&ev).parse().ok().map(CombatantId))>
                                <option value="">"—"</option>
                                {options_view}
                            </select>
                        </label>
                        <label class="filter">
                            <span>{move || i18n.t("bic-against-label")}</span>
                            <select prop:value=move || reflexes.get().to_string()
                                on:change=move |ev| reflexes.set(event_target_value(&ev) == "true")>
                                <option value="false">{move || i18n.t("bic-against-defense")}</option>
                                <option value="true">{move || i18n.t("bic-against-reflexes")}</option>
                            </select>
                        </label>
                        <label class="filter">
                            <span>{move || i18n.t("bic-steps")}</span>
                            <select prop:value=move || steps.get().to_string()
                                on:change=move |ev| steps.set(event_target_value(&ev).parse().unwrap_or(0))>
                                {(0..=6u8).map(|n| view! { <option value=n.to_string()>{format!("+{}", 3 * n)}</option> }).collect_view()}
                            </select>
                        </label>
                        <label class="filter">
                            <span>{move || i18n.t("bic-weapon")}</span>
                            <select on:change=move |ev| {
                                let i: Option<usize> = event_target_value(&ev).parse().ok();
                                if let Some(w) = i.and_then(|i| weapons.with(|l| l.get(i).map(|x| x.1))) {
                                    weapon.set(w);
                                }
                            }>
                                <option value="">{move || i18n.t("bic-weapon-custom")}</option>
                                {move || weapons.get().into_iter().enumerate().map(|(i, (n, w))| view! {
                                    <option value=i.to_string()>{format!("{n} ({}/{}/{})", w[0], w[1], w[2])}</option>
                                }).collect_view()}
                            </select>
                        </label>
                        {damage_input(0, "lib-odd")}
                        {damage_input(1, "lib-even")}
                        {damage_input(2, "lib-triumph")}
                    </div>
                    <div class="toolbar">
                        <button type="submit" class="primary">{move || i18n.t("bic-attack")}</button>
                    </div>
                </form>
            }
            .into_any()
        }
    }
}
