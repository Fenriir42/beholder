use beholder_core::bicorne::{Attribute, BicorneSheet, BicorneSkill, Specialisation, Trait};
use beholder_core::character::{Character, ClassLevel, HitPoints, Link};
use beholder_core::compendium::{GameSystem, Hit, Kind, RulesVersion, SearchQuery};
use beholder_core::creation::{
    BackgroundHints, POINT_BUY_BUDGET, STANDARD_ARRAY, background_hints, class_saves, class_skills,
    level_one_hp, point_buy_spent, species_speed,
};
use beholder_core::rules::{Ability, Caster, Proficiency, Skill, class_defaults, modifier};
use beholder_core::{CampaignId, CharacterId, UserId};
use beholder_ipc::EntryView;
use leptos::prelude::*;
use leptos::task::spawn_local_scoped;

use crate::app::{error_key, use_app};
use crate::i18n::use_i18n;
use crate::ipc;
use crate::screens::bicorne_sheet::{
    LibraryPicks, attribute_key, bicorne_skill_key, specialisation_of, trait_of,
};
use crate::screens::compendium::rules_label;
use crate::screens::entry_editor::RULES;
use crate::screens::sheet::{ABILITY_KEYS, signed, skill_key};

#[derive(serde::Serialize)]
struct SearchArgs {
    query: SearchQuery,
}

#[derive(serde::Serialize)]
struct EntryArgs {
    source: String,
    key: String,
    sources: Vec<String>,
}

#[derive(serde::Serialize)]
struct CreateArgs {
    campaign_id: String,
    character: Character,
}

fn sources_of(campaign: CampaignId) -> (Vec<String>, Vec<String>) {
    use_app().view.with_untracked(|v| {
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
    })
}

async fn entry_text(campaign: CampaignId, hit: &Hit) -> String {
    let (sources, _) = sources_of(campaign);
    let args = EntryArgs {
        source: hit.source.clone(),
        key: hit.key.clone(),
        sources,
    };
    ipc::call::<Option<EntryView>>("compendium_entry", args)
        .await
        .ok()
        .flatten()
        .map(|e| e.entry.text)
        .unwrap_or_default()
}

fn link(h: &Hit) -> Link {
    Link {
        name: h.name.clone(),
        source: Some(h.source.clone()),
        key: Some(h.key.clone()),
    }
}

fn submit(campaign: CampaignId, character: Character, on_done: Callback<Option<CharacterId>>) {
    let ctx = use_app();
    spawn_local_scoped(async move {
        let args = CreateArgs {
            campaign_id: campaign.to_string(),
            character,
        };
        match ipc::call::<String>("character_create_full", args).await {
            Ok(id) => on_done.run(id.parse().ok().map(CharacterId)),
            Err(e) => ctx.notify(error_key(e)),
        }
    });
}

fn blank(name: String, rules: RulesVersion) -> Character {
    Character::new(
        CharacterId::from_bytes([0; 16]),
        UserId::from_bytes([0; 16]),
        name.trim().to_owned(),
        rules,
    )
}

#[component]
pub fn CharacterCreator(
    campaign: CampaignId,
    system: GameSystem,
    on_done: Callback<Option<CharacterId>>,
) -> impl IntoView {
    match system {
        GameSystem::Dnd5e => view! { <DndCreator campaign=campaign on_done=on_done/> }.into_any(),
        GameSystem::Bicorne => {
            view! { <BicorneCreator campaign=campaign on_done=on_done/> }.into_any()
        }
    }
}

#[component]
fn Picker(
    campaign: CampaignId,
    kind: Kind,
    picked: Signal<Option<Hit>>,
    on_pick: Callback<Hit>,
) -> impl IntoView {
    let i18n = use_i18n();
    let text = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<Hit>::new());
    Effect::new(move |_| {
        let (sources, hidden) = sources_of(campaign);
        let query = SearchQuery {
            text: text.get(),
            kind: Some(kind),
            sources,
            hidden,
            system: Some(GameSystem::Dnd5e),
            ..SearchQuery::default()
        };
        spawn_local_scoped(async move {
            if let Ok(h) = ipc::call::<Vec<Hit>>("compendium_search", SearchArgs { query }).await {
                hits.try_set(h.into_iter().take(40).collect());
            }
        });
    });
    view! {
        <input type="search" bind:value=text placeholder=move || i18n.t("cmp-search")
            aria-label=move || i18n.t("cmp-search")/>
        <div class="chips">
            {move || hits.get().into_iter().map(|h| {
                let chosen = picked.with(|p| p.as_ref().is_some_and(|p| p.key == h.key && p.source == h.source));
                let label = h.name.clone();
                let stored = StoredValue::new(h);
                view! {
                    <button type="button" class="level-filter" class:active=chosen aria-pressed=chosen.to_string()
                        on:click=move |_| on_pick.run(stored.get_value())>
                        {if chosen { format!("✓ {label}") } else { label }}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Standard,
    PointBuy,
    Typed,
}

const DND_STEPS: [&str; 7] = [
    "create-step-basics",
    "kind-species",
    "kind-class",
    "kind-background",
    "sheet-abilities",
    "sheet-skills",
    "create-step-review",
];

#[component]
fn Steps(steps: &'static [&'static str], step: RwSignal<usize>) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        <ol class="chips create-steps" aria-label=move || i18n.t("create-steps")>
            {steps.iter().enumerate().map(|(i, k)| view! {
                <li>
                    <button type="button" class="level-filter" class:active=move || step.get() == i
                        aria-current=move || (step.get() == i).then_some("step")
                        on:click=move |_| step.set(i)>
                        {move || format!("{}. {}", i + 1, i18n.t(k))}
                    </button>
                </li>
            }).collect_view()}
        </ol>
    }
}

#[component]
fn DndCreator(campaign: CampaignId, on_done: Callback<Option<CharacterId>>) -> impl IntoView {
    let i18n = use_i18n();
    let step = RwSignal::new(0usize);
    let name = RwSignal::new(String::new());
    let rules = RwSignal::new(RulesVersion::R2024);
    let species = RwSignal::new(None::<Hit>);
    let speed = RwSignal::new(30u16);
    let class = RwSignal::new(None::<Hit>);
    let background = RwSignal::new(None::<Hit>);
    let hints = RwSignal::new(BackgroundHints::default());
    let method = RwSignal::new(Method::Standard);
    let base = RwSignal::new(STANDARD_ARRAY);
    let triple = RwSignal::new(false);
    let plus2 = RwSignal::new(None::<Ability>);
    let plus1 = RwSignal::new(None::<Ability>);
    let skills = RwSignal::new(Vec::<Skill>::new());

    let pick_species = Callback::new(move |h: Hit| {
        species.set(Some(h.clone()));
        spawn_local_scoped(async move {
            let text = entry_text(campaign, &h).await;
            speed.try_set(species_speed(&text).unwrap_or(30));
        });
    });
    let pick_class = Callback::new(move |h: Hit| {
        class.set(Some(h));
        skills.set(Vec::new());
    });
    let pick_background = Callback::new(move |h: Hit| {
        background.set(Some(h.clone()));
        spawn_local_scoped(async move {
            let text = entry_text(campaign, &h).await;
            let found = background_hints(&text);
            plus2.try_set(found.abilities.first().copied());
            plus1.try_set(found.abilities.get(1).copied());
            hints.try_set(found);
        });
    });

    let class_name = move || class.with(|c| c.as_ref().map(|c| c.name.clone()).unwrap_or_default());
    let bonus = move || {
        let mut b = [0u8; 6];
        if triple.get() {
            for a in hints.with(|h| h.abilities.clone()) {
                b[a.index()] += 1;
            }
        } else {
            if let Some(a) = plus2.get() {
                b[a.index()] += 2;
            }
            if let Some(a) = plus1.get() {
                b[a.index()] += 1;
            }
        }
        b
    };
    let scores = move || {
        let (b, extra) = (base.get(), bonus());
        std::array::from_fn::<u8, 6, _>(|i| (b[i] + extra[i]).min(20))
    };
    let base_ok = move || {
        let b = base.get();
        match method.get() {
            Method::Standard => {
                let mut sorted = b;
                sorted.sort_unstable_by(|x, y| y.cmp(x));
                sorted == STANDARD_ARRAY
            }
            Method::PointBuy => point_buy_spent(b).is_some_and(|s| s <= POINT_BUY_BUDGET),
            Method::Typed => b.iter().all(|s| (3..=18).contains(s)),
        }
    };

    let build = move || {
        let mut ch = blank(name.get_untracked(), rules.get_untracked());
        ch.species = species.get_untracked().as_ref().map(link);
        ch.background = background.get_untracked().as_ref().map(link);
        ch.speed = speed.get_untracked();
        ch.abilities = scores();
        let hint = hints.get_untracked();
        if let Some(f) = hint.feat {
            ch.feats.push(Link {
                name: f,
                source: None,
                key: None,
            });
        }
        if let Some(c) = class.get_untracked() {
            let (hit_die, caster, spell_ability) =
                class_defaults(&c.name).unwrap_or((8, Caster::None, None));
            ch.classes.push(ClassLevel {
                class: link(&c),
                subclass: None,
                level: 1,
                hit_die,
                caster,
                spell_ability,
            });
            ch.saves = class_saves(&c.name).unwrap_or([false; 6]);
            let hp = level_one_hp(hit_die, ch.abilities[Ability::Con.index()]);
            ch.hp = HitPoints {
                current: hp,
                max: hp,
                temp: 0,
            };
        }
        for s in skills.get_untracked().into_iter().chain(hint.skills) {
            ch.skills[s.index()] = Proficiency::Proficient;
        }
        ch
    };

    let basics = move || {
        view! {
            <label class="filter">
                <span>{move || i18n.t("sheet-new-name")}</span>
                <input type="text" required maxlength="80" bind:value=name/>
            </label>
            <label class="filter">
                <span>{move || i18n.t("lib-rules")}</span>
                <select prop:value=move || format!("{:?}", rules.get())
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        if let Some(r) = RULES.into_iter().find(|r| format!("{r:?}") == v) {
                            rules.set(r);
                        }
                    }>
                    {RULES.into_iter().map(|r| view! {
                        <option value=format!("{r:?}")>{move || rules_label(i18n, r)}</option>
                    }).collect_view()}
                </select>
            </label>
        }
    };

    let ability_select = move |sig: RwSignal<Option<Ability>>, label: &'static str| {
        let allowed = move || {
            let h = hints.with(|h| h.abilities.clone());
            if h.is_empty() {
                Ability::ALL.to_vec()
            } else {
                h
            }
        };
        view! {
            <label class="filter">
                <span>{move || i18n.t(label)}</span>
                <select prop:value=move || sig.get().map(|a| a.index().to_string()).unwrap_or_default()
                    on:change=move |ev| sig.set(event_target_value(&ev).parse::<usize>().ok().and_then(|i| Ability::ALL.get(i).copied()))>
                    <option value="">"—"</option>
                    {move || allowed().into_iter().map(|a| view! {
                        <option value=a.index().to_string()>{move || i18n.t(ABILITY_KEYS[a.index()])}</option>
                    }).collect_view()}
                </select>
            </label>
        }
    };

    let abilities = move || {
        let rows = Ability::ALL.into_iter().map(|a| {
            let i = a.index();
            let input = move || match method.get() {
                Method::Standard => view! {
                    <select prop:value=move || base.with(|b| b[i].to_string())
                        aria-label=move || i18n.t(ABILITY_KEYS[i])
                        on:change=move |ev| {
                            let v: u8 = event_target_value(&ev).parse().unwrap_or(8);
                            base.update(|b| {
                                if let Some(j) = b.iter().position(|x| *x == v) {
                                    b.swap(i, j);
                                } else {
                                    b[i] = v;
                                }
                            });
                        }>
                        {STANDARD_ARRAY.map(|v| view! { <option value=v.to_string()>{v.to_string()}</option> }).into_iter().collect_view()}
                    </select>
                }.into_any(),
                m => {
                    let (min, max) = if m == Method::PointBuy { (8, 15) } else { (3, 18) };
                    view! {
                        <input type="number" min=min.to_string() max=max.to_string()
                            prop:value=move || base.with(|b| b[i].to_string())
                            aria-label=move || i18n.t(ABILITY_KEYS[i])
                            on:change=move |ev| {
                                let v = event_target_value(&ev).parse::<u8>().unwrap_or(min).clamp(min, max);
                                base.update(|b| b[i] = v);
                            }/>
                    }.into_any()
                }
            };
            view! {
                <div class="ability">
                    <span class="ability-name">{move || i18n.t(ABILITY_KEYS[i])}</span>
                    {input}
                    <strong class="ability-mod">{move || {
                        let s = scores()[i];
                        format!("{s} ({})", signed(modifier(s)))
                    }}</strong>
                </div>
            }
        }).collect_view();
        let methods = [
            (Method::Standard, "create-standard-array"),
            (Method::PointBuy, "create-point-buy"),
            (Method::Typed, "create-typed"),
        ];
        view! {
            <div class="chips" role="group" aria-label=move || i18n.t("create-method")>
                {methods.map(|(m, k)| view! {
                    <button type="button" class="level-filter" class:active=move || method.get() == m
                        aria-pressed=move || (method.get() == m).to_string()
                        on:click=move |_| {
                            method.set(m);
                            base.set(match m {
                                Method::Standard => STANDARD_ARRAY,
                                Method::PointBuy => [8; 6],
                                Method::Typed => [10; 6],
                            });
                        }>
                        {move || i18n.t(k)}
                    </button>
                }).into_iter().collect_view()}
            </div>
            {move || (method.get() == Method::PointBuy).then(|| view! {
                <p class="small">{move || i18n.tr("create-points-left", &[(
                    "left",
                    point_buy_spent(base.get()).map_or(0, |s| i32::from(POINT_BUY_BUDGET) - i32::from(s)).into(),
                )])}</p>
            })}
            {move || (method.get() == Method::Typed).then(|| view! {
                <p class="muted small">{move || i18n.t("create-typed-hint")}</p>
            })}
            <div class="abilities">{rows}</div>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("create-background-bonus")}</legend>
                <label class="choice small">
                    <input type="checkbox" bind:checked=triple/>
                    {move || i18n.t("create-plus-one-each")}
                </label>
                {move || (!triple.get()).then(|| view! {
                    <div class="filters">
                        {ability_select(plus2, "create-plus-two")}
                        {ability_select(plus1, "create-plus-one")}
                    </div>
                })}
            </fieldset>
            {move || (!base_ok()).then(|| view! {
                <p class="error" role="alert">{move || i18n.t("create-scores-invalid")}</p>
            })}
        }
    };

    let skill_step = move || {
        let class_name = class_name();
        let (count, list) = class_skills(&class_name).unwrap_or((2, Skill::ALL.to_vec()));
        let from_background = hints.with(|h| h.skills.clone());
        let boxes = list
            .into_iter()
            .filter(|s| !from_background.contains(s))
            .map(|s| {
                let on = move || skills.with(|l| l.contains(&s));
                view! {
                    <label class="choice small">
                        <input type="checkbox" prop:checked=on
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                skills.update(|l| {
                                    l.retain(|x| *x != s);
                                    if checked {
                                        l.push(s);
                                    }
                                });
                            }/>
                        {move || i18n.t(skill_key(s))}
                    </label>
                }
            })
            .collect_view();
        let given = from_background
            .iter()
            .map(|s| i18n.t(skill_key(*s)))
            .collect::<Vec<_>>()
            .join(", ");
        view! {
            <p class="small">{move || i18n.tr("create-skills-pick", &[("count", count.into()), ("chosen", skills.with(Vec::len).into())])}</p>
            {(!given.is_empty()).then(|| view! {
                <p class="muted small">{move || i18n.tr("create-skills-background", &[("skills", given.clone().into())])}</p>
            })}
            <div class="skills">{boxes}</div>
        }
    };

    let review = move || {
        let ch = build();
        let summary = |k: &'static str, v: String| {
            view! {
                <li><span class="muted small">{move || i18n.t(k)}</span>" "<strong>{v}</strong></li>
            }
        };
        let skill_list = Skill::ALL
            .into_iter()
            .filter(|s| ch.skills[s.index()] != Proficiency::None)
            .map(|s| i18n.t(skill_key(s)))
            .collect::<Vec<_>>()
            .join(", ");
        let scores = Ability::ALL
            .into_iter()
            .map(|a| {
                format!(
                    "{} {}",
                    i18n.t(ABILITY_KEYS[a.index()]),
                    ch.abilities[a.index()]
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let missing =
            name.with(|n| n.trim().is_empty()) || class.with(Option::is_none) || !base_ok();
        let stored = StoredValue::new(ch.clone());
        view! {
            <ul class="plain-list">
                {summary("sheet-new-name", ch.name.clone())}
                {summary("kind-species", ch.species.as_ref().map(|l| l.name.clone()).unwrap_or_default())}
                {summary("kind-class", ch.classes.first().map(|c| c.class.name.clone()).unwrap_or_default())}
                {summary("kind-background", ch.background.as_ref().map(|l| l.name.clone()).unwrap_or_default())}
                {summary("sheet-abilities", scores)}
                {summary("combat-hp", ch.hp.max.to_string())}
                {summary("combat-ac", ch.armor_class().to_string())}
                {summary("create-speed", ch.speed.to_string())}
                {summary("sheet-skills", skill_list)}
                {summary("kind-feat", ch.feats.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", "))}
            </ul>
            <p class="muted small">{move || i18n.t("create-review-hint")}</p>
            {missing.then(|| view! { <p class="error" role="alert">{move || i18n.t("create-missing")}</p> })}
            <button type="button" class="primary" disabled=missing
                on:click=move |_| submit(campaign, stored.get_value(), on_done)>
                {move || i18n.t("create-finish")}
            </button>
        }
    };

    let body = move || {
        match step.get() {
        0 => basics().into_any(),
        1 => view! { <Picker campaign=campaign kind=Kind::Species picked=species.into() on_pick=pick_species/> }.into_any(),
        2 => view! { <Picker campaign=campaign kind=Kind::Class picked=class.into() on_pick=pick_class/> }.into_any(),
        3 => view! { <Picker campaign=campaign kind=Kind::Background picked=background.into() on_pick=pick_background/> }.into_any(),
        4 => abilities().into_any(),
        5 => skill_step().into_any(),
        _ => review().into_any(),
    }
    };
    view! {
        <section class="sheet-section creator">
            <h2>{move || i18n.t("create-title")}</h2>
            <Steps steps=&DND_STEPS step=step/>
            {body}
            <div class="toolbar">
                <button type="button" class="ghost" on:click=move |_| on_done.run(None)>{move || i18n.t("cancel")}</button>
                <span class="grow"></span>
                <button type="button" disabled=move || step.get() == 0
                    on:click=move |_| step.update(|s| *s = s.saturating_sub(1))>{move || i18n.t("create-back")}</button>
                <button type="button" class="primary" disabled={move || step.get() + 1 >= DND_STEPS.len()}
                    on:click=move |_| step.update(|s| *s = (*s + 1).min(DND_STEPS.len() - 1))>{move || i18n.t("create-next")}</button>
            </div>
        </section>
    }
}

const BICORNE_STEPS: [&str; 5] = [
    "create-step-basics",
    "bic-skills",
    "bic-attributes",
    "create-step-traits",
    "create-step-review",
];

#[component]
fn BicorneCreator(campaign: CampaignId, on_done: Callback<Option<CharacterId>>) -> impl IntoView {
    let i18n = use_i18n();
    let step = RwSignal::new(0usize);
    let name = RwSignal::new(String::new());
    let sheet = RwSignal::new(BicorneSheet::default());
    let new_spec = RwSignal::new(String::new());
    let new_spec_skill = RwSignal::new(BicorneSkill::Combat);
    let new_trait = RwSignal::new(String::new());
    let new_negative = RwSignal::new(false);

    let number = move |get: fn(&BicorneSheet) -> u8,
                       set: fn(&mut BicorneSheet, u8),
                       key: &'static str,
                       max: u8| {
        view! {
            <div class="ability">
                <span class="ability-name">{move || i18n.t(key)}</span>
                <input type="number" min="0" max=max.to_string()
                    prop:value=move || sheet.with(|s| get(s).to_string())
                    aria-label=move || i18n.t(key)
                    on:change=move |ev| {
                        let v = event_target_value(&ev).parse::<u8>().unwrap_or(0).min(max);
                        sheet.update(|s| set(s, v));
                    }/>
            </div>
        }
    };
    let skills =
        move || {
            BicorneSkill::ALL.into_iter().map(|k| {
            let i = k.index();
            view! {
                <div class="ability">
                    <span class="ability-name">{move || i18n.t(bicorne_skill_key(k))}</span>
                    <input type="number" min="0" max="20"
                        prop:value=move || sheet.with(|s| s.skills[i].to_string())
                        aria-label=move || i18n.t(bicorne_skill_key(k))
                        on:change=move |ev| {
                            let v = event_target_value(&ev).parse::<u8>().unwrap_or(0).min(20);
                            sheet.update(|s| s.skills[i] = v);
                        }/>
                </div>
            }
        }).collect_view()
        };
    let attributes = move || {
        let fields = Attribute::ALL
            .into_iter()
            .map(|a| {
                let i = a.index();
                view! {
                    <div class="ability">
                        <span class="ability-name">{move || i18n.t(attribute_key(a))}</span>
                        <input type="number" min="0" max="40"
                            prop:value=move || sheet.with(|s| s.attributes[i].to_string())
                            aria-label=move || i18n.t(attribute_key(a))
                            on:change=move |ev| {
                                let v = event_target_value(&ev).parse::<u8>().unwrap_or(0).min(40);
                                sheet.update(|s| s.attributes[i] = v);
                            }/>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="abilities">
                {fields}
                {number(|s| s.filouterie_max, |s, v| { s.filouterie_max = v.min(20); s.filouterie = s.filouterie_max; }, "bic-filouterie", 20)}
            </div>
        }
    };
    let skill_from = |v: &str| {
        BicorneSkill::ALL
            .into_iter()
            .find(|k| format!("{k:?}") == v)
    };
    let traits = move || {
        let specs = sheet.with(|s| s.specialisations.clone()).into_iter().enumerate().map(|(i, sp)| view! {
            <li>
                <span class="grow">{move || i18n.t(bicorne_skill_key(sp.skill))}" · "{sp.name.clone()}</span>
                <button type="button" class="ghost" on:click=move |_| sheet.update(|s| { s.specialisations.remove(i); })>{move || i18n.t("bic-remove")}</button>
            </li>
        }).collect_view();
        let list = sheet.with(|s| s.traits.clone()).into_iter().enumerate().map(|(i, t)| {
            let tag = if t.negative { Some("bic-trait-negative") } else { None };
            view! {
                <li>
                    <span class="grow">{t.name.clone()}{tag.map(|k| view! { <span class="muted small">" · "{move || i18n.t(k)}</span> })}</span>
                    <button type="button" class="ghost" on:click=move |_| sheet.update(|s| { s.traits.remove(i); })>{move || i18n.t("bic-remove")}</button>
                </li>
            }
        }).collect_view();
        let add_spec = move |ev: leptos::ev::SubmitEvent| {
            ev.prevent_default();
            let n = new_spec.get_untracked().trim().to_owned();
            if !n.is_empty() {
                let skill = new_spec_skill.get_untracked();
                sheet.update(|s| s.specialisations.push(Specialisation { skill, name: n }));
                new_spec.set(String::new());
            }
        };
        let add_trait = move |ev: leptos::ev::SubmitEvent| {
            ev.prevent_default();
            let n = new_trait.get_untracked().trim().to_owned();
            if !n.is_empty() {
                let negative = new_negative.get_untracked();
                sheet.update(|s| s.traits.push(Trait { name: n, negative }));
                new_trait.set(String::new());
                new_negative.set(false);
            }
        };
        view! {
            <h3>{move || i18n.t("bic-specialisations")}</h3>
            <ul class="plain-list">{specs}</ul>
            <LibraryPicks campaign=campaign kind=Kind::BicorneSpecialisation
                taken=Signal::derive(move || sheet.with(|s| s.specialisations.iter().map(|x| x.name.clone()).collect()))
                on_pick=Callback::new(move |h| {
                    if let Some(sp) = specialisation_of(&h) {
                        sheet.update(|s| s.specialisations.push(sp));
                    }
                })/>
            <form class="skill-row" on:submit=add_spec>
                <select prop:value=move || format!("{:?}", new_spec_skill.get()) aria-label=move || i18n.t("bic-skill")
                    on:change=move |ev| { if let Some(k) = skill_from(&event_target_value(&ev)) { new_spec_skill.set(k); } }>
                    {BicorneSkill::ALL.into_iter().map(|k| view! { <option value=format!("{k:?}")>{move || i18n.t(bicorne_skill_key(k))}</option> }).collect_view()}
                </select>
                <input type="text" class="grow" maxlength="120" bind:value=new_spec placeholder=move || i18n.t("bic-spec-placeholder")/>
                <button type="submit">{move || i18n.t("bic-add")}</button>
            </form>
            <h3>{move || i18n.t("bic-traits")}</h3>
            <p class="muted small">{move || i18n.t("bic-traits-hint")}</p>
            <ul class="plain-list">{list}</ul>
            <LibraryPicks campaign=campaign kind=Kind::BicorneTrait
                taken=Signal::derive(move || sheet.with(|s| s.traits.iter().map(|x| x.name.clone()).collect()))
                on_pick=Callback::new(move |h| {
                    if let Some(t) = trait_of(&h) {
                        sheet.update(|s| s.traits.push(t));
                    }
                })/>
            <form class="skill-row" on:submit=add_trait>
                <input type="text" class="grow" maxlength="120" bind:value=new_trait placeholder=move || i18n.t("bic-trait-placeholder")/>
                <label class="choice small">
                    <input type="checkbox" bind:checked=new_negative/>
                    {move || i18n.t("bic-trait-negative")}
                </label>
                <button type="submit">{move || i18n.t("bic-add")}</button>
            </form>
        }
    };
    let review = move || {
        let s = sheet.get();
        let skills = BicorneSkill::ALL
            .into_iter()
            .map(|k| format!("{} {}", i18n.t(bicorne_skill_key(k)), s.skills[k.index()]))
            .collect::<Vec<_>>()
            .join(" · ");
        let attrs = Attribute::ALL
            .into_iter()
            .map(|a| format!("{} {}", i18n.t(attribute_key(a)), s.attributes[a.index()]))
            .collect::<Vec<_>>()
            .join(" · ");
        let missing = name.with(|n| n.trim().is_empty());
        view! {
            <ul class="plain-list">
                <li><strong>{name.get()}</strong></li>
                <li>{skills}</li>
                <li>{attrs}</li>
                <li>{move || i18n.tr("create-bicorne-counts", &[
                    ("specs", sheet.with(|s| s.specialisations.len()).into()),
                    ("traits", sheet.with(|s| s.traits.len()).into()),
                    ("filouterie", sheet.with(|s| s.filouterie_max).into()),
                ])}</li>
            </ul>
            <p class="muted small">{move || i18n.t("create-bicorne-hint")}</p>
            {missing.then(|| view! { <p class="error" role="alert">{move || i18n.t("create-missing-name")}</p> })}
            <button type="button" class="primary" disabled=missing
                on:click=move |_| {
                    let mut ch = blank(name.get_untracked(), RulesVersion::R2024);
                    ch.bicorne = Some(Box::new(sheet.get_untracked()));
                    submit(campaign, ch, on_done);
                }>
                {move || i18n.t("create-finish")}
            </button>
        }
    };
    let body = move || match step.get() {
        0 => view! {
            <label class="filter">
                <span>{move || i18n.t("sheet-new-name")}</span>
                <input type="text" required maxlength="80" bind:value=name/>
            </label>
            <p class="muted small">{move || i18n.t("create-bicorne-intro")}</p>
        }
        .into_any(),
        1 => view! { <div class="abilities">{skills()}</div> }.into_any(),
        2 => attributes().into_any(),
        3 => traits().into_any(),
        _ => review().into_any(),
    };
    view! {
        <section class="sheet-section creator">
            <h2>{move || i18n.t("create-title")}</h2>
            <Steps steps=&BICORNE_STEPS step=step/>
            {body}
            <div class="toolbar">
                <button type="button" class="ghost" on:click=move |_| on_done.run(None)>{move || i18n.t("cancel")}</button>
                <span class="grow"></span>
                <button type="button" disabled=move || step.get() == 0
                    on:click=move |_| step.update(|s| *s = s.saturating_sub(1))>{move || i18n.t("create-back")}</button>
                <button type="button" class="primary" disabled={move || step.get() + 1 >= BICORNE_STEPS.len()}
                    on:click=move |_| step.update(|s| *s = (*s + 1).min(BICORNE_STEPS.len() - 1))>{move || i18n.t("create-next")}</button>
            </div>
        </section>
    }
}
