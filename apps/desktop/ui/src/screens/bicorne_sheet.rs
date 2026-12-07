use beholder_core::bicorne::{
    Anomaly, Attribute, BicorneSheet, BicorneSkill, Specialisation, Trait, WoundBox, WoundKind,
};
use beholder_core::character::{Character, CharacterChange, CharacterOp};
use beholder_core::{CampaignId, CommandId, Role};
use leptos::prelude::*;

use crate::app::use_app;
use crate::i18n::use_i18n;
use crate::screens::bicorne_combat::AttackForm;
use crate::screens::bicorne_roll::{BicorneRollCard, TestOptions, TestOptionsBar, send_dice};
use crate::screens::sheet::{on_num, send};

pub(crate) fn bicorne_skill_key(s: BicorneSkill) -> &'static str {
    match s {
        BicorneSkill::Combat => "bic-skill-combat",
        BicorneSkill::Discretion => "bic-skill-discretion",
        BicorneSkill::Erudition => "bic-skill-erudition",
        BicorneSkill::Expression => "bic-skill-expression",
        BicorneSkill::Gaillardise => "bic-skill-gaillardise",
        BicorneSkill::Observation => "bic-skill-observation",
        BicorneSkill::Rustique => "bic-skill-rustique",
        BicorneSkill::SavoirFaire => "bic-skill-savoir-faire",
    }
}

pub(crate) fn attribute_key(a: Attribute) -> &'static str {
    match a {
        Attribute::Reflexes => "bic-attr-reflexes",
        Attribute::Defense => "bic-attr-defense",
        Attribute::Volonte => "bic-attr-volonte",
    }
}

fn wound_key(k: WoundKind) -> &'static str {
    match k {
        WoundKind::Scratch => "bic-wound-scratch",
        WoundKind::Light => "bic-wound-light",
        WoundKind::Serious => "bic-wound-serious",
    }
}

const KINDS: [WoundKind; 3] = [WoundKind::Scratch, WoundKind::Light, WoundKind::Serious];

#[component]
pub fn BicorneSheetView(
    campaign: CampaignId,
    ch: Character,
    options: TestOptions,
    last: RwSignal<Option<CommandId>>,
) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let id = ch.id;
    let owner = ch.owner;
    let sheet = StoredValue::new(ch.bicorne.as_deref().cloned().unwrap_or_default());
    let is_dm = Memo::new(move |_| {
        ctx.view.with(|v| {
            let me = v.user.as_ref().map(|u| u.id);
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)
                .and_then(|c| me.and_then(|m| c.campaign.role_of(m)))
                == Some(Role::Dm)
        })
    });
    let change = move |c: CharacterChange| send(campaign, CharacterOp::Change { id, change: c });
    let save = move |f: &dyn Fn(&mut BicorneSheet)| {
        let mut s = sheet.get_value();
        f(&mut s);
        change(CharacterChange::Bicorne(Box::new(s)));
    };
    let s = sheet.get_value();
    let combat_score = s.skills[0];
    let out = s.out;
    let test = move |score: u8, key: &'static str| {
        let op = options.op(i16::from(score), i18n.t(key), Some(id));
        send_dice(campaign, op, Some(last));
    };
    let roll_button = move |score: u8, key: &'static str| {
        view! {
            <button type="button" class="ghost small"
                aria-label=move || i18n.tr("bic-roll-for", &[("name", i18n.t(key).into())])
                on:click=move |_| test(score, key)>
                {move || i18n.t("bic-roll")}
            </button>
        }
    };
    let latest = Memo::new(move |_| {
        let wanted = last.get()?;
        ctx.view.with(|v| {
            v.campaigns
                .iter()
                .find(|c| c.campaign.id == campaign)?
                .campaign
                .rolls
                .iter()
                .find(|r| r.id == wanted)
                .cloned()
        })
    });

    let skills = BicorneSkill::ALL
        .into_iter()
        .map(|k| {
            let score = s.skills[k.index()];
            view! {
                <div class="ability">
                    <span class="ability-name">{move || i18n.t(bicorne_skill_key(k))}</span>
                    <input type="number" min="0" max="20" prop:value=score.to_string()
                        aria-label=move || i18n.t(bicorne_skill_key(k))
                        on:change=on_num(move |v: u8| save(&|s| s.skills[k.index()] = v.min(20)))/>
                    {roll_button(score, bicorne_skill_key(k))}
                </div>
            }
        })
        .collect_view();

    let attributes = Attribute::ALL
        .into_iter()
        .map(|a| {
            let score = s.attributes[a.index()];
            view! {
                <div class="ability">
                    <span class="ability-name">{move || i18n.t(attribute_key(a))}</span>
                    <input type="number" min="0" max="40" prop:value=score.to_string()
                        aria-label=move || i18n.t(attribute_key(a))
                        on:change=on_num(move |v: u8| save(&|s| s.attributes[a.index()] = v.min(40)))/>
                    {roll_button(score, attribute_key(a))}
                </div>
            }
        })
        .collect_view();

    let skill_options = move || {
        BicorneSkill::ALL
            .into_iter()
            .map(|k| view! { <option value=format!("{k:?}")>{move || i18n.t(bicorne_skill_key(k))}</option> })
            .collect_view()
    };
    let skill_from = |v: &str| {
        BicorneSkill::ALL
            .into_iter()
            .find(|k| format!("{k:?}") == v)
    };

    let specs = s
        .specialisations
        .iter()
        .enumerate()
        .map(|(i, sp)| {
            view! {
                <div class="skill-row">
                    <select prop:value=format!("{:?}", sp.skill) aria-label=move || i18n.t("bic-skill")
                        on:change=move |ev| {
                            if let Some(k) = skill_from(&event_target_value(&ev)) {
                                save(&|s| s.specialisations[i].skill = k);
                            }
                        }>
                        {skill_options()}
                    </select>
                    <input type="text" class="grow" maxlength="120" prop:value=sp.name.clone()
                        aria-label=move || i18n.t("bic-specialisations")
                        on:change=move |ev| {
                            let name = event_target_value(&ev).trim().to_owned();
                            if !name.is_empty() {
                                save(&|s| s.specialisations[i].name = name.clone());
                            }
                        }/>
                    <button type="button" class="ghost"
                        on:click=move |_| save(&|s| { s.specialisations.remove(i); })>
                        {move || i18n.t("bic-remove")}
                    </button>
                </div>
            }
        })
        .collect_view();
    let new_spec_skill = RwSignal::new(BicorneSkill::Combat);
    let new_spec = RwSignal::new(String::new());
    let add_spec = move || {
        let name = new_spec.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let skill = new_spec_skill.get_untracked();
        save(&|s| {
            s.specialisations.push(Specialisation {
                skill,
                name: name.clone(),
            })
        });
        new_spec.set(String::new());
    };

    let traits = s
        .traits
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let negative = t.negative;
            view! {
                <div class="skill-row">
                    <input type="text" class="grow" maxlength="120" prop:value=t.name.clone()
                        aria-label=move || i18n.t("bic-traits")
                        on:change=move |ev| {
                            let name = event_target_value(&ev).trim().to_owned();
                            if !name.is_empty() {
                                save(&|s| s.traits[i].name = name.clone());
                            }
                        }/>
                    <label class="choice small">
                        <input type="checkbox" prop:checked=negative
                            on:change=move |ev| {
                                let on = event_target_checked(&ev);
                                save(&|s| s.traits[i].negative = on);
                            }/>
                        {move || i18n.t("bic-trait-negative")}
                    </label>
                    <button type="button" class="ghost"
                        on:click=move |_| save(&|s| { s.traits.remove(i); })>
                        {move || i18n.t("bic-remove")}
                    </button>
                </div>
            }
        })
        .collect_view();
    let new_trait = RwSignal::new(String::new());
    let add_trait = move || {
        let name = new_trait.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        save(&|s| {
            s.traits.push(Trait {
                name: name.clone(),
                negative: false,
            })
        });
        new_trait.set(String::new());
    };

    let (filou, filou_max) = (s.filouterie, s.filouterie_max);
    let filouterie = view! {
        <div class="skill-row">
            <button type="button" class="pip" disabled=filou == 0
                aria-label=move || i18n.t("bic-filouterie-spend")
                on:click=move |_| save(&|s| s.filouterie = s.filouterie.saturating_sub(1))>"−"</button>
            <strong>{move || i18n.tr("bic-filouterie-value", &[("current", filou.into()), ("max", filou_max.into())])}</strong>
            <button type="button" class="pip" disabled={filou >= filou_max}
                aria-label=move || i18n.t("bic-filouterie-gain")
                on:click=move |_| save(&|s| s.filouterie = (s.filouterie + 1).min(s.filouterie_max))>"+"</button>
            <label class="filter">
                <span>{move || i18n.t("bic-filouterie-max")}</span>
                <input type="number" min="0" max="20" prop:value=filou_max.to_string()
                    on:change=on_num(move |v: u8| save(&|s| {
                        s.filouterie_max = v.min(20);
                        s.filouterie = s.filouterie.min(s.filouterie_max);
                    }))/>
            </label>
        </div>
    };

    let configuring = RwSignal::new(false);
    let wound_rows = KINDS
        .into_iter()
        .map(|kind| {
            let boxes = s
                .wounds
                .iter()
                .enumerate()
                .filter(|(_, w)| w.kind == kind)
                .map(|(i, w)| {
                    let (checked, face) = (w.checked, w.face);
                    let face_text = face.map(|f| f.to_string()).unwrap_or_default();
                    view! {
                        <button type="button" class="pip" class:used=checked
                            aria-pressed=checked.to_string()
                            aria-label=move || i18n.tr("bic-wound-box", &[
                                ("kind", i18n.t(wound_key(kind)).into()),
                                ("face", face.map_or(0, u32::from).into()),
                                ("checked", checked.to_string().into()),
                            ])
                            on:click=move |_| save(&|s| s.wounds[i].checked = !checked)>
                            {if checked { "☒" } else { "☐" }}<small>{face_text}</small>
                        </button>
                        {move || configuring.get().then(|| view! {
                            <select class="small" prop:value=face.map(|f| f.to_string()).unwrap_or_default()
                                aria-label=move || i18n.t("bic-wound-face")
                                on:change=move |ev| {
                                    let f = event_target_value(&ev).parse::<u8>().ok();
                                    save(&|s| s.wounds[i].face = f);
                                }>
                                <option value="">"–"</option>
                                {(1..=6u8).map(|f| view! { <option value=f.to_string()>{f.to_string()}</option> }).collect_view()}
                            </select>
                            <button type="button" class="ghost small"
                                on:click=move |_| save(&|s| { s.wounds.remove(i); })>
                                {move || i18n.t("bic-remove")}
                            </button>
                        })}
                    }
                })
                .collect_view();
            view! {
                <div class="slot-row">
                    <span>{move || i18n.t(wound_key(kind))}</span>
                    {boxes}
                    {move || configuring.get().then(|| view! {
                        <button type="button" class="ghost small"
                            on:click=move |_| save(&|s| s.wounds.push(WoundBox { kind, face: None, checked: false }))>
                            {move || i18n.t("bic-wound-add")}
                        </button>
                    })}
                </div>
            }
        })
        .collect_view();

    let anomaly = s.anomaly.clone();
    let anomaly_view = move || {
        let a = anomaly.clone();
        if is_dm.get() {
            let revealed = a.revealed;
            let text = StoredValue::new(a.text.clone());
            view! {
                <textarea class="note-body" maxlength="4000" prop:value=a.text.clone()
                    aria-label=move || i18n.t("bic-anomaly")
                    on:change=move |ev| {
                        let t = event_target_value(&ev);
                        text.set_value(t.clone());
                        change(CharacterChange::Anomaly(Anomaly { text: t, revealed }));
                    }></textarea>
                <label class="choice small">
                    <input type="checkbox" prop:checked=revealed
                        on:change=move |ev| change(CharacterChange::Anomaly(Anomaly {
                            text: text.get_value(),
                            revealed: event_target_checked(&ev),
                        }))/>
                    {move || i18n.t("bic-anomaly-revealed")}
                </label>
            }
            .into_any()
        } else if a.revealed {
            view! { <p>{a.text}</p> }.into_any()
        } else {
            view! { <p class="muted">{move || i18n.t("bic-anomaly-hidden")}</p> }.into_any()
        }
    };

    let me = Memo::new(move |_| ctx.view.with(|v| v.user.as_ref().map(|u| u.id)));
    view! {
        <section class="play">
            <header class="play-head">
                <div class="play-title">
                    <input type="text" class="sheet-name" maxlength="80" prop:value=ch.name.clone()
                        aria-label=move || i18n.t("sheet-name")
                        on:change=move |ev| change(CharacterChange::Name(event_target_value(&ev)))/>
                    <p class="muted">{move || i18n.t("system-bicorne")}</p>
                </div>
            </header>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-test")}</legend>
                <TestOptionsBar options=options/>
                {move || latest.get().map(|r| view! { <BicorneRollCard campaign=campaign roll=r/> })}
            </fieldset>
            <details class="sheet-section">
                <summary>{move || i18n.t("bic-attack")}</summary>
                <AttackForm campaign=campaign character=Some(id) attacker=None
                    score=combat_score options=options last=Some(last)/>
            </details>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-skills")}</legend>
                <div class="abilities">{skills}</div>
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-attributes")}</legend>
                <div class="abilities">{attributes}</div>
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-filouterie")}</legend>
                {filouterie}
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-wounds")}</legend>
                <p class="muted small">{move || i18n.t("bic-wounds-hint")}</p>
                {out.then(|| view! {
                    <div class="toolbar">
                        <strong>{move || i18n.t("bic-out")}</strong>
                        <button type="button" on:click=move |_| save(&|s| s.out = false)>
                            {move || i18n.t("bic-back-in")}
                        </button>
                    </div>
                })}
                <div class="slots">{wound_rows}</div>
                <div class="toolbar">
                    <button type="button" on:click=move |_| configuring.update(|c| *c = !*c)>
                        {move || i18n.t(if configuring.get() { "bic-wound-done" } else { "bic-wound-configure" })}
                    </button>
                </div>
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-specialisations")}</legend>
                {specs}
                <LibraryPicks campaign=campaign kind=beholder_core::compendium::Kind::BicorneSpecialisation
                    taken=Signal::derive(move || sheet.with_value(|s| s.specialisations.iter().map(|x| x.name.clone()).collect()))
                    on_pick=Callback::new(move |h| {
                        if let Some(sp) = specialisation_of(&h) {
                            save(&|s| s.specialisations.push(sp.clone()));
                        }
                    })/>
                <div class="skill-row">
                    <select prop:value=move || format!("{:?}", new_spec_skill.get()) aria-label=move || i18n.t("bic-skill")
                        on:change=move |ev| {
                            if let Some(k) = skill_from(&event_target_value(&ev)) {
                                new_spec_skill.set(k);
                            }
                        }>
                        {skill_options()}
                    </select>
                    <input type="text" class="grow" maxlength="120" prop:value=move || new_spec.get()
                        placeholder=move || i18n.t("bic-spec-placeholder")
                        on:input=move |ev| new_spec.set(event_target_value(&ev))
                        on:keydown=move |ev| { if ev.key() == "Enter" { add_spec(); } }/>
                    <button type="button" on:click=move |_| add_spec()>{move || i18n.t("bic-add")}</button>
                </div>
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-traits")}</legend>
                <LibraryPicks campaign=campaign kind=beholder_core::compendium::Kind::BicorneTrait
                    taken=Signal::derive(move || sheet.with_value(|s| s.traits.iter().map(|x| x.name.clone()).collect()))
                    on_pick=Callback::new(move |h| {
                        if let Some(t) = trait_of(&h) {
                            save(&|s| s.traits.push(t.clone()));
                        }
                    })/>
                <p class="muted small">{move || i18n.t("bic-traits-hint")}</p>
                {traits}
                <div class="skill-row">
                    <input type="text" class="grow" maxlength="120" prop:value=move || new_trait.get()
                        placeholder=move || i18n.t("bic-trait-placeholder")
                        on:input=move |ev| new_trait.set(event_target_value(&ev))
                        on:keydown=move |ev| { if ev.key() == "Enter" { add_trait(); } }/>
                    <button type="button" on:click=move |_| add_trait()>{move || i18n.t("bic-add")}</button>
                </div>
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("bic-anomaly")}</legend>
                {anomaly_view}
            </fieldset>
            <fieldset class="sheet-section">
                <legend>{move || i18n.t("sheet-notes")}</legend>
                <textarea class="note-body" prop:value=ch.notes.clone()
                    aria-label=move || i18n.t("sheet-notes")
                    on:change=move |ev| change(CharacterChange::Notes(event_target_value(&ev)))></textarea>
            </fieldset>
            <div class="toolbar">
                <span class="grow"></span>
                {move || (is_dm.get() || me.get() == Some(owner)).then(|| view! {
                    <button type="button" class="ghost"
                        on:click=move |_| send(campaign, CharacterOp::Delete { id })>
                        {move || i18n.t("sheet-delete")}
                    </button>
                })}
            </div>
        </section>
    }
}

#[derive(serde::Serialize)]
struct PickArgs {
    query: beholder_core::compendium::SearchQuery,
}

#[component]
pub fn LibraryPicks(
    campaign: CampaignId,
    kind: beholder_core::compendium::Kind,
    taken: Signal<Vec<String>>,
    on_pick: Callback<beholder_core::compendium::Hit>,
) -> impl IntoView {
    use beholder_core::compendium::{GameSystem, Hit, SearchQuery};
    let ctx = use_app();
    let i18n = use_i18n();
    let hits = RwSignal::new(Vec::<Hit>::new());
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
        kind: Some(kind),
        system: Some(GameSystem::Bicorne),
        sources,
        hidden,
        ..SearchQuery::default()
    };
    leptos::task::spawn_local_scoped(async move {
        if let Ok(h) = crate::ipc::call::<Vec<Hit>>("compendium_search", PickArgs { query }).await {
            hits.try_set(h);
        }
    });
    move || {
        let free: Vec<Hit> = hits
            .get()
            .into_iter()
            .filter(|h| taken.with(|t| !t.iter().any(|n| n.eq_ignore_ascii_case(&h.name))))
            .collect();
        if hits.with(Vec::is_empty) {
            return view! { <p class="muted small">{move || i18n.t("bic-library-empty")}</p> }
                .into_any();
        }
        view! {
            <div class="chips" role="group" aria-label=move || i18n.t("bic-from-library")>
                {free.into_iter().map(|h| {
                    let label = format!("+ {}", h.name);
                    let stored = StoredValue::new(h);
                    view! {
                        <button type="button" class="level-filter" on:click=move |_| on_pick.run(stored.get_value())>
                            {label}
                        </button>
                    }
                }).collect_view()}
            </div>
        }
        .into_any()
    }
}

pub(crate) fn specialisation_of(h: &beholder_core::compendium::Hit) -> Option<Specialisation> {
    match h.facets {
        beholder_core::compendium::Facets::BicorneSpecialisation { skill } => {
            Some(Specialisation {
                skill,
                name: h.name.clone(),
            })
        }
        _ => None,
    }
}

pub(crate) fn trait_of(h: &beholder_core::compendium::Hit) -> Option<Trait> {
    match h.facets {
        beholder_core::compendium::Facets::BicorneTrait { negative } => Some(Trait {
            name: h.name.clone(),
            negative,
        }),
        _ => None,
    }
}
