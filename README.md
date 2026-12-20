# Foilwork

An open-source, offline two-layer PCB layout editor written in Rust and compiled to WebAssembly. Download [the standalone editor](https://raw.githubusercontent.com/06Shiven/foilwork/main/index.html), save it as `index.html`, and open the file in a modern desktop browser. The package includes the editor, its footprint library, and a routed dual RC filter board. No server, account, or installation is required.

## First board

1. Open the example. Select a resistor to inspect its value and pad nets. Scroll to zoom and middle-drag to pan.
2. Choose **New**, set the board dimensions in millimetres, and apply. Select a library footprint, then click on the board to place it. Each new pad receives a unique net.
3. Use **Select** to choose a footprint. Assign the same net name to pads that should connect, then click **Apply**. Airwires show disconnected groups. Drag components to move them and press **R** to rotate. Existing tracks stay in place.
4. Choose **Route**, click a pad, and click bends or the destination pad. Starting on a pad selects its net. Turn off 45° routing for straight segments. Press **Esc** to finish an open route. To change layers, end the segment, place a via on the same net, switch the active layer, and start a new route at the via.
5. Check the inspector and design-check panel. Save a portable project with **Save project**. Browser storage also keeps the last edited board where available.
6. Open **Export** to download individual files or the complete ZIP.

## Features

- Two copper layers, rectangular outline, configurable board size, width, clearance, grid and via dimensions.
- Eight generic surface-mount footprints include R and C in imperial 0603, 0805 and 1206, SOIC-8 narrow and SOT-23. Select front or back copper before placement. Back-side pin positions mirror in the top view. Route on the pad’s side and use a via to reach the other layer.
- Ten generic through-hole footprints spanning resistors, capacitors, diodes, LEDs, headers, DIP packages, and a test point. Verify the footprint dimensions against the intended part.
- Pad-centre snapping, 45° and arbitrary-angle manual routing, plating across layers, track and via selection, movement and deletion.
- Component references, values, per-pad net assignment, layer visibility, airwires, pan, zoom, fit, measurement, and 64-step undo/redo.
- Copper edge and inter-net clearance checks, shorts and disconnected copper islands. The geometry model treats traces as capsules with circular through-hole lands and vias and obround SMD lands. A sweep on the X axis narrows candidate pairs.
- Versioned JSON project files. Invalid loads and edits leave the current board intact.

## Export contents

| File | Contents |
| --- | --- |
| front.gtl / back.gbl | Front and back copper, metric Gerber |
| front.gts / back.gbs | Solder-mask openings, 0.05 mm radial expansion including vias |
| front.gtp / back.gbp | 1:1 paste stencil openings on each side populated with SMD parts |
| outline.gko | Closed rectangular board profile |
| plated.drl | Metric Excellon plated drills with explicit decimal coordinates |
| assembly.csv | Reference, value, footprint, position, rotation and mounting side |
| preview.svg | Scalable assembly preview including reference labels |

The editing origin is the top-left corner. Gerber and drill exports use the bottom-left corner and share the same orientation across layers. CSV positions follow the editor. Reference labels and body outlines appear in the assembly preview. This version does not generate fabrication silkscreen.

## Build and test

Install stable Rust, its WebAssembly target, and Python 3.8 or newer. Run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
python build.py
```

Open the generated `index.html` directly. On systems where Python is installed as `python3`, use `python3 build.py`. To exercise the shipped WebAssembly binary and ZIP generator with Node.js 20 or newer, run `node smoke.mjs`.

## Source guide

| File | Responsibility |
| --- | --- |
| board.rs | Project schema, footprint definitions, validation and example |
| lib.rs | Transactional edits, history, WASM message interface and unit tests |
| checks.rs | Copper geometry, clearance and connectivity analysis |
| output.rs | Board drawing, Gerber, drill, assembly and SVG output |
| workspace.html / editor.css | Workspace structure and appearance |
| browser.js | Pointer and keyboard bindings, file I/O, storage and ZIP packaging |
| build.py | Standalone HTML packaging |

## Scope and contributions

This early release supports up to 500 components and 5,000 combined tracks and vias per project. Dense boards can slow down whole-board checking and rendering. The present rule set covers copper connectivity and clearance. Schematic capture, arbitrary board outlines, copper pours, differential pairs, drill-spacing rules, manufacturer-specific checks and KiCad interchange are future work. Inspect exports in an independent CAM viewer and verify all fabrication rules before ordering hardware.

For a bug report, include your browser, a minimal project file and the action that reproduces it. For a footprint contribution, include dimensioned pad positions, hole sizes and a manufacturer drawing. Run the Rust tests and regenerate the standalone editor when changing the source.

Released under the [MIT License](LICENSE).
