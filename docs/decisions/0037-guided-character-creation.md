# 0037: Guided character creation

## Context

The group asked for a semi-automatic character creator for both systems before 1.0. The sheet is "assisted, not a rules engine" (SPEC §5.1), and the compendium holds SRD 5.2 classes, species and backgrounds as Markdown text with a fixed layout ("**Ability Scores** INT, WIS, CHA", "**Speed** 30 feet").

## Decision

- **Rules in core (`creation`):** the standard array, the 27-point buy, each SRD class's saving throws and skill list, level-1 HP, and hints read from entry text: a background's abilities, skills and origin feat, and a species' speed. Hit die and spellcasting come from the existing `class_defaults`.
- **One creation path:** the creator builds a whole `Character` in the interface and the shell submits it like an imported file: one `Create` command, then one command per change (`character_create_full`, sharing its code with `character_import`). No new protocol message, and each command is deduplicated and survives a disconnect as usual.
- **Semi-automatic:** everything filled in can be changed on the review step or on the sheet afterwards. Equipment, spells and the subclass are left to the sheet and the level-up wizard.
- **Bicorne:** the available kit has no creation rules, so the Bicorne creator is a guided form for the same sheet that checks bounds, not totals.

## Alternatives

- **A `CreateFull` protocol message:** one round trip instead of about 45 small commands, but a protocol change and a second validation path for the same result.
- **Structured class data in the bundle:** more reliable than reading text, but it means regenerating the bundles and changing their format; the text hints cover the SRD and fall back to "fill it in on the sheet".

## Consequences

- Classes and backgrounds from other sources get the defaults (d8, no saves) when their names or text don't match; the review step shows it.
- About 45 commands per creation on a slow link, queued in the outbox like any other edit.
