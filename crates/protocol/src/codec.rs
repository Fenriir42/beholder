use serde::Serialize;
use serde::de::DeserializeOwned;

pub const COMPRESS_THRESHOLD: usize = 1024;

pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

const FLAG_ZSTD: u8 = 0b0000_0001;

const ZSTD_LEVEL: i32 = 3;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("empty frame")]
    Empty,
    #[error("unknown frame flags {0:#04x}")]
    UnknownFlags(u8),
    #[error("frame too large")]
    TooLarge,
    #[error("zstd: {0}")]
    Zstd(#[from] std::io::Error),
    #[error("postcard: {0}")]
    Postcard(#[from] postcard::Error),
}

pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    let frame = postcard::to_extend(msg, vec![0u8])?;
    let body = &frame[1..];
    if body.len() > MAX_FRAME_BYTES {
        return Err(CodecError::TooLarge);
    }
    if body.len() > COMPRESS_THRESHOLD {
        let z = zstd::bulk::compress(body, ZSTD_LEVEL)?;
        if z.len() < body.len() {
            let mut out = Vec::with_capacity(z.len() + 1);
            out.push(FLAG_ZSTD);
            out.extend_from_slice(&z);
            return Ok(out);
        }
    }
    Ok(frame)
}

pub fn decode<T: DeserializeOwned>(frame: &[u8]) -> Result<T, CodecError> {
    if frame.len() > MAX_FRAME_BYTES {
        return Err(CodecError::TooLarge);
    }
    let (&flags, body) = frame.split_first().ok_or(CodecError::Empty)?;
    match flags {
        0 => Ok(postcard::from_bytes(body)?),
        FLAG_ZSTD => {
            // `decompress` refuses to grow past the capacity, so a zip bomb fails here.
            let raw =
                zstd::bulk::decompress(body, MAX_FRAME_BYTES).map_err(|_| CodecError::TooLarge)?;
            Ok(postcard::from_bytes(&raw)?)
        }
        other => Err(CodecError::UnknownFlags(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::*;
    use crate::*;
    use beholder_core::*;
    use uuid::Uuid;

    fn uid(n: u8) -> UserId {
        UserId(Uuid::from_bytes([n; 16]))
    }

    fn cid(n: u8) -> CampaignId {
        CampaignId(Uuid::from_bytes([n; 16]))
    }

    fn cmd_id(n: u8) -> CommandId {
        CommandId(Uuid::from_bytes([n; 16]))
    }

    fn member(n: u8, role: Role) -> Member {
        Member {
            user_id: uid(n),
            display_name: DisplayName::new(&format!("Member {n}")).unwrap(),
            role,
        }
    }

    fn user() -> User {
        User {
            id: uid(1),
            username: Username::new("elise".into()).unwrap(),
            display_name: DisplayName::new("Élise").unwrap(),
        }
    }

    fn campaign(members: u8) -> Campaign {
        let mut c = Campaign::new(
            cid(2),
            CampaignTitle::new("Curse of Strahd").unwrap(),
            member(1, Role::Dm),
        );
        for n in 2..members.saturating_add(2) {
            c.apply(&CampaignEvent::MemberJoined {
                member: member(n, Role::Player),
            });
        }
        c.cover = Some(ImageHash([3; 32]));
        c.invite_code = Some(InviteCode::from_random([1, 2, 3, 4, 5]));
        c.apply(&CampaignEvent::NoteCreated { note: note() });
        c.apply(&CampaignEvent::CharacterSaved {
            character: Box::new(character()),
        });
        c.apply(&CampaignEvent::Rolled {
            roll: Box::new(roll_record()),
        });
        c.apply(&CampaignEvent::EncounterSaved {
            encounter: Box::new(encounter()),
        });
        for e in map_events() {
            c.apply(&e);
        }
        c.apply(&CampaignEvent::PartyMemberSaved {
            summary: beholder_core::character::Character {
                id: beholder_core::CharacterId(Uuid::from_bytes([8; 16])),
                ..character()
            }
            .summary(),
        });
        c
    }

    fn map_id() -> beholder_core::MapId {
        beholder_core::MapId(Uuid::from_bytes([20; 16]))
    }

    fn room_id() -> beholder_core::RoomId {
        beholder_core::RoomId(Uuid::from_bytes([21; 16]))
    }

    fn map_events() -> Vec<CampaignEvent> {
        use beholder_core::explore::{
            Anchor, Cell, CellKind, Edge, MapMeta, MapNote, NoteKind, Room, Way,
        };
        let cell = |x, kind| Cell {
            floor: -1,
            x,
            y: 4,
            kind,
            edges: [Edge::Auto, Edge::Door, Edge::Wall, Edge::Open],
            hidden: x == 2,
            element: (x == 1).then(|| beholder_core::explore::Element {
                kind: beholder_core::explore::ElementKind::Trap,
                label: beholder_core::explore::ElementLabel::new("Pit").unwrap(),
                hidden: true,
            }),
        };
        vec![
            CampaignEvent::MapSaved {
                meta: MapMeta {
                    id: map_id(),
                    name: "Crypt".into(),
                    shared: true,
                    owner: uid(2),
                    fog: false,
                },
            },
            CampaignEvent::RoomSaved {
                map: map_id(),
                room: Room {
                    id: room_id(),
                    name: "Vault".into(),
                    hidden: false,
                    encounter: Some(encounter().id),
                },
            },
            CampaignEvent::CellsSet {
                map: map_id(),
                cells: vec![
                    cell(0, CellKind::Corridor),
                    cell(1, CellKind::Room(room_id())),
                    cell(
                        2,
                        CellKind::Stairs {
                            to: 0,
                            way: Way::Back,
                        },
                    ),
                ],
            },
            CampaignEvent::MapNoteSaved {
                map: map_id(),
                note: MapNote {
                    anchor: Anchor::Room(room_id()),
                    kind: NoteKind::Personal(uid(3)),
                    text: "Only you saw the glyph".into(),
                },
            },
            CampaignEvent::CellsCleared {
                map: map_id(),
                cells: vec![(-1, 9, 9)],
            },
            CampaignEvent::RoomDeleted {
                map: map_id(),
                room: beholder_core::RoomId(Uuid::from_bytes([22; 16])),
            },
            CampaignEvent::MapDeleted {
                id: beholder_core::MapId(Uuid::from_bytes([23; 16])),
            },
            CampaignEvent::MapReplaced {
                map: Box::new(beholder_core::explore::ExploreMap::new(MapMeta {
                    id: beholder_core::MapId(Uuid::from_bytes([24; 16])),
                    name: "Sewers".into(),
                    shared: true,
                    owner: uid(1),
                    fog: false,
                })),
            },
        ]
    }

    fn preview() -> crate::Preview {
        crate::Preview {
            campaign_id: cid(2),
            encounter: beholder_core::EncounterId(Uuid::from_bytes([3; 16])),
            shape: beholder_core::ShapeId(Uuid::from_bytes([4; 16])),
            x: 7,
            y: -1,
        }
    }

    fn encounter() -> beholder_core::combat::Encounter {
        use beholder_core::combat::{
            Colour, Combatant, Condition, Encounter, Health, Shape, ShapeKind, Source,
        };
        let mut e = Encounter::new(
            beholder_core::EncounterId(Uuid::from_bytes([3; 16])),
            "Ambush".into(),
        );
        let goblin = beholder_core::CombatantId(Uuid::from_bytes([5; 16]));
        e.combatants.push(Combatant {
            id: goblin,
            name: "Goblin".into(),
            source: Source::Monster {
                source: "srd-5.2".into(),
                key: "monster/goblin-warrior".into(),
            },
            initiative: Some(14),
            hp: beholder_core::character::HitPoints {
                current: 7,
                max: 10,
                temp: 0,
            },
            ac: Some(15),
            conditions: vec![Condition {
                name: "Prone".into(),
                rounds: Some(1),
            }],
            concentration: false,
            hidden: false,
            health: Some(Health::Healthy),
            speed: None,
            used: beholder_core::combat::TurnUse::default(),
            bicorne: Some(Box::new(beholder_core::bicorne::Foe {
                combat: 4,
                reflexes: 7,
                defense: 9,
                observation: 3,
                wounds: beholder_core::bicorne::Foe::track(3, 1, 0),
                out: false,
            })),
        });
        e.shapes.push(Shape {
            id: beholder_core::ShapeId(Uuid::from_bytes([4; 16])),
            kind: ShapeKind::Token,
            x: 3,
            y: 4,
            w: 1,
            h: 1,
            label: "G".into(),
            colour: Colour::Palette(2),
            hidden: true,
            combatant: Some(goblin),
            owner: Some(uid(2)),
            note: String::new(),
        });
        e.shapes.push(Shape {
            id: beholder_core::ShapeId(Uuid::from_bytes([5; 16])),
            kind: ShapeKind::Template(beholder_core::combat::Template {
                area: beholder_core::combat::Area::Cone,
                feet: 15,
                angle: 45,
            }),
            x: 3,
            y: 4,
            w: 1,
            h: 1,
            label: "Burning Hands".into(),
            colour: Colour::Player(1),
            hidden: false,
            combatant: None,
            owner: Some(uid(2)),
            note: "DC 13 Dex, 3d6 fire".into(),
        });
        e.shapes.push(Shape {
            id: beholder_core::ShapeId(Uuid::from_bytes([6; 16])),
            kind: ShapeKind::Object(beholder_core::combat::Object::Door(
                beholder_core::combat::Door::Locked,
            )),
            note: String::new(),
            owner: None,
            label: String::new(),
            ..e.shapes[0].clone()
        });
        e.turn = Some(goblin);
        e.round = 2;
        e.active = true;
        e
    }

    fn roll_record() -> beholder_core::dice::RollRecord {
        use beholder_core::dice::{Expr, RollRecord, Visibility, roll};
        let expr = Expr::parse("2d20kh1+5").unwrap();
        let mut n = 0;
        let outcome = roll(&expr, |_| {
            n += 7;
            n
        });
        RollRecord {
            id: cmd_id(11),
            roller: uid(1),
            at: beholder_core::UnixMillis(1_700_000_000_000),
            character: Some("Ilsa".into()),
            context: "Stealth".into(),
            expr,
            outcome,
            visibility: Visibility::ToDm,
            physical: false,
            targets: Vec::new(),
            bicorne: None,
        }
    }

    fn bicorne_roll() -> beholder_core::dice::RollRecord {
        use beholder_core::bicorne::{Adjust, BicorneDie, BicorneRoll, Cause, Step};
        let mut r = roll_record();
        r.bicorne = Some(Box::new(BicorneRoll {
            character: Some(character().id),
            score: 8,
            difficulty: Some(15),
            dice: [5, 5, 6]
                .map(|face| BicorneDie {
                    face,
                    cancelled: face == 6,
                })
                .to_vec(),
            wound_face: Some(3),
            steps: vec![Step {
                by: uid(1),
                adjust: Adjust::Turn {
                    die: 0,
                    to: 4,
                    cause: Cause::Specialisation("Mécanique".into()),
                },
                faces: vec![4, 5, 6],
            }],
            assumed: false,
            attack: Some(beholder_core::bicorne::AttackInfo {
                encounter: encounter().id,
                target: encounter().combatants[0].id,
                weapon: [8, 9, 10],
                hidden: true,
            }),
        }));
        r.sync_bicorne();
        r
    }

    fn character() -> beholder_core::character::Character {
        use beholder_core::character::{Character, ClassLevel, Item, Link};
        use beholder_core::rules::{Ability, Caster};
        let mut ch = Character::new(
            beholder_core::CharacterId(Uuid::from_bytes([7; 16])),
            uid(1),
            "Ilsa".into(),
            compendium::RulesVersion::R2024,
        );
        ch.classes.push(ClassLevel {
            class: Link {
                name: "Paladin".into(),
                source: Some("srd-5.2".into()),
                key: Some("class/paladin".into()),
            },
            subclass: None,
            level: 3,
            hit_die: 10,
            caster: Caster::Half,
            spell_ability: Some(Ability::Cha),
        });
        ch.inventory.push(Item {
            item: Link {
                name: "Longsword".into(),
                ..Link::default()
            },
            quantity: 1,
            equipped: true,
            note: String::new(),
            proficient: true,
        });
        ch.active = true;
        ch.concentration = Some("Bless".into());
        ch.bicorne = Some(Box::new(bicorne()));
        ch
    }

    fn bicorne() -> beholder_core::bicorne::BicorneSheet {
        use beholder_core::bicorne::{Anomaly, BicorneSheet, BicorneSkill, Specialisation, Trait};
        let mut b = BicorneSheet {
            skills: [3, 1, 8, 2, 4, 5, 0, 2],
            attributes: [6, 7, 5],
            specialisations: vec![Specialisation {
                skill: BicorneSkill::Erudition,
                name: "Culture générale".into(),
            }],
            traits: vec![Trait {
                name: "Logique".into(),
                negative: false,
            }],
            filouterie: 2,
            filouterie_max: 3,
            anomaly: Anomaly {
                text: "Brume rouge".into(),
                revealed: false,
            },
            ..BicorneSheet::default()
        };
        b.wounds[7].checked = true;
        b
    }
    fn lid(n: u8) -> LibraryId {
        LibraryId(Uuid::from_bytes([n; 16]))
    }

    fn library_entry() -> library::LibraryEntry {
        library::LibraryEntry {
            id: lid(1),
            author: uid(1),
            name: NoteTitle::new("Ember Imp").unwrap(),
            facets: compendium::Facets::Monster {
                cr: compendium::ChallengeRating::from_eighths(4),
                creature_type: "Fiend".into(),
                size: "Tiny".into(),
            },
            text: NoteBody::new("**AC** 13".into()).unwrap(),
            book: Some(NoteTitle::new("Homebrew").unwrap()),
            rules: compendium::RulesVersion::R2024,
            version: 2,
        }
    }

    fn nid(n: u8) -> NoteId {
        NoteId(Uuid::from_bytes([n; 16]))
    }

    fn note() -> Note {
        Note {
            id: nid(4),
            author: uid(1),
            title: NoteTitle::new("Handout: the letter").unwrap(),
            body: NoteBody::new("# Dear *Ireena*\n![seal](img:00)".into()).unwrap(),
            audience: Audience::Users(vec![uid(2), uid(3)]),
            version: 7,
            conflict_of: Some(nid(5)),
        }
    }

    fn all_events() -> Vec<CampaignEvent> {
        vec![
            CampaignEvent::Created {
                title: CampaignTitle::new("A").unwrap(),
                dm: member(1, Role::Dm),
            },
            CampaignEvent::Renamed {
                title: CampaignTitle::new("B").unwrap(),
            },
            CampaignEvent::CoverChanged { cover: None },
            CampaignEvent::MemberJoined {
                member: member(2, Role::Player),
            },
            CampaignEvent::InviteRegenerated {
                code: InviteCode::from_random([9; 5]),
            },
            CampaignEvent::SettingsChanged {
                settings: CampaignSettings {
                    dm_can_read_private_notes: true,
                    combat_visibility: CombatVisibility::Hidden,
                },
            },
            CampaignEvent::NoteCreated { note: note() },
            CampaignEvent::NoteEdited {
                id: nid(4),
                title: NoteTitle::new("Letter").unwrap(),
                body: NoteBody::new("Burn after reading.".into()).unwrap(),
                version: 8,
            },
            CampaignEvent::NoteAudienceChanged {
                id: nid(4),
                audience: Audience::Party,
                previous: Audience::Private,
            },
            CampaignEvent::NoteDeleted { id: nid(4) },
            CampaignEvent::SourcesChanged {
                sources: vec!["srd-5.2".into(), "tob3".into()],
            },
            CampaignEvent::EntryHidden {
                id: lid(1),
                hidden: false,
            },
            CampaignEvent::CharacterSaved {
                character: Box::new(character()),
            },
            CampaignEvent::CharacterDeleted { id: character().id },
            CampaignEvent::PartyMemberSaved {
                summary: character().summary(),
            },
            CampaignEvent::Rolled {
                roll: Box::new(roll_record()),
            },
            CampaignEvent::EncounterSaved {
                encounter: Box::new(encounter()),
            },
            CampaignEvent::EncounterDeleted { id: encounter().id },
            CampaignEvent::ShapeMoved {
                encounter: encounter().id,
                shape: preview().shape,
                x: 1,
                y: 2,
            },
        ]
        .into_iter()
        .chain(map_events())
        .chain([
            CampaignEvent::SystemChosen {
                system: beholder_core::compendium::GameSystem::Bicorne,
            },
            CampaignEvent::RollAdjusted {
                roll: Box::new(bicorne_roll()),
            },
            CampaignEvent::PoolChanged { pool: 3 },
        ])
        .collect()
    }

    fn client_msgs() -> Vec<ClientMsg> {
        let ops = vec![
            CampaignOp::Rename {
                title: CampaignTitle::new("New").unwrap(),
            },
            CampaignOp::SetCover {
                cover: Some(ImageHash([4; 32])),
            },
            CampaignOp::RegenerateInvite,
            CampaignOp::UpdateSettings(CampaignSettings::default()),
            CampaignOp::SetSources {
                sources: vec!["srd-5.2".into(), "tob3".into()],
            },
            CampaignOp::HideEntry {
                id: lid(1),
                hidden: true,
            },
        ];
        let mut msgs = vec![
            ClientMsg::Hello(Hello {
                protocol_version: PROTOCOL_VERSION,
                session_token: SessionToken([7; 32]),
                known: vec![(cid(2), Seq(41)), (cid(3), Seq(0))],
            }),
            ClientMsg::Ping { t: u64::MAX },
            ClientMsg::Preview(preview()),
            ClientMsg::Command(Command {
                id: cmd_id(5),
                kind: CommandKind::CreateCampaign {
                    campaign_id: cid(6),
                    title: CampaignTitle::new("Tomb").unwrap(),
                    system: beholder_core::compendium::GameSystem::Dnd5e,
                },
            }),
            ClientMsg::Command(Command {
                id: cmd_id(6),
                kind: CommandKind::JoinCampaign {
                    code: InviteCode::parse("ABCD-EFGH").unwrap(),
                },
            }),
        ];
        msgs.extend(ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(7),
                kind: CommandKind::Campaign {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        let note_ops = vec![
            NoteOp::Create {
                id: nid(4),
                title: NoteTitle::new("Map").unwrap(),
                body: NoteBody::default(),
                audience: Audience::Private,
            },
            NoteOp::Edit {
                id: nid(4),
                base_version: 3,
                title: NoteTitle::new("Map").unwrap(),
                body: NoteBody::new("North is *up*.".into()).unwrap(),
            },
            NoteOp::SetAudience {
                id: nid(4),
                audience: Audience::Users(vec![uid(2)]),
            },
            NoteOp::Delete { id: nid(4) },
        ];
        msgs.extend(note_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(8),
                kind: CommandKind::Note {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        let e = library_entry();
        let draft = |facets| library::LibraryDraft {
            id: e.id,
            name: e.name.clone(),
            facets,
            text: e.text.clone(),
            book: None,
            rules: e.rules,
        };
        let bicorne_drafts = vec![
            draft(compendium::Facets::Rule {
                system: compendium::GameSystem::Bicorne,
                section: "Combat".into(),
            }),
            draft(compendium::Facets::BicorneSpecialisation {
                skill: beholder_core::bicorne::BicorneSkill::Erudition,
            }),
            draft(compendium::Facets::BicorneTrait { negative: true }),
            draft(compendium::Facets::BicorneWeapon {
                odd: 8,
                even: 9,
                triumph: 10,
                range: "Courte".into(),
                reload: 3,
            }),
        ];
        let library_ops = vec![
            library::LibraryOp::SaveMany {
                drafts: bicorne_drafts,
            },
            library::LibraryOp::Save {
                draft: library::LibraryDraft {
                    id: e.id,
                    name: e.name,
                    facets: e.facets,
                    text: e.text,
                    book: e.book,
                    rules: e.rules,
                },
                base_version: 1,
            },
            library::LibraryOp::Delete { id: lid(1) },
            library::LibraryOp::SaveMany { drafts: Vec::new() },
            library::LibraryOp::UpsertMany { items: Vec::new() },
            library::LibraryOp::ImportMany {
                import: beholder_core::ImportId(uuid::Uuid::from_u128(7)),
                items: Vec::new(),
            },
            library::LibraryOp::UndoImport {
                import: beholder_core::ImportId(uuid::Uuid::from_u128(7)),
            },
        ];
        let character_ops = vec![
            beholder_core::character::CharacterOp::Create {
                id: character().id,
                name: "Ilsa".into(),
                rules: compendium::RulesVersion::R2014,
            },
            beholder_core::character::CharacterOp::Change {
                id: character().id,
                change: beholder_core::character::CharacterChange::Skill(
                    beholder_core::rules::Skill::Stealth,
                    beholder_core::rules::Proficiency::Expertise,
                ),
            },
            beholder_core::character::CharacterOp::Change {
                id: character().id,
                change: beholder_core::character::CharacterChange::LevelUp(Box::new(
                    beholder_core::character::LevelUp {
                        class: character().classes[0].clone(),
                        subclass: Some(beholder_core::character::Link {
                            name: "Evoker".into(),
                            source: Some("srd".into()),
                            key: Some("subclass/evoker".into()),
                        }),
                        hit_roll: 4,
                        features: Vec::new(),
                        increase: [0, 0, 1, 0, 1, 0],
                        feat: None,
                    },
                )),
            },
            beholder_core::character::CharacterOp::Change {
                id: character().id,
                change: beholder_core::character::CharacterChange::Bicorne(Box::new(bicorne())),
            },
            beholder_core::character::CharacterOp::Change {
                id: character().id,
                change: beholder_core::character::CharacterChange::Anomaly(bicorne().anomaly),
            },
            beholder_core::character::CharacterOp::SetActive { id: character().id },
            beholder_core::character::CharacterOp::Delete { id: character().id },
        ];
        let encounter_ops = vec![
            beholder_core::combat::EncounterOp::Create {
                id: encounter().id,
                name: "Ambush".into(),
            },
            beholder_core::combat::EncounterOp::PutCombatant {
                id: encounter().id,
                combatant: encounter().combatants[0].clone(),
            },
            beholder_core::combat::EncounterOp::PutShape {
                id: encounter().id,
                shape: encounter().shapes[0].clone(),
            },
            beholder_core::combat::EncounterOp::MoveShape {
                id: encounter().id,
                shape: preview().shape,
                x: 9,
                y: 9,
            },
            beholder_core::combat::EncounterOp::Damage {
                id: encounter().id,
                combatant: encounter().combatants[0].id,
                amount: -4,
            },
            beholder_core::combat::EncounterOp::Settings {
                id: encounter().id,
                locked: true,
                live_drag: true,
            },
            beholder_core::combat::EncounterOp::NextTurn { id: encounter().id },
            beholder_core::combat::EncounterOp::Build {
                id: encounter().id,
                name: "Vault".into(),
                width: 8,
                height: 6,
                shapes: encounter().shapes,
            },
            beholder_core::combat::EncounterOp::UseTurn {
                id: encounter().id,
                combatant: encounter().combatants[0].id,
                used: beholder_core::combat::TurnUse {
                    action: true,
                    bonus: false,
                    reaction: true,
                    moved: 25,
                },
            },
            beholder_core::combat::EncounterOp::Wound {
                id: encounter().id,
                combatant: encounter().combatants[0].id,
                damage: 7,
                light: 1,
                serious: 0,
            },
        ];
        msgs.extend(encounter_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(13),
                kind: CommandKind::Encounter {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        use beholder_core::explore::{Anchor, Edge, MapNote, MapOp, NoteKind, Side, Way};
        let id = map_id();
        let map_ops = vec![
            MapOp::Create {
                id,
                name: "Crypt".into(),
                shared: false,
            },
            MapOp::Rename {
                id,
                name: "Old crypt".into(),
            },
            MapOp::Share { id, shared: true },
            MapOp::Delete { id },
            MapOp::Corridor {
                id,
                floor: 0,
                cells: vec![(0, 0), (1, 0)],
                hidden: false,
            },
            MapOp::Room {
                id,
                room: room_id(),
                name: "Vault".into(),
                floor: -2,
                cells: vec![(5, 5)],
                hidden: true,
            },
            MapOp::Erase {
                id,
                floor: 0,
                cells: vec![(1, 0)],
            },
            MapOp::Edge {
                id,
                floor: 0,
                x: 0,
                y: 0,
                side: Side::East,
                edge: Edge::Door,
            },
            MapOp::Stairs {
                id,
                floor: 0,
                x: 3,
                y: 3,
                to: 2,
                way: Way::Forward,
                hidden: false,
            },
            MapOp::Hide {
                id,
                floor: 0,
                cells: vec![(0, 0)],
                hidden: true,
            },
            MapOp::HideRoom {
                id,
                room: room_id(),
                hidden: false,
            },
            MapOp::RenameRoom {
                id,
                room: room_id(),
                name: "Treasury".into(),
            },
            MapOp::Element {
                id,
                floor: 0,
                x: 0,
                y: 0,
                element: None,
            },
            MapOp::Fog { id, fog: true },
            MapOp::Cover { id, hidden: true },
            MapOp::LinkRoom {
                id,
                room: room_id(),
                encounter: Some(encounter().id),
            },
            MapOp::Note {
                id,
                note: MapNote {
                    anchor: Anchor::Cell {
                        floor: 0,
                        x: 0,
                        y: 0,
                    },
                    kind: NoteKind::Dm,
                    text: "Trapdoor".into(),
                },
            },
        ];
        msgs.extend(map_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(14),
                kind: CommandKind::Map {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        let dice_ops = vec![
            beholder_core::dice::DiceOp::Roll {
                expr: beholder_core::dice::Expr::parse("1d20+4").unwrap(),
                context: "Initiative".into(),
                character: Some("Ilsa".into()),
                visibility: beholder_core::dice::Visibility::Public,
                targets: Vec::new(),
            },
            beholder_core::dice::DiceOp::Physical {
                expr: beholder_core::dice::Expr::parse("2d6").unwrap(),
                results: vec![3, 5],
                context: String::new(),
                character: None,
                visibility: beholder_core::dice::Visibility::ToDm,
                targets: Vec::new(),
            },
            beholder_core::dice::DiceOp::Bicorne {
                dice: 5,
                score: 8,
                difficulty: Some(15),
                context: "Érudition".into(),
                character: Some(character().id),
                physical: false,
                visibility: beholder_core::dice::Visibility::Public,
                attack: Some(beholder_core::bicorne::Attack {
                    encounter: encounter().id,
                    target: encounter().combatants[0].id,
                    reflexes: false,
                    steps: 1,
                    weapon: [6, 7, 9],
                }),
            },
            beholder_core::dice::DiceOp::BicorneAdjust {
                roll: cmd_id(11),
                adjust: beholder_core::bicorne::Adjust::Reroll {
                    die: 1,
                    cause: beholder_core::bicorne::Cause::NegativeTrait("Colérique".into()),
                },
            },
            beholder_core::dice::DiceOp::BicorneAdjust {
                roll: cmd_id(11),
                adjust: beholder_core::bicorne::Adjust::Push { die: 0, to: 6 },
            },
        ];
        msgs.extend(dice_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(12),
                kind: CommandKind::Dice {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        msgs.extend(character_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(10),
                kind: CommandKind::Character {
                    campaign_id: cid(2),
                    op,
                },
            })
        }));
        msgs.extend(library_ops.into_iter().map(|op| {
            ClientMsg::Command(Command {
                id: cmd_id(9),
                kind: CommandKind::Library { op },
            })
        }));
        msgs
    }

    fn server_msgs() -> Vec<ServerMsg> {
        let reasons = [
            RejectReason::Forbidden,
            RejectReason::NotFound,
            RejectReason::InvalidInviteCode,
            RejectReason::Invalid(ValidationError::Length),
            RejectReason::UnknownImage,
            RejectReason::IdConflict,
            RejectReason::Expired,
            RejectReason::RateLimited,
            RejectReason::Stale,
        ];
        let mut msgs = vec![
            ServerMsg::HelloOk(HelloOk {
                user: user(),
                campaigns: vec![cid(2)],
                rotated_token: Some(SessionToken([8; 32])),
            }),
            ServerMsg::HelloErr(HelloError::UpdateRequired { server_version: 2 }),
            ServerMsg::HelloErr(HelloError::InvalidSession),
            ServerMsg::Ack {
                id: cmd_id(1),
                seq: Some(Seq(10)),
            },
            ServerMsg::Ack {
                id: cmd_id(1),
                seq: None,
            },
            ServerMsg::Events {
                campaign_id: cid(2),
                events: all_events()
                    .into_iter()
                    .enumerate()
                    .map(|(i, event)| EventEnvelope {
                        seq: Seq(i as u64 + 1),
                        ts: UnixMillis(1_790_000_000_000),
                        actor: uid(1),
                        event,
                    })
                    .collect(),
            },
            ServerMsg::Snapshot {
                seq: Seq(12),
                campaign: campaign(3),
            },
            ServerMsg::CampaignRemoved {
                campaign_id: cid(2),
            },
            ServerMsg::Presence {
                campaign_id: cid(2),
                online: vec![uid(1), uid(2)],
            },
            ServerMsg::PresenceChanged {
                campaign_id: cid(2),
                user_id: uid(2),
                online: false,
            },
            ServerMsg::Pong { t: 0 },
            ServerMsg::LibraryChanged { seq: 41 },
            ServerMsg::Preview(preview()),
        ];
        msgs.extend(reasons.map(|reason| ServerMsg::Reject {
            id: cmd_id(2),
            reason,
        }));
        msgs
    }

    #[allow(dead_code)]
    fn exhaustive(c: &ClientMsg, s: &ServerMsg, k: &CommandKind, e: &CampaignEvent, n: &NoteOp) {
        match c {
            ClientMsg::Hello(_)
            | ClientMsg::Command(_)
            | ClientMsg::Ping { .. }
            | ClientMsg::Preview(_) => {}
        }
        match k {
            CommandKind::CreateCampaign { .. }
            | CommandKind::JoinCampaign { .. }
            | CommandKind::Campaign { .. }
            | CommandKind::Note { .. }
            | CommandKind::Library { .. }
            | CommandKind::Character { .. }
            | CommandKind::Dice { .. }
            | CommandKind::Encounter { .. }
            | CommandKind::Map { .. } => {}
        }
        match e {
            CampaignEvent::Created { .. }
            | CampaignEvent::Renamed { .. }
            | CampaignEvent::CoverChanged { .. }
            | CampaignEvent::MemberJoined { .. }
            | CampaignEvent::InviteRegenerated { .. }
            | CampaignEvent::SettingsChanged { .. }
            | CampaignEvent::NoteCreated { .. }
            | CampaignEvent::NoteEdited { .. }
            | CampaignEvent::NoteAudienceChanged { .. }
            | CampaignEvent::NoteDeleted { .. }
            | CampaignEvent::SourcesChanged { .. }
            | CampaignEvent::EntryHidden { .. }
            | CampaignEvent::CharacterSaved { .. }
            | CampaignEvent::CharacterDeleted { .. }
            | CampaignEvent::PartyMemberSaved { .. }
            | CampaignEvent::Rolled { .. }
            | CampaignEvent::EncounterSaved { .. }
            | CampaignEvent::EncounterDeleted { .. }
            | CampaignEvent::ShapeMoved { .. }
            | CampaignEvent::MapSaved { .. }
            | CampaignEvent::MapDeleted { .. }
            | CampaignEvent::CellsSet { .. }
            | CampaignEvent::CellsCleared { .. }
            | CampaignEvent::RoomSaved { .. }
            | CampaignEvent::RoomDeleted { .. }
            | CampaignEvent::MapNoteSaved { .. }
            | CampaignEvent::MapReplaced { .. }
            | CampaignEvent::SystemChosen { .. }
            | CampaignEvent::RollAdjusted { .. }
            | CampaignEvent::PoolChanged { .. } => {}
        }
        match n {
            NoteOp::Create { .. }
            | NoteOp::Edit { .. }
            | NoteOp::SetAudience { .. }
            | NoteOp::Delete { .. } => {}
        }
        match s {
            ServerMsg::HelloOk(_)
            | ServerMsg::HelloErr(_)
            | ServerMsg::Ack { .. }
            | ServerMsg::Reject { .. }
            | ServerMsg::Events { .. }
            | ServerMsg::Snapshot { .. }
            | ServerMsg::CampaignRemoved { .. }
            | ServerMsg::Presence { .. }
            | ServerMsg::PresenceChanged { .. }
            | ServerMsg::Pong { .. }
            | ServerMsg::LibraryChanged { .. }
            | ServerMsg::Preview(_) => {}
        }
    }

    fn round_trip<T>(msg: &T)
    where
        T: Serialize + DeserializeOwned + PartialEq + core::fmt::Debug,
    {
        let frame = encode(msg).unwrap();
        let back: T = decode(&frame).unwrap();
        assert_eq!(&back, msg);
    }

    #[test]
    fn every_client_message_round_trips() {
        client_msgs().iter().for_each(round_trip);
    }

    #[test]
    fn every_server_message_round_trips() {
        server_msgs().iter().for_each(round_trip);
    }

    #[test]
    fn every_http_body_round_trips() {
        round_trip(&RegisterRequest {
            username: Username::new("bob".into()).unwrap(),
            display_name: DisplayName::new("Bob").unwrap(),
            password: Password::new("hunter2hunter2".into()).unwrap(),
        });
        round_trip(&LoginRequest {
            username: Username::new("bob".into()).unwrap(),
            password: Password::new("hunter2hunter2".into()).unwrap(),
        });
        round_trip(&AuthResponse {
            token: SessionToken([1; 32]),
            user: user(),
        });
        for e in [
            AuthError::UsernameTaken,
            AuthError::InvalidCredentials,
            AuthError::RateLimited,
            AuthError::UpdateRequired { server_version: 3 },
        ] {
            round_trip(&e);
        }
        round_trip(&vec![SourceInfo {
            id: "srd-5.2".into(),
            name: "System Reference Document 5.2.1".into(),
            publisher: "Wizards of the Coast".into(),
            system: beholder_core::compendium::GameSystem::Dnd5e,
            rules: beholder_core::compendium::RulesVersion::R2024,
            sha256: "ab".repeat(32),
            bytes: 200_759,
        }]);
        round_trip(&LibraryChanges {
            head: 7,
            changes: Some(vec![
                LibraryChange {
                    seq: 6,
                    event: library::LibraryEvent::Saved {
                        entry: library_entry(),
                    },
                },
                LibraryChange {
                    seq: 7,
                    event: library::LibraryEvent::Deleted { id: lid(1) },
                },
            ]),
        });
        round_trip(&LibraryChanges {
            head: 9000,
            changes: None,
        });
        round_trip(&vec![ImportInfo {
            id: beholder_core::ImportId(uuid::Uuid::from_u128(7)),
            actor: beholder_core::UserId(uuid::Uuid::from_u128(1)),
            actor_name: "Alice".into(),
            ts: beholder_core::UnixMillis(1_700_000_000_000),
            entries: 3200,
            undone: true,
            kept: 2,
        }]);
        round_trip(&ImageUploaded {
            hash: ImageHash([5; 32]),
        });
        for e in [
            ImageError::TooLarge,
            ImageError::TooManyPixels,
            ImageError::Unsupported,
            ImageError::Unauthorized,
            ImageError::RateLimited,
        ] {
            round_trip(&e);
        }
    }

    #[test]
    fn small_frames_stay_uncompressed_and_tiny() {
        let ping = encode(&ClientMsg::Ping { t: 1_000_000 }).unwrap();
        assert_eq!(ping[0], 0);
        assert!(ping.len() <= 6, "ping is {} bytes", ping.len());
    }

    #[test]
    fn large_frames_are_compressed() {
        let msg = ServerMsg::Snapshot {
            seq: Seq(1),
            campaign: campaign(100),
        };
        let raw = postcard::to_stdvec(&msg).unwrap();
        assert!(raw.len() > COMPRESS_THRESHOLD);
        let frame = encode(&msg).unwrap();
        assert_eq!(frame[0], FLAG_ZSTD);
        assert!(frame.len() < raw.len());
        assert_eq!(decode::<ServerMsg>(&frame).unwrap(), msg);
    }

    #[test]
    fn bad_frames_are_rejected() {
        assert!(matches!(decode::<ClientMsg>(&[]), Err(CodecError::Empty)));
        assert!(matches!(
            decode::<ClientMsg>(&[0x80, 0]),
            Err(CodecError::UnknownFlags(0x80))
        ));
        assert!(matches!(
            decode::<ClientMsg>(&[0, 0xff, 0xff]),
            Err(CodecError::Postcard(_))
        ));
        let bomb = zstd::bulk::compress(&vec![0u8; MAX_FRAME_BYTES + 1], 3).unwrap();
        let mut frame = vec![FLAG_ZSTD];
        frame.extend_from_slice(&bomb);
        assert!(matches!(
            decode::<ClientMsg>(&frame),
            Err(CodecError::TooLarge)
        ));
    }

    #[test]
    fn invalid_values_fail_to_decode() {
        #[derive(Serialize)]
        enum FakeKind {
            CreateCampaign {
                campaign_id: CampaignId,
                title: String,
            },
        }
        #[derive(Serialize)]
        struct FakeCommand {
            id: CommandId,
            kind: FakeKind,
        }
        #[derive(Serialize)]
        enum FakeClientMsg {
            _Hello,
            Command(FakeCommand),
        }
        let frame = encode(&FakeClientMsg::Command(FakeCommand {
            id: cmd_id(1),
            kind: FakeKind::CreateCampaign {
                campaign_id: cid(1),
                title: "x".repeat(81),
            },
        }))
        .unwrap();
        assert!(decode::<ClientMsg>(&frame).is_err());
    }
}
