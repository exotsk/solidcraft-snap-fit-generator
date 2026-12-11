# Changelog

## 1.4.1

- Vent field: contour-following rows, Poisson placement, variable-size Blue Noise-style packing, and filling between two sketch guides.
- Optional trimming of partial openings to a convex zone boundary.
- Optional vertical FDM limits for minimum printable web width and horizontal opening span; default web increased to 1.6 mm.
- More complete boundary and exclusion checks for generated openings.
- Separate Geometry Selector 0.1.1 package: select similar faces/edges or a closed edge loop for general modeling work.
- Both packages are built and tested by the release scripts.

## 1.3.2

First public SolidCraft release.

- Six commands: snap-fit, annular-snap, snap-pin, pcb-post, lid-shell and vent-field.
- Flush butt-joint lid generation for open rectangular shells, with snap pockets and guide pins.
- PCB screw standoffs with configurable 2 mm default hole, 3.6 mm outer diameter and 10 mm height.
- Vent patterns inside a closed sketch region: hexagons, diamonds, straight and angled slots, and Voronoi cells.
- Distinct SolidCraft-themed SVG icons for all six commands.
- Fixed desktop vent-field selection by using the supported `profile` category.
