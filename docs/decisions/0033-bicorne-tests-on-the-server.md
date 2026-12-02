# 0033: Bicorne tests rolled and adjusted by the server

## Context

A Bicorne test is not a single roll. The player rolls 2 to 6 d6, then changes dice: rerolls from traits, turns from specialisations, and Filouterie spent to cancel, reroll or turn a die (or reroll everything). The GM can force a reroll for a negative trait (the player gains Filouterie) and spend the Filouterie players gave up to move a die by one face per point. Doubles are subtracted, a checked wound box adds a virtual die that only counts for doubles on physical tests, and a negative total is a Bérézina whose consequences the player may assume for a point of Filouterie. The group chose server-applied changes, logged, with Filouterie spent from the sheet automatically.

## Decision

- **Rules in core:** `bicorne::BicorneRoll` holds the dice, the score, the difficulty, the wound die and a log of steps (who, what, the faces after). `BicorneRoll::adjust` checks each change against the sheet (the trait or specialisation exists, each is used once per test, turns go to adjacent faces only) and returns its cost: free, 1 Filouterie, +1 Filouterie, or N points from the GM pool. Scoring and the verdict (Bérézina, failure, success, Triomphe at difficulty + 6) are pure functions.
- **Stored as a roll:** `RollRecord.bicorne` (last field) carries the test, so the dice log, its 50-roll limit and the secret-roll filtering stay as they are. `outcome` mirrors the current dice for older views.
- **Commands:** `DiceOp::Bicorne` starts a test (only in Bicorne campaigns, and only with a character the roller may edit); `DiceOp::BicorneAdjust` changes one. The server draws every die, emits `RollAdjusted` with the whole record, and applies the cost in the same command: the character's Filouterie (`CharacterSaved`) and the campaign's `gm_pool` (`PoolChanged`, new column).
- **Permissions:** the roller and the DM adjust a test; only the DM forces negative-trait rerolls and spends the pool (`permissions::can_adjust_roll`, with a matrix case). A test hidden from a player can't be adjusted by them.
- **Wound die:** taken from the sheet when the test starts, and only when the roller marks it physical.

## Alternatives

- **Client-side adjustments with the final result sent:** simpler, but nothing would stop a modified client from turning dice for free, and the GM would lose the log.
- **A separate Bicorne log:** duplicates storage, ordering, visibility and sync for no gain.
- **Asking the player to pay Filouterie by editing the sheet:** easy to forget; the user asked for it to be automatic.

## Consequences

- Each adjustment is one small command (a few hundred bytes back), which suits slow links.
- Adjusting is possible as long as the test is in the last 50 rolls; there is no explicit "done".
- Old rolls are read with a trailing `None` appended, as for characters (ADR-0032).
