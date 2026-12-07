# Changelog

## 1.0.0-rc.1

First release candidate for 1.0. **The app and the server must both be updated**: this version speaks protocol 16, and older apps are asked to update.

### Exploration maps
- A new Maps screen: an infinite grid with floors, corridors, rooms, linked stairs between floors, doors, and notes on any cell.
- Hidden parts that only the DM sees until revealed, and notes each player keeps for themselves. The server filters both.
- Map elements such as chests and traps, and battle maps built from a room or linked to one.
- Fog of war, with reveal and cover brushes for the DM.
- Export a floor to SVG for printing, with or without the hidden parts (DM).

### Bicorne (*Empire*)
- A campaign is now created for D&D 5e or Bicorne. A Bicorne campaign uses only the server library, and its compendium only shows Bicorne entries.
- New library entry types: rule sections, Bicorne weapons, specialisations and traits. No Bicorne content ships with the app; your group enters it or imports a library file.
- The Bicorne sheet: eight skills, three attributes, specialisations, traits, Filouterie, a wound track you set up box by box, and an anomaly the server keeps from the player until the DM reveals it.
- Tests rolled by the server, with doubles subtracted and the wound die on physical tests. Results can be adjusted with trait rerolls, specialisation turns and Filouterie, and the GM has forced rerolls and the GM pool. Assuming a Bérézina is also supported, and every step is logged on the card.
- Combat:
  - initiative 2d6 + Réflexes, with ties going to the better Observation;
  - attacks against Défense or Réflexes, with the difficulty set by the server;
  - weapon damage by odd, even or Triomphe result;
  - wounds absorbed on the track;
  - a scratch for everyone at the end of each round.

### Character creation
- A guided creator for D&D 5e that follows your picks:
  - species options, skills and origin feats;
  - class skills, fighting styles, weapon masteries, Expertise and other level-1 choices;
  - background bonuses and feats;
  - the standard array or point buy;
  - class spells.

  Click any choice to read its compendium entry beside the steps.
- Start above level 1: the creator chains the guided level-up for each extra level.
- A guided form for Bicorne characters, with the library's specialisations and traits one click away.

### Server and operations
- `beholder-server latest-backup` streams the newest backup to stdout, so a backup can be copied out of the container image.

### Fixes and improvements
- The UI is about 25% smaller (Leptos type erasure).
- The name field when creating a character is readable again, and Bicorne campaigns no longer ask for a D&D ruleset.

### Known limitations
- Guided creation reads SRD-style text. A species, class or background found only in an imported library gets no automatic choices; fill those in on the sheet.
- Logging in with Discord is planned after 1.0.
