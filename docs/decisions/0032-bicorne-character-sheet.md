# 0032: Bicorne character sheet and the hidden anomaly

## Context

Bicorne campaigns (`Campaign.system`) need their own character sheet: eight skills, three attributes typed by hand, specialisations, traits (some negative), Filouterie with a maximum, and a wound track of scratches, light and serious wounds whose boxes may carry a die face. Only the discovery kit is available, so nothing is computed from rules the app doesn't have. *Empire* is a game of secrets: each character has an anomaly that the player discovers in play, like the character.

## Decision

- **`Character.bicorne: Option<Box<BicorneSheet>>`**, the last field of `Character`. A character created in a Bicorne campaign gets a default sheet; the server reads the campaign's system when deciding `CharacterOp::Create`. A D&D character keeps `None`, so its size and behaviour don't change.
- **One change for the sheet:** `CharacterChange::Bicorne` replaces the whole sheet but always keeps the stored anomaly, so a player's edit can never overwrite or clear it.
- **The anomaly is DM-only:** `CharacterChange::Anomaly { text, revealed }` is accepted only from the DM (`permissions::can_change_character`). Until `revealed` is set, `permissions::character_for` blanks the text for everyone but the DM, both in snapshots and in `CharacterSaved` events. Party members still only get summaries.
- **Wound track:** a list of boxes, each with a kind, an optional die face (1–6) and a checked flag, edited by hand. The default (6 scratches, light wounds 2–4, serious wounds 5–6) is a starting point to adjust; the kit doesn't give the official layout.
- **Versions:** `PROTOCOL_VERSION` is 15 and the client cache schema is 14. Characters stored before this decode with a trailing `None` appended; decoding requires the whole body to be consumed, so an older layout can't be misread.

## Alternatives

- **A separate Bicorne character type:** cleaner in theory, but it would duplicate ownership, the active character, permissions, sync and combat links for little gain.
- **Fine-grained changes per field:** less data per edit, but many more variants; whole-sheet replacement is small (a few hundred bytes). Server-applied changes for dice and combat come with those slices.
- **Hiding the anomaly only in the interface:** breaks the rule that the server filters what each client receives.

## Consequences

- Two quick edits from different devices to the same sheet resolve as last write wins.
- A player sees "still to be discovered" until the DM reveals the anomaly; the DM can edit it at any time.
