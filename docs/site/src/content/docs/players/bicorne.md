---
title: Playing Bicorne (Empire)
description: "Run a campaign on the Bicorne system: library content, character sheets, tests with Filouterie, and combat with wound tracks."
sidebar:
  order: 11
---

Beholder can run campaigns on **Bicorne**, the system of the *Empire* role-playing game, as well as D&D 5e. The game system is chosen when the campaign is created (**Game system** in the new campaign dialog) and can't be changed afterwards.

Beholder ships no Bicorne content. The rules and weapons come from your own books, entered into the server library by your group.

## The library

A Bicorne campaign uses only the server library: the SRD and Open5e books aren't available in it, and the compendium only shows entries of the campaign's system. Two entry types are made for it:

- **Rule:** a section of the rules, tagged with its game system and a section name (Tests, Combat…).
- **Weapon (Bicorne):** damage on an odd result, an even result and a Triomphe, the optimal range, and the turns needed to reload.
- **Specialisation (Bicorne):** a specialisation and the skill it belongs to.
- **Trait (Bicorne):** a trait, marked negative or not.

The character sheet and the guided creation offer the library's specialisations and traits as one-click choices, and you can still type your own.

Add them in the library editor, or import a [library file](/docs/dev/library-format/) with `rule` and `bicorne-weapon` entries.

## The character sheet

A character created in a Bicorne campaign opens the Bicorne sheet:

- **Skills and attributes:** the eight skills (Combat, Discrétion, Érudition, Expression, Gaillardise, Observation, Rustique, Savoir-faire) and the three attributes (Réflexes, Défense, Volonté), typed as on your paper sheet. Each has a **Roll** button.
- **Specialisations,** each tied to a skill, and **traits,** which can be marked negative.
- **Filouterie:** − and + buttons and a maximum. Points spent during tests are taken from here automatically.
- **Wounds:** click a box to check or clear it. **Set up the track** lets you add and remove scratches, light wounds and serious wounds and give a box its die face, to match your sheet.
- **Anomaly:** only the DM sees it and writes it. The player reads "still to be discovered" until the DM ticks **Revealed to the player**. The server never sends the text to the player before that.

## Tests

Above the skills, choose the number of dice (2 to 6), the difficulty (or none), whether the test is **physical**, and whether it goes only to the DM. Then click **Roll** next to a skill or attribute. The server rolls the dice, subtracts doubles, keeps one die of a triple, and on a physical test adds the highest checked wound face as a die that only counts for doubles.

The test card shows the dice, the total, the difficulty and the result in words: **Bérézina** (below 0), **Failure**, **Success** or **Triomphe** (6 or more above the difficulty). Click a die to change it:

- **Reroll** with a trait (once per trait and test).
- **Turn** to an adjacent face with a specialisation (once per specialisation and test). The opposite face is never offered.
- With Filouterie: **Reroll**, **Cancel** or **Turn** the die for 1 point. **Reroll every die** also costs 1 point.
- After a Bérézina, **Assume the consequences** gives the character 1 Filouterie.

The DM can also **force a reroll** with one of the character's negative traits (the player gains 1 Filouterie), and **move a die** by spending the points players gave up, one point per face. The pool is shown on the dice page. Every change is logged on the card with who made it.

The DM's **Test without a character** form, on the dice page, rolls for NPCs with any score.

## Combat

Combat uses the same tracker and battle map as D&D, with these differences:

- **Add the party** copies each character's Combat, Réflexes, Défense and Observation. **Quick add** takes an NPC's stats and how many scratches, light and serious wounds it has.
- **Initiative** rolls 2d6 + Réflexes. On a tie, the better Observation acts first.
- **Attack** from your sheet, or from an NPC's row for the DM: pick the target, whether the attack is against **Défense** (contact) or **Réflexes** (ranged, or a surprised target), the +3 steps for range, cover and visibility, and a weapon from the library or typed damage. The server sets the difficulty from the target, so it can't be chosen by hand. When combat visibility is vague or hidden, players don't see an NPC's stats or the difficulty of an attack against it.
- **Damage:** a hit shows the weapon's damage on the test card. The DM applies it, choosing how many light (3 points) and serious (6 points) wounds the target takes; the rest goes to scratches, then to the next free boxes. A character's wounds go on their sheet.
- **End of round:** when a new round starts, everyone still standing takes a scratch.
- An NPC that can't absorb damage is out of the fight. A character is too, until the owner or the DM clicks **Back on their feet** on the sheet.

The +1 for each earlier attack on the same target this round, and special actions such as aiming or feinting, are applied by changing the score or the steps.
