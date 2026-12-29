# Plugin guide: OrcaSlicer

The plugin converts a solid wing while OrcaSlicer slices it. Your model file is not changed. It was developed with OrcaSlicer 2.5.4, and needs a version that has **File > Plugins**.

Menu names can differ between versions. If you cannot find a setting, use OrcaSlicer's settings search.

## Install it (once)

1. Download `vase_wing.py` from this repository.
2. In OrcaSlicer, open **File > Plugins**.
3. Click the arrow beside **Browse plugins**, and choose **Install local plugin**.
4. Choose `vase_wing.py`, and tick **Activate**.

To update, install the new file the same way, then restart OrcaSlicer.

## Slice a wing

1. Load your **solid** wing, not one that has already been converted.
2. Stand it on end, with the span pointing straight up. If one end splits into pieces, such as at a notch, put that end on top.
3. In the process settings, turn on **Spiral vase**, and set **Bottom shell layers** to 3. The plugin reads this number.
4. Switch the process settings to Advanced mode. Find the slicing pipeline plugin setting and select **Vase Wing**. Remove other plugins there, such as Support Fins.
5. Slice. This takes longer than usual, because the plugin plans every layer.

## Check the preview

Move the layer slider up and down, and check:

- **The ribs are there**, and the spar holes are joined to the skin, as in the upper picture.
- **There are no travel moves** above the bottom layers, apart from the end of the last layer.
- **The start of each layer stays at one thin edge of the wing** all the way up.

![One layer with its ribs, and the same layer without them](ribs.png)

*Illustration only. One layer of a generated test wing.*

If the wing cannot be drawn as one line, slicing stops and the message says why.

**Print a short piece first.** Cut 40 to 50 mm from the wing, including a spar hole, then slice and print it. Try to pull a rib and a spar seam apart. If the lines separate, raise the flow a little and print it again.

## Settings

Change these in the plugin's **Config** tab, then slice again. The names must stay as they are.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | true | Turns the plugin off without removing it |
| `rib_spacing_1`, `rib_spacing_2` | 25, 25 | Distance between the ribs of each set along the chord, in mm. Larger is lighter. 0 turns a set off |
| `rib_angle_1`, `rib_angle_2` | 45, -45 | Lean of each set from vertical, up to 60° either way |
| `lightening_holes` | true | Opens the ribs between crossings, which saves weight |
| `rib_strip` | 2 | Rib kept along the skin beside those openings, in mm |
| `slit_width` | 0.05 | Distance between the two lines of a rib, in mm. Smaller puts them closer together. 0.02 has worked well for the author in files made with the converter |
| `seam_zigzag` | 0.25 | How far the seam that joins a spar hole to the skin weaves from side to side, as a part of the hole's width. 0 keeps it straight |
| `stagger_crossings` | true | Widens the second spacing a little, so the ribs do not all cross on one layer |
| `top_layers` | 4 | Layers that close upward-facing ends. 0 leaves them open |
| `bottom_layers` | 3 | Uses the slicer's own number of bottom layers. 0 turns off the fix that keeps layer starts away from the ribs |
| `bridge_islands` | true | Ties separate pieces together with a strip that you cut off after printing |

The defaults are starting points that sliced correctly. They are not tested for strength.

**Slice gap closing radius:** you do not need to change it for the plugin. It only matters for files made with the [converter](converter-guide.md).

**A changed setting seems to do nothing?** Check that it was saved, and slice again. The end of the exported G-code lists the settings that were used, on a line that starts with `; Vase Wing: Settings used`.

**After an update,** your saved settings stay as they were. New settings use their defaults until you add them.

## If something goes wrong

| What you see | What to do |
|---|---|
| `Turn on spiral vase, or remove Vase Wing from this process` | Do one of the two |
| `This does not look like a wing standing on end` | Rotate the wing so its span points up |
| `Try standing it on its other end` | Turn it over |
| `Expected one solid wing, found ... parts` | Merge the parts, or load one solid body |
| `layers cannot be drawn as one line` | Try wider rib spacing. If the same heights fail, the wall there may be too thin. If the model already contains ribs, use the solid version |
| The wing slices with no ribs | Check that the plugin is active and selected in this process |
