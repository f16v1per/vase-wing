# Guide for AI agents

`vase_convert.py` turns a solid wing or tail panel (STL or 3MF, millimetres) into a solid that prints as one continuous line in spiral vase mode. It adds the crossing ribs, joins spar tubes and pockets to the skin, and checks every layer.

**Run the script. Do not read the mesh, or rebuild this geometry yourself.** Each command prints one JSON object.

## Use it when

- The part is one closed, solid wing or tail panel, without modelled infill, ribs, or hollow skin.
- It can print standing on end, with the span pointing up. If it already stands on end, it is printed the way it came in.
- Print the output the way the converter stands it. Turning it over in the slicer puts the filled bottom layer near the top, where it prints as a false top, and turns the rib overhangs upside down. To print the other end down, convert again with `--up`.

Do not use it for fuselages, or for parts that are already hollow. STEP files must be exported to STL or 3MF first.

## Commands

Keep `vase_convert.py` and `vase_wing.py` in the same folder. With `uv`, the packages install themselves:

```text
uv run vase_convert.py inspect wing.stl
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --preview
uv run vase_convert.py preview wing_vase.3mf
```

Without `uv`: `pip install numpy shapely trimesh manifold3d scipy matplotlib`, then use `python` in place of `uv run`.

A 225 mm panel takes roughly 25 to 45 seconds to convert. `inspect` takes a few seconds. Convert directly if the part is clearly a wing panel.

| Option | Default | Meaning |
|---|---|---|
| `--rib-spacing MM [MM]` | 50 | Distance between ribs along the chord. The gap square to the ribs is this times cos(angle): 35.4 mm at 50 and 45 degrees. Larger is lighter |
| `--rib-angle DEG [DEG]` | 45 -45 | Angle from the span, up to 89. Steep ribs shift far from one layer to the next: whether they print is the user's call. One value makes one set of ribs, a / pattern instead of an X. One set has no crossings, so its ribs are solid |
| `--rib-start-z MM`, `--rib-end-z MM` | 0, 0 | Print heights where the ribs begin and stop. 0 and 0 run them the full height. Ribs that begin above the bed grow out of the skin at `--rib-overhang-limit`, 65 degrees by default. Tube joins and the closed top are not affected |
| `--rib-strip MM` | 2 | Rib kept along the skin beside the lightening holes |
| `--solid-ribs` | off | No lightening holes |
| `--hole-shape SHAPE` | straight | Edge of the lightening holes: `straight` (45 degrees), `arc` or `parabola`. A curve runs from the full-depth zone at each crossing down to the strip halfway between them. Where its upper side would be steeper than `--rib-overhang-limit`, it becomes a straight line |
| `--rib-overhang-limit DEG` | 65 | Degrees from vertical that a rib may lean out as it grows: the upper side of each hole, and ribs growing out of the skin. Up to 90, which means no limit. Raised from 45 in 0.6.0, after steep overhangs printed well for the author |
| `--rib-return-coefficient C` | 0.5 | How quickly a rib returns to the skin after a crossing. Straight holes lean at C × 90 degrees: 0.5 is 45, 1 is at once, 0 gives solid ribs. Arc and parabola holes are squeezed or stretched by the same amount: 0.5 keeps the curve, higher reaches the strip sooner, lower stops short of it. The upper side still keeps to `--rib-overhang-limit`. Not sliced or printed |
| `--contact-length MM` | 3 | Height around each crossing where the ribs stay full depth. Larger is stiffer and heavier |
| `--one-sided-ribs` | off | Each rib grows from one skin, the one the spar holes open through (`--seam-side`), and reaches across to touch the other. Past a hole in its way, the far skin gets its own half |
| `--stringers-per-bay N` | 1 | Stiffeners along the span on both skins, spaced evenly in each bay between neighbouring rib crossings, each from rib to rib. In-line ones join into one. 0 is none. They must stay at least 3 mm apart. Not sliced or printed |
| `--stringer-direction DIR` | span | `span` runs stringers straight along the span; `ribs` runs them parallel to each set of ribs, halfway between its ribs at 1 per bay, so the two sets cross in the middle of each diamond. More crossings mean more short openings in the skin |
| `--stringer-position WHERE` | intersection | Stringers along the span only. `bay` centres them between neighbouring rib crossings; `intersection` puts them in line with the crossings, centred on each diamond between ribs |
| `--stringer-height MM` | 1.5 | How far each stringer reaches in from the skin, 0.5 to 20. They are left out where the two skins' stringers would meet |
| `--stringer-zigzag` | off | Stringers weave from side to side like the spar seams, all in step. The zigzag never leans past `--rib-overhang-limit`: parallel to the ribs it gets only what the ribs' lean leaves, and at 45 degree ribs with a 45 degree limit it is refused |
| `--stringer-zigzag-width MM` | 2 | Side-to-side width of that zigzag, 0.6 up to the gap between stringers |
| `--seam-zigzag PART` | 0.25 | Tube seams weave side to side by this part of the hole width, so they cannot unzip. Up to 0.5. The two seams of a hole weave a quarter wave apart. 0 keeps them straight |
| `--seam-side SIDE` | nearest | Skin the spar holes and pockets open through: `nearest` (the skin they sit closest to, shortest seams), `bottom` or `top`. Top is the side the camber bulges toward. Symmetric sections, most tails, are refused with `bottom` or `top`. The notes name the skin used. Not sliced or printed |
| `--top-layers N` | 3 | 0 leaves the ends open. Close upward-facing ends with N layers of the same single line: the first runs skin to skin, then +45 and -45 degrees in turn. Holes stay open. 3 and 4 have been sliced, not printed. Use the slicer's layer height |
| `--bottom-layers N` | 3 | Solid bottom layers the slicer will print. The last one is filled by the line itself, with a small loose patch at the wing's edge, so the slicer starts every later layer at that edge. Without it a start can ride along a rib and hop half way round the loop, which prints as a one-layer gap. The 3MF stores N. If the file is imported as geometry, or is an STL, set N in the slicer by hand. 0 turns this off |
| `--stagger` | off | If both rib spacings are equal, widen the second by up to 15% so the ribs do not all cross on one layer, which once printed as a weak line. Off by default since 0.6.0. `--no-stagger` is still accepted and wins over `--stagger` |
| `--up` | auto | CAD direction that points up in the print. Write negatives as `--up=-x`. auto keeps a part that already stands on end the way it came in, even upside down. Only one lying down is stood up, larger end on the bed |
| `--layer-height`, `--line-width` | 0.2, 0.45 | Match the slicer profile |
| `--slit MM` | 0.11 | Gap between the two lines of a rib. 0.02 is recommended and has worked well for the author. It puts the lines closer together, but needs a slice gap closing radius of 0.004 or the ribs vanish. A 3MF stores that value, and Bambu Studio and OrcaSlicer use it if the file is opened as a project, not imported as geometry. For an STL, set it by hand |
| `--original-coords` | off | Keep the CAD position, for checking fit in an assembly |
| `--preview` | off | Save a PNG with the rib layout and three nozzle paths |
| `--no-tie` | off | Refuse a panel that splits into pieces instead of tying it together |
| `--force` | off | Replace an existing output file |

`docs/presets.md` has ready configurations, from featherweight to maximum strength, each with its converter options. Suggest one when the user asks for a lighter or stronger wing.

## Reading the result

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | Converted, and every layer is one line | Pass on `notes` and `slicer` to the user |
| 2 | This part or setting does not work | Follow `try`. If it still fails after two attempts, show the user `reason` |
| 1 | Wrong input, or an internal error | Correct the input named in `reason` |

Always tell the user about these `notes`:

- **CUT OFF AFTER PRINTING**: a strip was added to hold separate pieces together. It is not part of the wing.
- **Walls that start over air**: short lengths that may sag. Give the heights so they can check the slicer preview.

`estimated_weight_g` covers the walls only. The solid bottom layers, brim, and purge are extra.

## Slicer settings

Spiral vase on, the same number of bottom layers as `--bottom-layers` (3), no supports, and the layer height and line width used here. Do not also select the Vase Wing plugin: the ribs are already in the model.

## Limits

- The output is a mesh. Make design changes in the original CAD model, then convert again.
- A slot under 0.3 mm wide just behind the skin is kept on purpose, as a double wall. Do not remove it from the model.
- A panel that splits into pieces and joins again across more than 10 mm, or splits twice, is refused.
- The check covers the nozzle path, not strength. One wing has been printed with an earlier version: it came out complete, but its straight spar seams split easily and it had weak lines at the rib crossings. The zigzag seams and staggered ribs meant to fix this have only been sliced, and staggering is now off by default, so recommend a short test section first.

## Changing this repository

- `vase_wing.py` is both the OrcaSlicer plugin and the planner that `vase_convert.py` imports. It must stay one file that OrcaSlicer can install, using only `numpy` and `shapely`.
- Raise the version in its header with every change to its behaviour.
- After a change that alters the ribs, seams or layers, run `uv run docs/make_setting_images.py` to redraw the pictures in `docs/settings.md`, and check that their captions still match. It takes about 20 minutes.
- Run `uv run tests/test_vase_wing.py`. It covers the geometry, not the slicers, so also slice a real wing in Bambu Studio and OrcaSlicer, and look for travel moves above the bottom layers.
- Say plainly what has been sliced, printed, or neither. Do not commit wings that belong to someone else.
