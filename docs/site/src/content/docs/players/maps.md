---
title: Exploration maps
description: Draw dungeons and towns as you explore them, floor by floor, with notes for everyone, for the DM, or just for you.
sidebar:
  order: 7
---

Open **Maps** in the campaign sidebar. A campaign can have several maps, one per dungeon or town. Pick one in the **Map** list, or type a name and click **New map**.

Anyone can draw on a map shared with the party. The DM can also keep a map **DM only**, to prepare an area in advance, and share it later. The map's creator and the DM can rename or delete it.

## Moving around

The grid has no edges. Use **Move view** and drag, or drag with the middle mouse button, to look around; **+** and **−** zoom.

## Drawing

1. Select cells: click one, drag over a rectangle, or Ctrl-click (or Shift-click) to add cells one by one, for rooms that aren't rectangles.
2. Click what they should become:
   - **Corridor:** the cells connect to their corridor neighbours by themselves, so straight runs, bends, T junctions, dead ends and crossings appear on their own.
   - **Room:** the selection becomes one room, with walls around its outline. Type its name first if you like. A corridor that leads straight into a room opens into it; a corridor running along its wall stays outside.
   - **Erase** removes the cells.

To change one side of a cell, select that cell alone and open **Walls and doors**: each side can be **Automatic**, **Open**, **Door** or **Wall**, and the cell next to it follows.

## Floors and stairs

The floor panel on the left shows the ground floor and every floor that has something drawn; **▲** and **▼** go up and down as far as you want.

To add stairs, select one cell, type the floor they lead to in **To floor**, choose the **Direction** (both ways, or one way in either direction), and click **Stairs**. The matching stairs appear on that floor, at the same place, linked to these. Select stairs and click **Go there** to jump to the other floor. Erasing one end removes both.

## Elements

Select one cell and use **Element** in the side panel: choose a chest, trap, lever, statue, altar, light source or point of interest, give it a short label if you like, and click **Place**. **Remove element** takes it off. Each cell holds one element, drawn as a small symbol, and redrawing the cell keeps it.

The DM can tick **Hidden from players** before placing an element; a trap starts hidden. Players never see a hidden element, and can't replace it or erase its cell.

## Notes

Select a room (any of its cells) or a corridor cell to see its notes in the side panel:

- **Public note:** everyone who sees the map reads and edits it.
- **DM note:** only the DM sees it.
- **My note:** only you and the DM. The DM sees one per player, which is how they tell you something the others shouldn't know.

## Battle maps from rooms (DM)

Select a room. Under **Battle map**, the DM can:

- **Linked encounter:** link the room to an encounter already prepared in Combat.
- **Create from this room:** make a new encounter whose battle map is this room, with walls around it, doors where corridors come in, and its elements as objects (a hidden trap becomes a hidden hazard). **Scale** sets how many battle squares one map cell becomes (2 by default, so a map cell is 10 ft).
- **Open in Combat:** go straight to the linked encounter.

Players don't see which encounter a room is linked to.

## Fog of war (DM)

For a map you prepare in advance, tick **Fog of war**. From then on, what you draw starts hidden, and hidden parts show under a dark layer for you. Then, as the group explores:

- **Reveal**: pick this tool and drag over cells. Touch any cell of a room and the whole room appears, with its public notes.
- **Cover**: the same, to hide again.
- **Cover all** and **Reveal all** act on the whole map, every floor.

Players only ever see what you revealed; the rest is plain darkness, so they can't tell how big the map is.

## What the DM can hide

On a shared map, the DM can **Hide** cells or a whole room and **Reveal** them later, as the group gets there. With **Draw hidden** ticked, everything the DM draws starts hidden. Players never receive hidden parts or the notes on them, and they can't draw over or erase them.

## Export and print

**Export this floor (SVG)** saves the floor you're looking at to your Downloads folder as an SVG file: walls, doors, rooms with their names, corridors, stairs with the floor they lead to, and elements with their labels, in black on white. Open it in any web browser to view or print it. You only export what you can see; the DM can tick **Include hidden parts** to keep hidden cells, rooms and traps in the file, and leaves it off to print a map for the players. Notes aren't included.
