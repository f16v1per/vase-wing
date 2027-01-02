**Print solid wing models in spiral vase mode.** Vase Wing cuts thin slits into each layer, so the single vase line also draws crossing ribs, joins spar holes and pockets to the skin, and closes the top. Your model file is not changed.

## New in 0.6.0

**New defaults, and steeper ribs allowed.** Ribs every 50 mm in both sets, 1 stringer per bay in line with the crossings, 1.5 mm high, a rib overhang limit of 65 degrees, and `stagger_crossings` off. `rib_angle_1` and `rib_angle_2` may now be up to 89 degrees, where they were 60: check steep ribs in the preview. A configuration you saved keeps its own values. Checked with the automatic tests. These defaults have not been sliced or printed together.

## New in 0.5.3

**The return coefficient now shapes arc and parabola holes too.** `rib_return_coefficient` used to change only straight holes. Now it also squeezes or stretches the curved ones. Above 0.5 the curve reaches the rib strip sooner, which makes longer openings and lighter ribs. Below 0.5 it stops short of the strip and the ribs stay deeper. The default, 0.5, gives the same curves as before. Checked with the automatic tests, not sliced or printed yet.

## New in 0.5.2

**Choose which skin the spar seams come out of.** Each spar hole is joined to the outside by a thin seam, which shows as a line along the span. Set `seam_side` to `bottom` to keep it on the underside, or `top`. Vase Wing finds the top itself, from the wing's camber. Symmetric sections, like most tails, have no top or bottom, so they keep the default, `nearest`. Checked with the automatic tests, not sliced or printed yet.

## How to use

1. Load a **solid** wing panel: no modelled ribs, infill, or hollow skin.
2. Stand it on end, with the span pointing up.
3. In the process settings, open the **Others** tab and turn on **Spiral vase**. In the **Strength** tab, set **Bottom shell layers** to 3.
4. **Do not skip this:** scroll almost to the bottom of the **Others** tab. Under **Slicing Pipeline Plugin**, click **Add plugin** and choose **Vase Wing**. Without this step you get no ribs, and no error.
5. Slice, and check in the preview that the ribs are there.

No **Slicing Pipeline Plugin** section? Move the switch with three dots beside **Process** all the way to the right. The [guide with pictures](https://github.com/f16v1per/vase-wing/blob/main/docs/plugin-guide.md) shows each step.

## Settings

Under **Plugin Configuration**, at the bottom of the **Others** tab, click **Configure**. Change the values, save, and slice again.

**Check the version that ran.** Vase Wing writes notes at the end of the G-code, on lines that start with `; Vase Wing:`. The last of them lists every setting it used. If a setting you changed is not in that list, an older version of the plugin is installed: update it. An older version ignores settings it does not know, without an error.

| Setting | Default | What it does |
|---|---|---|
| `rib_spacing_1`, `rib_spacing_2` | 50, 50 | Distance between ribs in each set, in mm, measured along the chord. The gap between the ribs is this times cos(angle): 35.4 mm at 50 and 45 degrees. Larger is lighter. 0 turns a set off |
| `rib_angle_1`, `rib_angle_2` | 45, -45 | Lean of each set from vertical, up to 89 degrees either way |
| `rib_start_z`, `rib_end_z` | 0, 0 | Heights above the bed, in mm, where the ribs begin and stop. Ribs that begin above the bed grow out of the skin at rib_overhang_limit, 65 degrees by default. 0 and 0 run them the full height |
| `lightening_holes` | true | Opens the ribs between crossings to save weight |
| `rib_strip` | 2 | Rib kept along the skin beside those openings, in mm. Larger is heavier |
| `hole_shape` | straight | Shape of each opening: straight, arc or parabola. The upper side never leans past rib_overhang_limit |
| `rib_overhang_limit` | 65 | How far a rib may lean out as it grows, in degrees from vertical. 90 means no limit |
| `rib_return_coefficient` | 0.5 | How quickly a rib returns to the skin: a straight edge leans at this x 90 degrees, so 0.5 is 45 and 1 returns at once. Arc and parabola holes are squeezed or stretched by the same amount |
| `contact_length` | 3 | Height around each crossing, in mm, where the ribs stay full depth |
| `one_sided_ribs` | false | Each rib grows from one skin and reaches across to touch the other |
| `stringers_per_bay` | 1 | Stiffeners along the span on both skins, in each bay between rib crossings. 0 is none. Not sliced or printed yet |
| `stringer_direction` | span | span: straight along the span. ribs: parallel to each set of ribs, crossing in the middle of each diamond |
| `stringer_position` | intersection | Along the span only. bay: centred between the rib crossings. intersection: in line with them |
| `stringer_height` | 1.5 | How far each stringer reaches in from the skin, in mm |
| `stringer_zigzag` | false | Stringers weave from side to side like the spar seams |
| `stringer_zigzag_width` | 2 | Side-to-side width of that zigzag, in mm |
| `slit_width` | 0.02 | Gap between the two lines of a rib, in mm. Smaller puts them closer together |
| `seam_zigzag` | 0.25 | How far spar hole seams weave from side to side, as a part of the hole's width, up to 0.5. The two seams of a hole weave a quarter wave apart. 0 is straight |
| `seam_side` | nearest | Skin the spar hole seams come out of. nearest: the skin closest to the holes, the shortest seams. bottom or top: found from the camber, the more curved side being the top. Symmetric sections only take nearest |
| `stagger_crossings` | false | Keeps ribs from all crossing on one layer, which can print as a weak line. true widens the second spacing by up to 15% when both are equal |
| `top_layers` | 3 | Layers that close the top. 0 leaves it open |
| `bottom_layers` | 3 | Follows your Bottom shell layers setting. 0 turns off the fix that starts each layer away from the ribs |
| `bridge_islands` | true | Ties separate pieces together with a strip that you cut off after printing |
| `enabled` | true | Turns the plugin off without removing it |

## Slice gap closing radius

**This plugin:** no change needed. It adds the ribs after OrcaSlicer has closed small gaps.

**Using Bambu Studio?** It has no plugins, so use the free converter in the [GitHub repository](https://github.com/f16v1per/vase-wing). With its 0.02 mm slits you **must** set **Slice gap closing radius to 0.004 mm**, or the slicer seals the slits and the ribs disappear. The converted 3MF stores this value, but it is lost if you import only the geometry.

## Before you print

**Experimental.** One wing has been printed, with an earlier version. Print a short piece first. It has only been used in OrcaSlicer on Windows so far.
