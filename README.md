# Snap-Fit Generator for SolidCraft

[Русская версия](README.ru.md) · [Download the latest release](https://github.com/exotsk/solidcraft-snap-fit-generator/releases/latest)

Create enclosure snaps, matching lids, PCB mounts and vent patterns directly in [SolidCraft](https://docs.solidcraft.io/). A separate Geometry Selector plugin selects similar model geometry for any modeling operation. Commands appear in **Model → Plugins**.

![A generated snap-fit enclosure with a flush lid](docs/snap-fit-lid.png)

## Commands

| Command | What it creates |
| --- | --- |
| ![](snap-fit-generator/icons/snap-fit.svg) **snap-fit** | Cantilever snaps and matching pockets. In Auto mode, an open rectangular shell gets a flush, butt-joint lid with snaps and guide pins. |
| ![](snap-fit-generator/icons/annular-snap.svg) **annular-snap** | A ring snap for cylindrical parts. |
| ![](snap-fit-generator/icons/snap-pin.svg) **snap-pin** | A separate split fork pin for a mating hole. |
| ![](snap-fit-generator/icons/pcb-post.svg) **pcb-post** | Snap posts or screw standoffs for a PCB. The screw-standoff defaults are a 2 mm hole, 3.6 mm outer diameter and 10 mm height. |
| ![](snap-fit-generator/icons/lid-shell.svg) **lid-shell** | A snap lid with an insertion skirt for an open rectangular shell. |
| ![](snap-fit-generator/icons/vent-field.svg) **vent-field** | Patterned cuts inside a closed sketch region, with grid, contour, Poisson, variable-size, and between-guides distributions. |
| ![](geometry-selector/icons/select-similar.svg) **select-similar** | Select similar faces or edges across one or all bodies for any modeling command. |
| ![](geometry-selector/icons/select-contour.svg) **select-contour** | Select a closed edge loop or the boundary of a face. |

## Install

1. Download **`snap-fit-generator.zip`** and, if you want general selection, **`geometry-selector.zip`** from [Releases](https://github.com/exotsk/solidcraft-snap-fit-generator/releases). Use the release ZIPs, not GitHub’s “Source code” archive.
2. In SolidCraft, open **Preferences → Plugins → Install plugin…** and install each ZIP separately.
3. Approve SolidCraft command access. The buttons appear under **Model → Plugins**. If an updated icon is not visible yet, reopen the design or restart SolidCraft.

The plugin edits the open design. Try it on a copy first and check fit and print orientation on a small test print; clearances depend on material and printer calibration.

## Quick starts

### Flush snap-fit lid

Create a rectangular shell with an open top. Run **snap-fit**, select the shell body or its top rim, and leave **Mode = auto**. Adjust wall thickness, lid height, snap width, clearance and guide pins before applying. This mode creates two bodies that meet at the shell rim.

For a lid that inserts into the shell instead, run **lid-shell**. Select the open shell body or a top opening edge, then set insertion depth, skirt thickness and fit clearance.

### PCB screw standoff

Run **pcb-post** and choose **Post type = screw_standoff**. Select the base body and mounting point(s). Set screw hole diameter, post diameter and height; the starting values are **2 / 3.6 / 10 mm**.

### Vent field

Draw a **closed sketch** on the wall and finish the sketch. Run **vent-field**, select the target body and a sketch profile. You can also enter the sketch name; when left blank, the most recent sketch is used. Set pattern, distribution, hole size, minimum web, edge margin, density, and cut depth or **Through wall**. The cut is limited to 120 holes per run. The contour supports lines, arcs, circles and ellipses.

Distributions include `contour`, `poisson`, `blue_noise` (variable hole sizes and an X-direction size gradient), and `between_guides`. The last mode needs two open curves from the same sketch; select them in **Two guide curves** or provide their IDs in `guide_a` and `guide_b`. **Trim holes to contour** keeps partial holes at the edge of a convex sketch region. Use whole holes for concave regions. Voronoi defines its own layout and requires `grid`.

For an upright wall, enable **Vertical FDM limits**. This requires a web at least nozzle diameter × minimum web lines (defaults: 0.4 × 4 = 1.6 mm) and skips openings wider than the maximum horizontal span (default 5 mm). These are geometric limits, not a strength guarantee; inspect sliced layers and print orientation before fabrication.

![Hexagonal vent field cut inside a rectangular sketch](docs/vent-field.png)

### General geometry selection

Install `geometry-selector.zip` separately. **select-similar** takes one or more sample faces or edges, a size tolerance, and a search scope; **Exclude** removes unwanted matches. The result is a normal SolidCraft selection usable by other tools. **select-contour** selects an edge loop or a face boundary, optionally including inner loops.

## Build and test

Requirements: Rust with `wasm32-unknown-unknown`, `wasm-tools`, Python 3, and `solidcraft-cli` for validation.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-tools --locked
./scripts/build-release.sh
```

The script runs Rust tests, builds both WebAssembly components, packages both ZIPs in `dist/`, and runs `plugin check` plus all plugin cases when `solidcraft-cli` is available. To run the host tests alone:

```bash
solidcraft-cli plugin test snap-fit-generator --require-cases --json
solidcraft-cli plugin test geometry-selector --require-cases --json
```

Package sources are in `snap-fit-generator/` and `geometry-selector/`; Rust crates and SolidCraft WIT files are in the matching `-src/` directories. Release ZIPs contain only the manifest, component and icons.

## Releases

Git tags `v*` trigger the [release workflow](.github/workflows/release.yml), which builds both components and attaches both ZIPs to a GitHub Release. Before tagging, run `./scripts/build-release.sh` with a matching SolidCraft CLI and update the versions in the manifests and crates.

## Credits and license

Inspired by [dwragon/Fusion360SnapFitGenerator](https://github.com/dwragon/Fusion360SnapFitGenerator), a Fusion 360 add-in. This is a separate SolidCraft plugin with its own implementation and interface. Licensed under [MPL-2.0](LICENSE).

The new distributions and general selector were independently implemented from published feature descriptions of [Perfora](https://github.com/4FusionLab/Perfora) and [Selectra](https://github.com/4FusionLab/Selectra); no source code from those projects is included.
