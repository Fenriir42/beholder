# 0035: Game systems per campaign, with Bicorne first

## Context

The group wanted to play *Empire* (Antre Monde Éditions), which uses the Bicorne system, alongside D&D 5e. The spec had planned other systems for later and tagged every compendium source with its system. Only the discovery kit is available, and its content can't be bundled.

## Decision

- **`Campaign.system`** (`GameSystem::Dnd5e` or `Bicorne`) is chosen in `CreateCampaign` and kept: the `SystemChosen` event, a `system` column. A Bicorne campaign starts with the server library as its only source.
- **Library entry types:** `Kind::Rule` (a rules section with its system and section name) and `Kind::BicorneWeapon` (odd, even and Triomphe damage, range, reload). They are appended to `Kind` and `Facets`, so bundles and stored entries keep decoding without being regenerated.
- **Search by system:** `SearchQuery.system` filters by `Facets::system()`; the compendium of a campaign passes its system, and only the kinds of that system are offered as filters.
- **Content stays private:** the group's Empire entries are written in their own words and imported into their server; nothing is committed or shipped.
- The sheet, tests and combat are ADR-0032, ADR-0033 and ADR-0034.

## Alternatives

- **One build per system:** simpler code, but two apps to ship and keep in sync for one small group.
- **A generic, data-defined system:** the spec's homebrew-system idea. Too early: one concrete second system shows what has to be generic first.
- **Changing a campaign's system later:** sheets, rolls and combatants would have to be converted; refused instead.

## Consequences

- Adding a third system means a new `GameSystem` variant and its own sheet, test and combat parts; the library, search and filtering already follow the system.
- D&D-only screens (level-up, spell slots, monster search) are hidden in Bicorne campaigns rather than generalised.
