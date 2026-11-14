# 0031: Fog of war on exploration maps

## Context

The group wanted fog of war on maps the DM prepares in advance: everything starts unknown, and the DM reveals it as the group explores. Exploration maps already hide and reveal cells and rooms (ADR-0029), with the server keeping hidden parts away from players. The user chose fog on exploration maps, revealed by the DM by hand rather than following a party marker.

## Decision

- **`MapMeta.fog`:** set with `MapOp::Fog` (DM only). With it on, the DM's "Draw hidden" starts ticked, so new drawing begins under the fog. The flag only changes the DM's defaults and view; what players get still depends only on hidden flags.
- **`MapOp::Cover { hidden }`** (DM only): hides or reveals every cell and room of the map, on every floor, in one command. It emits only the cells and rooms whose flag actually changes.
- **Brushes:** in the interface, **Reveal** and **Cover** apply to the cells dragged over when the drag ends. Room cells become one `HideRoom` per room, so a room is revealed whole with its notes; corridor and stairs cells become one `Hide`.
- **DM view:** hidden cells keep their dashed outline and get a dark overlay when fog is on.
- **Players:** nothing changes. They receive only revealed parts, and when something is revealed with notes they get the filtered map (ADR-0029). Unexplored space is the plain background.
- **Versions:** `MapMeta` changed layout, so `PROTOCOL_VERSION` is 13 and the client cache schema is 12. The server reads maps stored by protocols 11 and 12.

## Alternatives

- **Auto-reveal from a party marker:** less clicking for the DM, but a position to keep in sync, and a radius that rarely matches what the characters can see. Left for later if wanted.
- **A separate fog layer, distinct from hidden flags:** two ways to hide the same thing, and two filters to keep correct.
- **Showing players a "fogged" outline of unexplored cells:** it would leak the map's shape.

## Consequences

- Revealing a room that has public notes sends players the filtered map once, as any reveal with notes does.
- Covering a big map at once is one large command, bounded by the 20,000-cell map limit.
