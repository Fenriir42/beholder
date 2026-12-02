# 0034: Bicorne combat in the tracker

## Context

The group chose full Bicorne combat: initiative 2d6 + Réflexes with ties broken by Observation, attacks as Combat tests against the target's Défense (contact) or Réflexes (ranged, or a surprised target) plus 3 per range, cover or visibility step, weapon damage picked by an odd, even or Triomphe result, damage soaked by scratches or by choosing light (3) and serious (6) wounds, and a scratch for everyone at the end of each round. NPCs that can't absorb damage are killed; player characters are out of the fight.

## Decision

- **`Combatant.bicorne: Option<Box<Foe>>`** holds Combat, Réflexes, Défense, Observation, a wound track and an "out" flag. NPCs keep their wounds here; for a player character the stats are a copy used for ordering, and the wounds stay on the sheet (`BicorneSheet.out` was added for the same flag). For NPCs, `hp` mirrors the free wound capacity plus one while standing, so health bands and "down" keep working.
- **Turn order:** equal initiatives are ordered by Observation. Initiative is rolled as 2d6 + Réflexes through the dice log.
- **Attacks:** `DiceOp::Bicorne` takes an optional `Attack` (encounter, target, Défense or Réflexes, steps, weapon damage). The server sets the difficulty from the target's current stats, so a client can't pick an easy number, and records the target. `BicorneRoll::damage` gives the weapon damage on a hit.
- **Damage:** `EncounterOp::Wound { damage, light, serious }` (DM only). The chosen wounds are checked first, the rest goes to scratches, then to the next free light and serious boxes. A player character's wounds are written to the sheet (`CharacterSaved`); an NPC's to the combatant.
- **End of round:** in Bicorne campaigns, `NextTurn` that starts a new round gives every combatant still standing one point of damage.
- **Secrecy:** under vague or hidden combat visibility, players don't receive NPCs' Bicorne stats or wounds, and the difficulty of an attack against an NPC is removed from their copy of the roll (`permissions::roll_for`), with matrix cases.
- **Versions:** `PROTOCOL_VERSION` is 16 and the client cache schema is 15, so development builds from before this change refuse each other instead of misreading the new layouts.
- **Storage:** encounters stored before this decode through a layout without the new field, and every layout is tried with an exact, whole-body decode.

## Alternatives

- **Typing the difficulty by hand:** simpler, but it would show NPC defences to players and let anyone choose an easy target number.
- **Keeping player-character wounds on the combatant:** two copies to keep in sync; the sheet is already where players look.
- **Automatic application of damage on a hit:** the kit lets the target choose how to soak damage, so the DM applies it with that choice.

## Consequences

- The +1 per earlier attack on the same target this round, and special actions (aim, feint, disarm…), are applied by adjusting the score or the steps by hand.
- A player character knocked out is brought back by its owner or the DM from the sheet.
