# 0029: Exploration maps

## Context

The player who maps the group's explorations, and the DM, asked for a dungeon map that grows as the group explores. They wanted:

- an orthogonal grid without edges, with corridors of every shape and rooms of any outline;
- floors going up and down without limit, with stairs linked automatically between floors, one-way or two-way;
- notes per room, with a public note, a DM note and personal notes per player.

The user chose these options:

- everyone in the campaign edits shared maps;
- corridor shapes follow their neighbours, with manual overrides;
- notes live on the map rather than in the campaign notes;
- maps are shared or DM-only, with hidden parts the DM can reveal.

## Decision

- **Model (`core::explore`):** an `ExploreMap` holds its metadata (name, shared, owner), rooms, cells and notes.
  - A `Cell` has a floor, coordinates, a kind (corridor, room, or stairs to a floor with a `Way`), four `Edge` overrides and a hidden flag.
  - Cells are sparse, so the grid has no edges. Coordinates are bounded at ±1,000,000.
  - `FloorIndex::edge` resolves each side symmetrically, so both cells sharing a side always draw it the same way.
  - The order is: an override on either side wins; same room is open; two rooms are a wall; corridor and stairs are open; a corridor opens into a room only when the cell behind it, away from the room, is also corridor.
- **Commands and events:**
  - `MapOp` covers create, rename, share, delete, corridor, room, erase, edge, stairs, hide, hide room, rename room and note.
  - It produces small, targeted events: `MapSaved`, `MapDeleted`, `CellsSet`, `CellsCleared`, `RoomSaved`, `RoomDeleted`, `MapNoteSaved`.
  - Stairs and their other end are written and erased together. A room that loses its last cell is deleted with its notes.
  - Limits: 50 maps, 20,000 cells per map, 2,000 cells per command, 5,000 notes of 4,000 characters.
  - The server stores each map as one postcard body (migration 0010), like encounters.
- **Permissions:**
  - `permissions::map_for` gives players only shared maps, without hidden cells or rooms, and only the notes they may read on visible anchors.
  - `check_map_op` lets players draw on shared maps. They can't touch hidden cells, including the hidden other end of stairs, can't draw hidden, and can't share, hide or reveal. Only a map's owner (or the DM) renames or deletes it. Players write public notes and their own personal note.
  - The DM writes every note, including any player's personal note.
- **Per-player events:** most map events go to players unchanged. When an event hides something, or makes visible something that carries notes, players get `MapReplaced`: a filtered copy of that one map, never stored.
  - Unsharing a map reaches players as `MapDeleted`.
- **Versions:** the campaign snapshot gained `maps`, so `PROTOCOL_VERSION` is 11 and the client cache schema is 10.
- **Interface:** a Maps section with an SVG canvas that draws only the visible cells.
  - You pan by dragging (move tool or middle button) and zoom with buttons.
  - Selection is a click, a rectangle or Ctrl-click.
  - A floor panel, and a side panel with the selected room or cell's name, wall and door overrides, stairs travel and notes.

## Alternatives

- **Choosing each corridor shape from a palette:** exactly what was first described, but many more clicks. Auto-shaping with overrides gives the same result.
- **Reusing campaign notes:** they already had audiences, but the user preferred notes bound to the map.
- **Storing cells in their own table:** cheaper writes for very large maps, but a second storage pattern. Maps stay small next to their 20,000-cell cap.
- **One event per whole map:** simpler filtering, but every stroke would resend the map over slow links.

## Consequences

- Revealing a single hidden cell that has notes sends players the whole map once. Hiding and revealing are rare DM actions.
- Free-form elements (chests, traps), linking rooms to battle-map encounters, and export or printing are left for later.
