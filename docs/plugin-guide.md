# Plugin guide: OrcaSlicer

The plugin converts a solid wing while OrcaSlicer slices it. Your model file is not changed. It was developed with OrcaSlicer 2.5.4, and needs a version that has a **Plugins** window.

> [!IMPORTANT]
> **Installing the plugin is not enough.** You must also add it to your process settings, under **Others > Slicing Pipeline Plugin**. If you skip this, the wing slices as an empty shell with no ribs, and there is no error message. See [step 3](#3-add-vase-wing-to-the-process).

Menu names can differ between versions. If you cannot find a setting, click the magnifying glass beside the process name and search for it.

## 1. Install the plugin (once)

1. Download `vase_wing.py` from this repository.
2. In OrcaSlicer, click the **menu button beside File**, at the top left (1), and choose **Plugins** (2). It is not in the File menu itself.

   ![The menu button beside File, with Plugins near the bottom of its menu](orca-plugins-menu.png)

3. Click the arrow beside **Browse plugins**, and choose **Install local plugin**.
4. Choose `vase_wing.py`, and tick **Activate**.

To update, install the new file the same way, then restart OrcaSlicer.

## 2. Load the wing and turn on spiral vase

1. Load your **solid** wing, not one that has already been converted.
2. Stand it on end, with the span pointing straight up. If one end splits into pieces, such as at a notch, put that end on top.
3. In the **Process** panel on the left, choose **Global**, then open the **Others** tab (1).
4. Under **Special mode**, tick **Spiral vase** (2). If OrcaSlicer offers to change other settings to suit it, accept.

   ![The Others tab, with Spiral vase ticked under Special mode](orca-spiral-vase.png)

5. In the **Strength** tab, set **Bottom shell layers** to 3. The plugin reads this number.

## 3. Add Vase Wing to the process

**This is the step most people miss.**

1. Stay in the **Others** tab (1), and **scroll almost to the bottom**, past **Post-processing Scripts**.
2. Under **Slicing Pipeline Plugin**, click **Add plugin** (2).

   ![The bottom of the Others tab: Slicing Pipeline Plugin with Vase Wing added, and the Configure button](orca-slicing-pipeline.png)

3. Choose **Vase Wing**, and click **OK**.

   ![The window that asks for a slicing pipeline plugin, with Vase Wing chosen](orca-add-plugin.png)

4. Check that **Vase Wing** is now in the list (3). Remove other plugins there, such as Support Fins.

**No Slicing Pipeline Plugin section?** Move the switch with three dots, at the right of the **Process** heading, all the way to the right. That shows every setting.

The plugin belongs to the process preset. **Save the preset** to keep it. If you change to another preset, add the plugin again.

## 4. Slice

Click **Slice plate**. This takes longer than usual, because the plugin plans every layer.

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

In the **Others** tab, under **Plugin Configuration**, click **Configure** (4 in [the picture above](#3-add-vase-wing-to-the-process)). Change the numbers, click **Save**, and slice again. Change only the values: the names, quotes, and commas must stay as they are.

![The plugin's settings, with rib_start_z, rib_end_z, and the Save button marked](orca-plugin-config.png)

*This example has ribs only from 30 mm to 200 mm. The other values are from an earlier version: the current defaults are in the table below.*

| Setting | Default | What it does |
|---|---|---|
| `enabled` | true | Turns the plugin off without removing it |
| `rib_spacing_1`, `rib_spacing_2` | 50, 50 | Distance between the ribs of each set along the chord, in mm. Larger is lighter. 0 turns a set off: one set alone makes a / pattern instead of an X, with solid ribs. The gap between the ribs themselves is smaller: see [Rib spacing](#rib-spacing) |
| `rib_angle_1`, `rib_angle_2` | 45, -45 | Lean of each set from vertical, up to 89° either way. Steep ribs shift far from one layer to the next: check them in the preview |
| `rib_start_z`, `rib_end_z` | 0, 0 | Heights above the bed, in mm, where the ribs begin and stop. 0 and 0 run them the full height. See [Ribs in only part of the wing](#ribs-in-only-part-of-the-wing) |
| `lightening_holes` | true | Opens the ribs between crossings, which saves weight |
| `rib_strip` | 2 | Rib kept along the skin beside those openings, in mm |
| `hole_shape` | straight | Shape of each opening: `straight` (45° edges), `arc` or `parabola`. A curve runs from the full-depth zone at each crossing down to the strip halfway between them. Where its upper side would be steeper than `rib_overhang_limit`, it becomes a straight line |
| `rib_overhang_limit` | 65 | How far a rib may lean out as it grows, in degrees from vertical. 90 means no limit, so curves keep their full shape on both sides and ribs may start at full depth. It sets the upper side of each opening, and how fast ribs grow out of the skin. Raised from 45 in 0.6.0, after steep overhangs printed well for the author |
| `rib_return_coefficient` | 0.5 | How quickly a rib returns to the skin after a crossing. A straight edge leans at this × 90°: 0.5 is 45°, 1 is at once. Arc and parabola holes are squeezed or stretched by the same amount. The upper side still keeps to `rib_overhang_limit`. Not sliced or printed yet |
| `contact_length` | 3 | Height around each crossing, in mm, where the ribs stay full depth. Larger is stiffer and heavier |
| `one_sided_ribs` | false | Each rib grows from one skin, the one the spar holes open through (`seam_side`), and reaches across to touch the other. Past a hole in its way, the far skin gets its own half |
| `stringers_per_bay` | 1 | Stringers in each bay between neighbouring rib crossings: stiffeners along the span on both skins. 0 is none. See [Stringers](settings.md#stringers). Not sliced or printed yet |
| `stringer_direction` | span | `span` runs stringers straight along the span. `ribs` runs them parallel to each set of ribs, so the two sets cross in the middle of each diamond |
| `stringer_position` | intersection | Stringers along the span only: `bay` centres them between the rib crossings, `intersection` puts them in line with the crossings |
| `stringer_height` | 1.5 | How far each stringer reaches in from the skin, in mm |
| `stringer_zigzag` | false | Stringers weave from side to side like the spar seams, never leaning past `rib_overhang_limit`. Refused for stringers parallel to 45° ribs if the limit is lowered to 45 |
| `stringer_zigzag_width` | 2 | Side-to-side width of that zigzag, in mm |
| `slit_width` | 0.02 | Distance between the two lines of a rib, in mm. Smaller puts them closer together |
| `seam_zigzag` | 0.25 | How far the seam that joins a spar hole to the skin weaves from side to side, as a part of the hole's width, up to 0.5. The seams to the lower and upper skin weave a quarter wave apart. 0 keeps it straight |
| `seam_side` | nearest | Skin the spar holes and pockets open through. `nearest`: the skin they sit closest to, the shortest seams. `bottom` or `top`: found from the camber, the side it bulges toward being the top. A symmetric section has no top or bottom, so only `nearest` works there. Not sliced or printed yet |
| `stagger_crossings` | false | Widens the second spacing by up to 15% when both are equal, so the ribs do not all cross on one layer. See [Rib spacing](#rib-spacing) |
| `top_layers` | 3 | Layers that close upward-facing ends. 0 leaves them open |
| `bottom_layers` | 3 | Uses the slicer's own number of bottom layers. 0 turns off the fix that keeps layer starts away from the ribs |
| `bridge_islands` | true | Ties separate pieces together with a strip that you cut off after printing |

To try other combinations, copy a full configuration from [Presets](presets.md) into the **Configure** box.

The defaults are starting points that sliced correctly. They are not tested for strength. The [configuration guide](settings.md) has a picture of each setting, with its minimum and maximum.

### Rib spacing

**Spacing is measured along the chord**, not square to the ribs. The gap between two parallel ribs is `spacing × cos(angle)`: at 45°, the default spacing of 50 gives a gap of 35.4 mm. For a gap of 25 mm at 45°, set the spacing to 35.36.

**Staggering is off by default since 0.6.0.** With `stagger_crossings` on and both spacings equal, it widens the second: by 15% on chords up to about six spacings long, and by less on longer ones. At 50 mm, that makes up to 57.5 mm. The rows of crossings then slope instead of lying level. This is on purpose: if the rows are level, all the ribs cross on the same few layers, which printed as weak lines around the wing.

The defaults keep equal spacing and level rows, so print a short test piece to check for weak lines, or set `stagger_crossings` to `true`. If you set two different spacings yourself, they are used as they are.

### Slits, tabs, and updates

- **A slit you draw just behind the skin is kept.** If it is under 0.3 mm wide and within about 0.65 mm of the outside, the line runs in along one side and back along the other. This adds a double wall, for example inside the leading edge.
- **Small tabs on the end of the wing** are tied together with a strip that you cut off after printing, and closed at the top.
- **After you update the plugin, restart OrcaSlicer and slice again.** It can otherwise reuse the layers that the old version made.

### Ribs in only part of the wing

To put ribs only between 20 mm and 150 mm, set `rib_start_z` to 20 and `rib_end_z` to 150. Set `rib_end_z` to 0 to run them to the top.

- Ribs that begin above the bed grow out of both skins at 45°, so that they do not start in mid-air. They reach full depth a little higher: about half the wing's thickness above `rib_start_z`. Set it lower if you need full ribs at a certain height.
- Ribs stop at full depth at `rib_end_z`.
- Spar holes and pockets are still joined to the skin over their whole length, and the top is still closed. The single line needs those joins.
- The skin has no ribs behind it outside the range, so it is weaker there.

This setting has been sliced on a generated test wing, but not printed yet.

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
| The wing slices with no ribs | Check that **Vase Wing** is listed under **Others > Slicing Pipeline Plugin** ([step 3](#3-add-vase-wing-to-the-process)), and that it is activated in the **Plugins** window. Then check that `rib_start_z` and `rib_end_z` are not set to a small range |
