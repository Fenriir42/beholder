use beholder_core::bicorne::{Attribute, BicorneSheet, BicorneSkill, Specialisation, Trait};
use beholder_core::character::{Character, ClassLevel, HitPoints, Link};
use beholder_core::compendium::{GameSystem, Hit, Kind, RulesVersion, SRD, SearchQuery};
use beholder_core::creation::{
    BackgroundHints, POINT_BUY_BUDGET, STANDARD_ARRAY, SpellPlan, background_hints, class_saves,
    class_skills, count_after, feature_options, level_one_hp, mastery_of, options_line,
    point_buy_spent, species_picks, species_speed, spell_plan,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Standard,
    PointBuy,
    Typed,
}

const DND_STEPS: [&str; 8] = [
    "create-step-basics",
    "kind-species",
    "kind-class",
    "kind-background",
    "sheet-abilities",
    "sheet-skills",
    "create-step-spells",
    "create-step-review",
];

fn query(
    campaign: CampaignId,
    kind: Kind,
    text: String,
    class: Option<String>,
    level: Option<u8>,
) -> SearchQuery {
    let (sources, hidden) = sources_of(campaign);
    SearchQuery {
        text,
        kind: Some(kind),
        class,
        level,
        sources,
        hidden,
        system: Some(GameSystem::Dnd5e),
        ..SearchQuery::default()
    }
}

async fn search(query: SearchQuery) -> Vec<Hit> {
    ipc::call::<Vec<Hit>>("compendium_search", SearchArgs { query })
        .await
        .unwrap_or_default()
}

async fn fetch(
    campaign: CampaignId,
    kind: Kind,
    text: String,
    class: Option<String>,
    level: Option<u8>,
) -> Vec<Hit> {
    search(query(campaign, kind, text, class, level)).await
}

async fn fetch_srd(campaign: CampaignId, kind: Kind, text: String) -> Vec<Hit> {
    search(SearchQuery {
        source: Some(SRD.to_owned()),
        ..query(campaign, kind, text, None, None)
    })
    .await
}

fn prefer_srd(hits: Vec<Hit>, srd: &[Hit]) -> Vec<Hit> {
    hits.into_iter()
        .map(|h| {
            srd.iter()
                .find(|s| s.name.eq_ignore_ascii_case(&h.name))
                .map_or(h.clone(), |s| Hit {
                    others: h.others,
                    ..s.clone()
                })
        })
        .collect()
}

fn same(a: &Hit, b: &Hit) -> bool {
    a.key == b.key && a.source == b.source
}

#[component]
fn Choices(
    options: Signal<Vec<Hit>>,
    chosen: RwSignal<Vec<Hit>>,
    max: Signal<u8>,
    detail: RwSignal<Option<Hit>>,
) -> impl IntoView {
    let i18n = use_i18n();
    view! {
        <p class="small">{move || i18n.tr("create-chosen", &[("chosen", chosen.with(Vec::len).into()), ("max", max.get().into())])}</p>
        <div class="chips">
            {move || options.get().into_iter().map(|h| {
                let on = chosen.with(|c| c.iter().any(|x| same(x, &h)));
                let full = chosen.with(Vec::len) >= usize::from(max.get());
                let label = h.name.clone();
                let stored = StoredValue::new(h);
                view! {
                    <button type="button" class="level-filter" class:active=on aria-pressed=on.to_string()
                        disabled={!on && full && max.get() > 1}
                        on:click=move |_| {
                            let h = stored.get_value();
                            detail.set(Some(h.clone()));
                            let limit = usize::from(max.get_untracked());
                            chosen.update(|c| {
                                if let Some(i) = c.iter().position(|x| same(x, &h)) {
                                    c.remove(i);
                                } else if limit == 1 {
                                    *c = vec![h];
                                } else if c.len() < limit {
                                    c.push(h);
                                }
                            });
                        }>
                        {if on { format!("✓ {label}") } else { label }}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
fn Picker(
    campaign: CampaignId,
    kind: Kind,
    chosen: RwSignal<Vec<Hit>>,
    detail: RwSignal<Option<Hit>>,
) -> impl IntoView {
    let i18n = use_i18n();
    let text = RwSignal::new(String::new());
    let hits = RwSignal::new(Vec::<Hit>::new());
    Effect::new(move |_| {
        let t = text.get();
        spawn_local_scoped(async move {
            let found = fetch(campaign, kind, t.clone(), None, None).await;
            let srd = fetch_srd(campaign, kind, t).await;
            hits.try_set(prefer_srd(found, &srd).into_iter().take(60).collect());
        });
    });
    view! {
        <input type="search" bind:value=text placeholder=move || i18n.t("cmp-search")
            aria-label=move || i18n.t("cmp-search")/>
        <Choices options=hits.into() chosen=chosen max=Signal::derive(|| 1) detail=detail/>
    }
}

#[component]
fn Detail(campaign: CampaignId, detail: RwSignal<Option<Hit>>) -> impl IntoView {
    let ctx = use_app();
    let i18n = use_i18n();
    let html = RwSignal::new(None::<String>);
    let image_base = ctx.boot.with_untracked(|b| b.image_base.clone());
    let image_base = StoredValue::new(image_base);
    Effect::new(move |_| {
        let Some(h) = detail.get() else {
            html.set(None);
            return;
        };
        html.set(None);
        spawn_local_scoped(async move {
            let text = entry_text(campaign, &h).await;
            html.try_set(Some(crate::markdown::render(
                &text,
                &image_base.get_value(),
            )));
        });
    });
    move || {
        let h = detail.get()?;
        Some(view! {
            <aside class="play-panel creator-detail" aria-label=move || i18n.t("create-detail")>
                <div class="toolbar">
                    <h3 class="grow">{h.name.clone()}</h3>
                    <button type="button" class="ghost" on:click=move |_| detail.set(None)>{move || i18n.t("sheet-close")}</button>
                </div>
                {move || match html.get() {
                    None => view! { <p class="muted">{move || i18n.t("sheet-loading")}</p> }.into_any(),
                    Some(body) => view! { <div class="markdown" inner_html=body></div> }.into_any(),
                }}
            </aside>
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ClassFeature {
    hit: Hit,
    text: String,
}

fn first(v: &RwSignal<Vec<Hit>>) -> Option<Hit> {
    v.with_untracked(|v| v.first().cloned())
}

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
    let ctx = use_app();
    let i18n = use_i18n();
    let step = RwSignal::new(0usize);
    let detail = RwSignal::new(None::<Hit>);
    let name = RwSignal::new(String::new());
    let rules = RwSignal::new(RulesVersion::R2024);
    let start_level = RwSignal::new(1u8);

    let species = RwSignal::new(Vec::<Hit>::new());
    let species_text = RwSignal::new(String::new());
    let species_option = RwSignal::new(None::<String>);
    let species_skills = RwSignal::new(Vec::<Skill>::new());
    let origin_feat = RwSignal::new(Vec::<Hit>::new());

    let class = RwSignal::new(Vec::<Hit>::new());
    let progression = RwSignal::new(None::<beholder_core::progression::Progression>);
    let features = RwSignal::new(Vec::<ClassFeature>::new());
    let fighting_style = RwSignal::new(Vec::<Hit>::new());
    let option_choices = RwSignal::new(Vec::<(String, String)>::new());
    let free_choices = RwSignal::new(Vec::<(String, String)>::new());
    let masteries = RwSignal::new(Vec::<Hit>::new());
    let mastery_names = RwSignal::new(Vec::<(String, String)>::new());

    let background = RwSignal::new(Vec::<Hit>::new());
    let hints = RwSignal::new(BackgroundHints::default());

    let method = RwSignal::new(Method::Standard);
    let base = RwSignal::new(STANDARD_ARRAY);
    let triple = RwSignal::new(false);
    let plus2 = RwSignal::new(None::<Ability>);
    let plus1 = RwSignal::new(None::<Ability>);
    let skills = RwSignal::new(Vec::<Skill>::new());
    let expertise = RwSignal::new(Vec::<Skill>::new());

    let cantrips = RwSignal::new(Vec::<Hit>::new());
    let spells = RwSignal::new(Vec::<Hit>::new());
    let mi_cantrips = RwSignal::new(Vec::<Hit>::new());
    let mi_spell = RwSignal::new(Vec::<Hit>::new());

    let feat_options = RwSignal::new(Vec::<Hit>::new());
    let weapon_options = RwSignal::new(Vec::<Hit>::new());
    spawn_local_scoped(async move {
        feat_options.try_set(fetch(campaign, Kind::Feat, String::new(), None, None).await);
        let weapons = fetch_srd(campaign, Kind::Equipment, String::new())
            .await
            .into_iter()
            .filter(|h| matches!(&h.facets, beholder_core::compendium::Facets::Equipment { category } if category.eq_ignore_ascii_case("weapons")))
            .collect();
        weapon_options.try_set(weapons);
    });
    let feats_of = move |category: &'static str| {
        Signal::derive(move || {
            feat_options.with(|l| {
                l.iter()
                    .filter(|h| matches!(&h.facets, beholder_core::compendium::Facets::Feat { category: c } if c.eq_ignore_ascii_case(category)))
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    };

    Effect::new(move |_| {
        let Some(h) = species.with(|s| s.first().cloned()) else {
            return;
        };
        species_option.set(None);
        species_skills.set(Vec::new());
        origin_feat.set(Vec::new());
        spawn_local_scoped(async move {
            species_text.try_set(entry_text(campaign, &h).await);
        });
    });
    Effect::new(move |_| {
        let Some(h) = background.with(|s| s.first().cloned()) else {
            return;
        };
        mi_cantrips.set(Vec::new());
        mi_spell.set(Vec::new());
        spawn_local_scoped(async move {
            let found = background_hints(&entry_text(campaign, &h).await);
            plus2.try_set(found.abilities.first().copied());
            plus1.try_set(found.abilities.get(1).copied());
            hints.try_set(found);
        });
    });
    Effect::new(move |_| {
        let Some(h) = class.with(|s| s.first().cloned()) else {
            return;
        };
        skills.set(Vec::new());
        expertise.set(Vec::new());
        fighting_style.set(Vec::new());
        option_choices.set(Vec::new());
        free_choices.set(Vec::new());
        masteries.set(Vec::new());
        cantrips.set(Vec::new());
        spells.set(Vec::new());
        features.set(Vec::new());
        let class_name = h.name.clone();
        let class_link = link(&h);
        spawn_local_scoped(async move {
            progression.try_set(
                crate::screens::level_up::progression_of(campaign, &class_link, Kind::Class).await,
            );
            let mut found = Vec::new();
            for f in fetch(
                campaign,
                Kind::Feature,
                String::new(),
                Some(class_name),
                Some(1),
            )
            .await
            {
                let text = entry_text(campaign, &f).await;
                found.push(ClassFeature { hit: f, text });
            }
            features.try_set(found);
        });
    });

    let class_name = move || class.with(|c| c.first().map(|c| c.name.clone()).unwrap_or_default());
    let row = move |level: u8| progression.with(|p| p.as_ref().and_then(|p| p.at(level)).cloned());
    let table_count = move |column: &str| {
        row(1).and_then(|r| {
            r.counts
                .iter()
                .find(|(c, _)| c.eq_ignore_ascii_case(column))
                .map(|(_, n)| *n)
        })
    };
    let feature = move |name: &str| {
        features.with(|f| {
            f.iter()
                .find(|x| x.hit.name.eq_ignore_ascii_case(name))
                .cloned()
        })
    };
    let mastery_count = Signal::derive(move || {
        table_count("Weapon Mastery")
            .or_else(|| {
                feature("Weapon Mastery")
                    .and_then(|f| count_after(&f.text, "mastery properties of "))
            })
            .unwrap_or(0)
    });
    let expertise_count = Signal::derive(move || {
        feature("Expertise")
            .and_then(|f| count_after(&f.text, "Expertise in "))
            .unwrap_or(0)
    });
    let plan = Signal::derive(move || {
        row(start_level.get())
            .as_ref()
            .and_then(spell_plan)
            .unwrap_or_default()
    });
    let species_need = Signal::derive(move || species_picks(&species_text.get()));

    Effect::new(move |_| {
        let picked = masteries.get();
        spawn_local_scoped(async move {
            let mut named = Vec::new();
            for h in picked {
                let m = mastery_of(&entry_text(campaign, &h).await).unwrap_or_default();
                named.push((h.key.clone(), m));
            }
            mastery_names.try_set(named);
        });
    });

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
    let proficient = move || {
        let mut out: Vec<Skill> = skills.get();
        out.extend(hints.with(|h| h.skills.clone()));
        out.extend(species_skills.get());
        out.sort_by_key(|s| s.index());
        out.dedup();
        out
    };

    let missing = move || {
        let mut out = Vec::new();
        if name.with(|n| n.trim().is_empty()) {
            out.push(i18n.t("sheet-new-name"));
        }
        if species.with(Vec::is_empty) {
            out.push(i18n.t("kind-species"));
        }
        if class.with(Vec::is_empty) {
            out.push(i18n.t("kind-class"));
        }
        if !base_ok() {
            out.push(i18n.t("sheet-abilities"));
        }
        let opts = options_line(&species_text.get());
        if !opts.is_empty() && species_option.with(Option::is_none) {
            out.push(opts[0].split(':').next().unwrap_or_default().to_owned());
        }
        let need = species_need.get();
        if species_skills.with(Vec::len) < usize::from(need.skills) {
            out.push(i18n.t("create-species-skill"));
        }
        if need.origin_feat && origin_feat.with(Vec::is_empty) {
            out.push(i18n.t("create-origin-feat"));
        }
        if feature("Fighting Style").is_some() && fighting_style.with(Vec::is_empty) {
            out.push("Fighting Style".to_owned());
        }
        for f in features.get() {
            let opts = feature_options(&f.text);
            if !opts.is_empty() && !option_choices.with(|c| c.iter().any(|(n, _)| *n == f.hit.name))
            {
                out.push(f.hit.name.clone());
            }
        }
        if masteries.with(Vec::len) < usize::from(mastery_count.get()) {
            out.push("Weapon Mastery".to_owned());
        }
        let (count, _) = class_skills(&class_name()).unwrap_or((2, Vec::new()));
        if skills.with(Vec::len) < usize::from(count) {
            out.push(i18n.t("sheet-skills"));
        }
        if expertise.with(Vec::len) < usize::from(expertise_count.get()) {
            out.push("Expertise".to_owned());
        }
        let p = plan.get();
        if cantrips.with(Vec::len) < usize::from(p.cantrips)
            || spells.with(Vec::len) < usize::from(p.prepared)
        {
            out.push(i18n.t("create-step-spells"));
        }
        if hints.with(|h| h.feat_list.is_some())
            && (mi_cantrips.with(Vec::len) < 2 || mi_spell.with(Vec::is_empty))
        {
            out.push("Magic Initiate".to_owned());
        }
        out
    };

    let build = move || {
        let mut ch = blank(name.get_untracked(), rules.get_untracked());
        ch.species = first(&species).as_ref().map(link);
        ch.background = first(&background).as_ref().map(link);
        let text = species_text.get_untracked();
        ch.speed = species_speed(&text).unwrap_or(30);
        ch.abilities = scores();
        let hint = hints.get_untracked();
        let plain = |name: String| Link {
            name,
            source: None,
            key: None,
        };
        if let Some(f) = hint.feat.clone() {
            let found = feat_options
                .with_untracked(|l| l.iter().find(|h| h.name.eq_ignore_ascii_case(&f)).map(link));
            ch.feats.push(found.unwrap_or_else(|| plain(f)));
        }
        ch.feats
            .extend(origin_feat.get_untracked().iter().map(link));
        ch.feats
            .extend(fighting_style.get_untracked().iter().map(link));
        if let Some(o) = species_option.get_untracked() {
            ch.features.push(plain(o));
        }
        ch.features
            .extend(features.get_untracked().iter().map(|f| link(&f.hit)));
        for (feature, choice) in option_choices.get_untracked() {
            ch.features.push(plain(format!("{feature}: {choice}")));
        }
        for (feature, choice) in free_choices.get_untracked() {
            if !choice.trim().is_empty() {
                ch.features
                    .push(plain(format!("{feature}: {}", choice.trim())));
            }
        }
        let names = mastery_names.get_untracked();
        for h in masteries.get_untracked() {
            let m = names
                .iter()
                .find(|(k, _)| *k == h.key)
                .map(|(_, m)| m.clone())
                .unwrap_or_default();
            let label = if m.is_empty() {
                h.name.clone()
            } else {
                format!("{} ({m})", h.name)
            };
            ch.features.push(Link {
                name: format!("Weapon Mastery: {label}"),
                source: Some(h.source.clone()),
                key: Some(h.key.clone()),
            });
        }
        if let Some(c) = first(&class) {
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
        for s in proficient() {
            ch.skills[s.index()] = Proficiency::Proficient;
        }
        for s in expertise.get_untracked() {
            ch.skills[s.index()] = Proficiency::Expertise;
        }
        let level_of = |h: &Hit| match h.facets {
            beholder_core::compendium::Facets::Spell { level, .. } => level,
            _ => 0,
        };
        for h in cantrips
            .get_untracked()
            .iter()
            .chain(spells.get_untracked().iter())
            .chain(mi_cantrips.get_untracked().iter())
            .chain(mi_spell.get_untracked().iter())
        {
            if !ch
                .spells
                .iter()
                .any(|k| k.spell.key.as_deref() == Some(h.key.as_str()))
            {
                ch.spells.push(beholder_core::character::KnownSpell {
                    spell: link(h),
                    level: level_of(h),
                    prepared: true,
                });
            }
        }
        ch
    };

    let basics = move || {
        view! {
            <label class="filter">
                <span>{move || i18n.t("sheet-new-name")}</span>
                <input type="text" required maxlength="80" bind:value=name/>
            </label>
            <div class="filters">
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
                <label class="filter">
                    <span>{move || i18n.t("create-start-level")}</span>
                    <select prop:value=move || start_level.get().to_string()
                        on:change=move |ev| start_level.set(event_target_value(&ev).parse().unwrap_or(1))>
                        {(1..=20u8).map(|l| view! { <option value=l.to_string()>{l.to_string()}</option> }).collect_view()}
                    </select>
                </label>
            </div>
            <p class="muted small">{move || i18n.t("create-start-level-hint")}</p>
        }
    };

    let skill_boxes =
        move |pool: Vec<Skill>, chosen: RwSignal<Vec<Skill>>, max: u8, locked: Vec<Skill>| {
            pool.into_iter()
                .filter(|s| !locked.contains(s))
                .map(|s| {
                    let on = move || chosen.with(|l| l.contains(&s));
                    let full = move || chosen.with(Vec::len) >= usize::from(max);
                    view! {
                        <label class="choice small">
                            <input type="checkbox" prop:checked=on disabled=move || !on() && full()
                                on:change=move |ev| {
                                    let checked = event_target_checked(&ev);
                                    chosen.update(|l| {
                                        l.retain(|x| *x != s);
                                        if checked && l.len() < usize::from(max) {
                                            l.push(s);
                                        }
                                    });
                                }/>
                            {move || i18n.t(skill_key(s))}
                        </label>
                    }
                })
                .collect_view()
        };

    let species_step = move || {
        view! {
            <Picker campaign=campaign kind=Kind::Species chosen=species detail=detail/>
            {move || {
                let opts = options_line(&species_text.get());
                (!opts.is_empty()).then(|| view! {
                    <h3>{opts[0].split(':').next().unwrap_or_default().to_owned()}</h3>
                    <div class="chips">
                        {opts.into_iter().map(|o| {
                            let label = o.split_once(':').map_or(o.clone(), |(_, v)| v.trim().to_owned());
                            let on = species_option.with(|c| c.as_deref() == Some(o.as_str()));
                            let stored = StoredValue::new(o);
                            view! {
                                <button type="button" class="level-filter" class:active=on aria-pressed=on.to_string()
                                    on:click=move |_| species_option.set(Some(stored.get_value()))>
                                    {if on { format!("✓ {label}") } else { label }}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })
            }}
            {move || {
                let need = species_need.get();
                (need.skills > 0).then(|| view! {
                    <h3>{move || i18n.tr("create-species-skills", &[("count", need.skills.into())])}</h3>
                    <div class="skills">{skill_boxes(Skill::ALL.to_vec(), species_skills, need.skills, Vec::new())}</div>
                })
            }}
            {move || species_need.get().origin_feat.then(|| view! {
                <h3>{move || i18n.t("create-origin-feat")}</h3>
                <Choices options=feats_of("Origin") chosen=origin_feat max=Signal::derive(|| 1) detail=detail/>
            })}
        }
    };

    let class_step = move || {
        view! {
            <Picker campaign=campaign kind=Kind::Class chosen=class detail=detail/>
            {move || {
                let list = features.get();
                (!list.is_empty()).then(|| view! {
                    <h3>{move || i18n.t("create-level-one")}</h3>
                    <div class="chips">
                        {list.iter().map(|f| {
                            let stored = StoredValue::new(f.hit.clone());
                            let label = f.hit.name.clone();
                            view! { <button type="button" class="chip private" on:click=move |_| detail.set(Some(stored.get_value()))>{label}</button> }
                        }).collect_view()}
                    </div>
                })
            }}
            {move || feature("Fighting Style").map(|_| view! {
                <h3>"Fighting Style"</h3>
                <Choices options=feats_of("Fighting Style") chosen=fighting_style max=Signal::derive(|| 1) detail=detail/>
            })}
            {move || features.get().into_iter().filter_map(|f| {
                let opts = feature_options(&f.text);
                if opts.is_empty() {
                    return None;
                }
                let fname = f.hit.name.clone();
                Some(view! {
                    <h3>{fname.clone()}</h3>
                    <div class="chips">
                        {opts.into_iter().map(|o| {
                            let on = option_choices.with(|c| c.iter().any(|(n, v)| *n == fname && *v == o));
                            let (fname, o2) = (fname.clone(), o.clone());
                            view! {
                                <button type="button" class="level-filter" class:active=on aria-pressed=on.to_string()
                                    on:click=move |_| option_choices.update(|c| {
                                        c.retain(|(n, _)| *n != fname);
                                        c.push((fname.clone(), o2.clone()));
                                    })>
                                    {if on { format!("✓ {o}") } else { o.clone() }}
                                </button>
                            }
                        }).collect_view()}
                    </div>
                })
            }).collect_view()}
            {move || (mastery_count.get() > 0).then(|| view! {
                <h3>"Weapon Mastery"</h3>
                <Choices options=weapon_options.into() chosen=masteries max=mastery_count detail=detail/>
            })}
            {move || {
                let invocations = table_count("Eldritch Invocations").unwrap_or(0);
                features.get().into_iter().filter(|f| {
                    let lower = f.text.to_lowercase();
                    (lower.contains("of your choice") || f.hit.name.eq_ignore_ascii_case("Eldritch Invocations"))
                        && feature_options(&f.text).is_empty()
                        && !["Fighting Style", "Weapon Mastery", "Expertise", "Spellcasting", "Pact Magic"].iter().any(|n| f.hit.name.eq_ignore_ascii_case(n))
                }).map(|f| {
                    let fname = f.hit.name.clone();
                    let count = if fname.eq_ignore_ascii_case("Eldritch Invocations") { invocations.max(1) } else { 1 };
                    let key = fname.clone();
                    view! {
                        <label class="filter">
                            <span>{move || i18n.tr("create-free-choice", &[("feature", fname.clone().into()), ("count", count.into())])}</span>
                            <input type="text" maxlength="100"
                                prop:value=move || free_choices.with(|c| c.iter().find(|(n, _)| *n == key).map(|(_, v)| v.clone()).unwrap_or_default())
                                on:change={
                                    let key = f.hit.name.clone();
                                    move |ev| {
                                        let v = event_target_value(&ev);
                                        free_choices.update(|c| {
                                            c.retain(|(n, _)| *n != key);
                                            c.push((key.clone(), v));
                                        });
                                    }
                                }/>
                        </label>
                    }
                }).collect_view()
            }}
        }
    };

    let background_step = move || {
        view! {
            <Picker campaign=campaign kind=Kind::Background chosen=background detail=detail/>
            {move || {
                let h = hints.get();
                let skills = h.skills.iter().map(|s| i18n.t(skill_key(*s))).collect::<Vec<_>>().join(", ");
                let abilities = h.abilities.iter().map(|a| i18n.t(ABILITY_KEYS[a.index()])).collect::<Vec<_>>().join(", ");
                (!background.with(Vec::is_empty)).then(|| view! {
                    <ul class="plain-list">
                        <li>{move || i18n.t("sheet-abilities")}": "{abilities.clone()}</li>
                        <li>{move || i18n.t("sheet-skills")}": "{skills.clone()}</li>
                        <li>{move || i18n.t("kind-feat")}": "{h.feat.clone().unwrap_or_default()}{h.feat_list.clone().map(|l| format!(" ({l})")).unwrap_or_default()}</li>
                    </ul>
                })
            }}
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
        let (count, list) = class_skills(&class_name()).unwrap_or((2, Skill::ALL.to_vec()));
        let mut locked = hints.with(|h| h.skills.clone());
        locked.extend(species_skills.get());
        let given = locked
            .iter()
            .map(|s| i18n.t(skill_key(*s)))
            .collect::<Vec<_>>()
            .join(", ");
        let exp = expertise_count.get();
        view! {
            <p class="small">{move || i18n.tr("create-skills-pick", &[("count", count.into()), ("chosen", skills.with(Vec::len).into())])}</p>
            {(!given.is_empty()).then(|| view! {
                <p class="muted small">{move || i18n.tr("create-skills-background", &[("skills", given.clone().into())])}</p>
            })}
            <div class="skills">{skill_boxes(list, skills, count, locked)}</div>
            {(exp > 0).then(|| view! {
                <h3>{move || i18n.tr("create-expertise", &[("count", exp.into())])}</h3>
                <div class="skills">{move || skill_boxes(proficient(), expertise, exp, Vec::new())}</div>
            })}
        }
    };

    let spell_options = RwSignal::new((Vec::<Hit>::new(), Vec::<Hit>::new()));
    let mi_options = RwSignal::new((Vec::<Hit>::new(), Vec::<Hit>::new()));
    Effect::new(move |_| {
        let c = class_name();
        let max = plan.get().max_level;
        let list = hints.with(|h| h.feat_list.clone());
        spawn_local_scoped(async move {
            if !c.is_empty() {
                let zero = fetch(
                    campaign,
                    Kind::Spell,
                    String::new(),
                    Some(c.clone()),
                    Some(0),
                )
                .await;
                let mut higher = Vec::new();
                for l in 1..=max {
                    higher.extend(
                        fetch(
                            campaign,
                            Kind::Spell,
                            String::new(),
                            Some(c.clone()),
                            Some(l),
                        )
                        .await,
                    );
                }
                spell_options.try_set((zero, higher));
            }
            if let Some(l) = list {
                let zero = fetch(
                    campaign,
                    Kind::Spell,
                    String::new(),
                    Some(l.clone()),
                    Some(0),
                )
                .await;
                let one = fetch(campaign, Kind::Spell, String::new(), Some(l), Some(1)).await;
                mi_options.try_set((zero, one));
            }
        });
    });
    let spell_step = move || {
        let p = plan.get();
        let mi = hints.with(|h| h.feat_list.clone());
        if p == SpellPlan::default() && mi.is_none() {
            return view! { <p class="muted">{move || i18n.t("create-no-spells")}</p> }.into_any();
        }
        view! {
            {(p.cantrips > 0).then(|| view! {
                <h3>{move || i18n.t("create-cantrips")}</h3>
                <Choices options=Signal::derive(move || spell_options.with(|s| s.0.clone())) chosen=cantrips max=Signal::derive(move || plan.get().cantrips) detail=detail/>
            })}
            {(p.prepared > 0).then(|| view! {
                <h3>{move || i18n.tr("create-prepared", &[("max", plan.get().max_level.into())])}</h3>
                <Choices options=Signal::derive(move || spell_options.with(|s| s.1.clone())) chosen=spells max=Signal::derive(move || plan.get().prepared) detail=detail/>
            })}
            {mi.map(|l| view! {
                <h3>{format!("Magic Initiate ({l})")}</h3>
                <Choices options=Signal::derive(move || mi_options.with(|s| s.0.clone())) chosen=mi_cantrips max=Signal::derive(|| 2) detail=detail/>
                <Choices options=Signal::derive(move || mi_options.with(|s| s.1.clone())) chosen=mi_spell max=Signal::derive(|| 1) detail=detail/>
            })}
        }
        .into_any()
    };

    let review = move || {
        let ch = build();
        let summary = |k: &'static str, v: String| {
            view! {
                <li><span class="muted small">{move || i18n.t(k)}</span>" "<strong>{v}</strong></li>
            }
        };
        let join = |v: Vec<String>| v.join(", ");
        let skill_list = join(
            Skill::ALL
                .into_iter()
                .filter(|s| ch.skills[s.index()] != Proficiency::None)
                .map(|s| {
                    let n = i18n.t(skill_key(s));
                    if ch.skills[s.index()] == Proficiency::Expertise {
                        format!("{n} ★")
                    } else {
                        n
                    }
                })
                .collect(),
        );
        let scores = join(
            Ability::ALL
                .into_iter()
                .map(|a| {
                    format!(
                        "{} {}",
                        i18n.t(ABILITY_KEYS[a.index()]),
                        ch.abilities[a.index()]
                    )
                })
                .collect(),
        );
        let todo = missing();
        let blocked = name.with(|n| n.trim().is_empty()) || class.with(Vec::is_empty) || !base_ok();
        let extra = start_level.get().saturating_sub(1);
        let stored = StoredValue::new(ch.clone());
        view! {
            <ul class="plain-list">
                {summary("sheet-new-name", ch.name.clone())}
                {summary("kind-species", join(ch.species.iter().map(|l| l.name.clone()).chain(species_option.get()).collect()))}
                {summary("kind-class", ch.classes.first().map(|c| c.class.name.clone()).unwrap_or_default())}
                {summary("kind-background", ch.background.as_ref().map(|l| l.name.clone()).unwrap_or_default())}
                {summary("sheet-abilities", scores)}
                {summary("combat-hp", ch.hp.max.to_string())}
                {summary("combat-ac", ch.armor_class().to_string())}
                {summary("create-speed", ch.speed.to_string())}
                {summary("sheet-skills", skill_list)}
                {summary("kind-feat", join(ch.feats.iter().map(|f| f.name.clone()).collect()))}
                {summary("kind-feature", join(ch.features.iter().map(|f| f.name.clone()).collect()))}
                {summary("create-step-spells", join(ch.spells.iter().map(|s| s.spell.name.clone()).collect()))}
            </ul>
            {(!todo.is_empty()).then(|| view! {
                <p class="error" role="alert">{move || i18n.tr("create-still-to-choose", &[("list", todo.join(", ").into())])}</p>
            })}
            {(extra > 0).then(|| view! { <p class="small">{move || i18n.tr("create-then-level", &[("count", extra.into())])}</p> })}
            <p class="muted small">{move || i18n.t("create-review-hint")}</p>
            <button type="button" class="primary" disabled=blocked
                on:click=move |_| {
                    let ch = stored.get_value();
                    let done = Callback::new(move |made: Option<CharacterId>| {
                        if let (Some(id), true) = (made, extra > 0) {
                            ctx.levels_to_go.set(Some((id, extra)));
                        }
                        on_done.run(made);
                    });
                    submit(campaign, ch, done);
                }>
                {move || i18n.t("create-finish")}
            </button>
        }
    };

    let body = move || match step.get() {
        0 => basics().into_any(),
        1 => species_step().into_any(),
        2 => class_step().into_any(),
        3 => background_step().into_any(),
        4 => abilities().into_any(),
        5 => skill_step().into_any(),
        6 => spell_step(),
        _ => review().into_any(),
    };
    view! {
        <div class="creator-layout" class:with-panel=move || detail.with(Option::is_some)>
            <section class="sheet-section creator">
                <h2>{move || i18n.t("create-title")}</h2>
                <Steps steps=&DND_STEPS step=step/>
                {body}
                <div class="toolbar">
                    <button type="button" class="ghost" on:click=move |_| on_done.run(None)>{move || i18n.t("cancel")}</button>
                    <span class="grow"></span>
                    <button type="button" disabled={move || step.get() == 0}
                        on:click=move |_| step.update(|s| *s = s.saturating_sub(1))>{move || i18n.t("create-back")}</button>
                    <button type="button" class="primary" disabled={move || step.get() + 1 >= DND_STEPS.len()}
                        on:click=move |_| step.update(|s| *s = (*s + 1).min(DND_STEPS.len() - 1))>{move || i18n.t("create-next")}</button>
                </div>
            </section>
            <Detail campaign=campaign detail=detail/>
        </div>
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

#[cfg(test)]
mod tests {
    use super::*;
    use beholder_core::compendium::{Facets, LIBRARY};

    fn hit(source: &str, name: &str, others: u16) -> Hit {
        Hit {
            source: source.to_owned(),
            key: format!("{source}/{name}"),
            name: name.to_owned(),
            facets: Facets::Class,
            others,
        }
    }

    #[test]
    fn library_duplicates_give_way_to_the_srd_copy() {
        let found = vec![hit(LIBRARY, "Fighter", 1), hit(LIBRARY, "Artificer", 0)];
        let srd = vec![hit(SRD, "fighter", 0)];
        let out = prefer_srd(found, &srd);
        assert_eq!(out[0].source, SRD);
        assert_eq!(out[0].others, 1);
        assert_eq!(out[1].source, LIBRARY);
    }
}
