# 0030: Map elements and room battle maps

## Context

After the first exploration maps (ADR-0029), the group asked for chests and traps on the map, and for a way to go from a room to its battle map.

## Decision

- **Elements:** a `Cell` carries an optional `Element`: a kind (chest, trap, lever, statue, altar, light, point of interest), a label of up to 24 bytes and a hidden flag.
  - The label is a fixed-size `ElementLabel`, so `Cell` stays `Copy` and cheap to move around.
  - Redrawing a cell keeps its element.
  - `MapOp::Element` sets or removes one.
- **Element rules:**
  - Players never receive hidden elements. `map_for`, and the per-player `CellsSet`, strip them, so a hidden trap stays invisible on a visible corridor.
  - Only the DM hides elements. Players can't replace or remove a hidden element, or erase its cell.
- **Room links:** a `Room` carries an optional `encounter`, set with `MapOp::LinkRoom` (DM only). The id is stripped from what players receive.
- **Battle map from a room:** `explore::room_battle_map` is pure and tested. It lays the room out at 1–4 battle squares per cell, padded by one cell:
  - walls are merged into strips;
  - a doorway stays floor, and a door adds a closed-door object;
  - elements map to battle-map objects, and a trap becomes a hazard with the same hidden flag.

  The interface sends it as one `EncounterOp::Build` (create with size and shapes, appended), then links the room. A layout over 200 squares or 500 shapes is refused, and the interface suggests a smaller scale.
- **Navigation:** **Open in Combat** selects the linked encounter in the Combat section.
- **Versions:** `Cell` and `Room` changed layout, so `PROTOCOL_VERSION` is 12 and the client cache schema is 11. The server reads maps stored by protocol 11 through a legacy struct. `new_ids` now hands out up to 500 ids at once, for room layouts.

## Alternatives

- **A separate element list per map:** several elements per cell, but more bookkeeping and another filter. One per cell matches how dungeon maps are read.
- **Building the encounter with many commands** (create, resize, then one shape at a time): no new op, but dozens of commands over slow links, and a half-built map if the connection drops.
- **Converting walls edge by edge** onto the battle grid: battle-map walls fill squares, so the room is laid out with a ring of wall squares instead.

## Consequences

- Rebuilding a room's battle map makes a new encounter; edits made on the old one aren't carried over.
- Only one element per cell. Two things on the same spot need a note.
