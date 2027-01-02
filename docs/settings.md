# Configuration

Every setting of Vase Wing, with a picture of a small and a large value.

- **OrcaSlicer plugin:** open the **Others** tab, and under **Plugin Configuration** click **Configure**. Change the values, click **Save**, and slice again. The [plugin guide](plugin-guide.md#settings) shows where.
- **Converter:** add the option to the command, for example `--rib-spacing 30`. The [converter guide](converter-guide.md#changing-the-ribs) has examples.

For ready-made combinations, from featherweight to maximum strength, see [Presets](presets.md).

The defaults sliced correctly. They have not been tested for strength. See [What has been tested](../README.md#what-has-been-tested) before you print.

## All settings

| Setting | Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|---|
| [Rib spacing](#rib-spacing) | `rib_spacing_1`, `rib_spacing_2` | `--rib-spacing` | 50 mm, 50 mm | 5 mm, or 0 for off | None checked |
| [Rib angle](#rib-angle) | `rib_angle_1`, `rib_angle_2` | `--rib-angle` | 45°, −45° | −89° | 89° |
| [Rib start height](#rib-start-height) | `rib_start_z` | `--rib-start-z` | 0 mm (the bed) | 0 mm | The top of the wing |
| [Rib end height](#rib-end-height) | `rib_end_z` | `--rib-end-z` | 0 mm (the top) | Above the start height | The top of the wing |
| [Lightening holes](#lightening-holes) | `lightening_holes` | `--solid-ribs` turns them off | On | Off | On |
| [Rib strip](#rib-strip) | `rib_strip` | `--rib-strip` | 2 mm | None checked | None checked |
| [Hole shape](#hole-shape) | `hole_shape` | `--hole-shape` | straight | straight, arc or parabola | |
| [Rib return coefficient](#rib-return-coefficient) | `rib_return_coefficient` | `--rib-return-coefficient` | 0.5 (45°) | 0 | 1 |
| [Contact length](#contact-length) | `contact_length` | `--contact-length` | 3 mm | 0 mm | 50 mm |
| [Rib overhang limit](#rib-overhang-limit) | `rib_overhang_limit` | `--rib-overhang-limit` | 65° | More than 0° | 90° (no limit) |
| [One-sided ribs](#one-sided-ribs) | `one_sided_ribs` | `--one-sided-ribs` | Off | Off | On |
| [Stringers per bay](#stringers-per-bay) | `stringers_per_bay` | `--stringers-per-bay` | 1 | 0 | 10, and at least 3 mm apart |
| [Stringer direction](#stringer-direction) | `stringer_direction` | `--stringer-direction` | span | span or ribs | |
| [Stringer position](#stringer-position) | `stringer_position` | `--stringer-position` | intersection | bay or intersection | |
| [Stringer height](#stringer-height) | `stringer_height` | `--stringer-height` | 1.5 mm | 0.5 mm | 20 mm |
| [Stringer zigzag](#stringer-zigzag) | `stringer_zigzag` | `--stringer-zigzag` | Off | Off | On |
| [Stringer zigzag width](#stringer-zigzag-width) | `stringer_zigzag_width` | `--stringer-zigzag-width` | 2 mm | 0.6 mm | 20 mm, and the gap between stringers |
| [Slit width](#slit-width) | `slit_width` | `--slit` | 0.02 mm in the plugin, 0.11 mm in the converter | 0.02 mm | 0.3 mm |
| [Seam zigzag](#seam-zigzag) | `seam_zigzag` | `--seam-zigzag` | 0.25 | 0 (straight) | 0.5 |
| [Seam side](#seam-side) | `seam_side` | `--seam-side` | nearest | nearest, bottom or top | |
| [Stagger crossings](#stagger-crossings) | `stagger_crossings` | `--stagger` turns it on | Off | Off | On |
| [Top layers](#top-layers) | `top_layers` | `--top-layers` | 3 | 0 (open) | None checked |
| [Bottom layers](#bottom-layers) | `bottom_layers` | `--bottom-layers` | 3 | 0 (off) | None checked |
| [Tie separate pieces](#tie-separate-pieces) | `bridge_islands` | `--no-tie` turns it off | On | Off | On |
| [Line width](#line-width) | Read from the slicer | `--line-width` | 0.45 mm | 0.2 mm | 2 mm |
| [Layer height](#layer-height) | Read from the slicer | `--layer-height` | 0.2 mm | 0.05 mm | 0.6 mm |
| [Plugin on or off](#plugin-on-or-off) | `enabled` | | On | Off | On |

"None checked" means Vase Wing accepts any value, but only values near the default have been tried.

## Reading the pictures

All pictures come from the same generated wing: 120 mm chord, 15% thick, 80 mm tall, with spar holes at 36 mm and 80 mm along the chord. Every setting not named in a picture is at its default, with 0.45 mm lines, 0.2 mm layers, and 0.02 mm slits. They are drawn from the planner's real output by [make_setting_images.py](make_setting_images.py). They are not slicer screenshots.

There are four kinds of picture:

| Picture | What you see |
|---|---|
| **Side view** | The whole panel seen from the side, as it stands on the bed. Orange: ribs. Green: stringers. Blue: the seams that join the spar holes (light blue) to the skin |
| **Rib profile** | One rib, seen square on, between two crossings. Grey: the two skins. Orange: the printed rib, including the line that wraps round the end of each slit. White: open. The lower skin is on the left, the upper skin on the right, and print height goes up |
| **Nozzle path** | A small part of one layer from above, to scale. Grey: the model. Orange: the printed line. Blue: the centre of the nozzle path |
| **Layers** | Whole layers from above, with the nozzle path in blue |

---

## Rib layout

### Rib spacing

Distance between neighbouring ribs of one set, measured along the chord. Larger is lighter, smaller is stiffer. The gap measured square to the ribs is smaller: spacing × cos(angle), so 35.4 mm at 50 mm and 45°.

0 turns a set off. One set alone makes a / pattern instead of an X (see [Rib angle](#rib-angle)).

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_spacing_1`, `rib_spacing_2` | `--rib-spacing 50 50`, or one value for both | 50 mm | 5 mm, or 0 for off | None checked |

| Small: 20 mm | Large: 60 mm |
|---|---|
| ![Side view with ribs every 20 mm](settings/rib_spacing-small.png) | ![Side view with ribs every 60 mm](settings/rib_spacing-large.png) |

### Rib angle

How far each set of ribs leans from vertical. A small angle makes tall, narrow diamonds; a large angle makes wide, flat diamonds and more crossings up the span. Give the two sets opposite signs for an X.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_angle_1`, `rib_angle_2` | `--rib-angle 45 -45` | 45° and −45° | −89° | 89° |

Steeper than 89° is refused. Near that, each layer of a rib sits far out from the one below: at 80° and 0.2 mm layers, over 1 mm. Whether that prints is up to you and your printer, so check the slicer preview. Ribs steeper than 60° have not been sliced or printed.

| Small: 25° and −25° | Large: 60° and −60° |
|---|---|
| ![Side view with ribs at 25 degrees](settings/rib_angle-small.png) | ![Side view with ribs at 60 degrees](settings/rib_angle-large.png) |

**One set of ribs.** Set `rib_spacing_2` to 0 in the plugin, or give the converter a single angle: `--rib-angle 45`. With nothing to cross, the ribs have no lightening holes.

<img src="settings/rib_angle-single.png" width="50%" alt="Side view with one set of ribs, all leaning the same way">

### Rib start height

Print height where the ribs begin. Below it the wing is a plain skin, with its spar holes still joined. Ribs that begin above the bed grow out of the skin no faster than the [rib overhang limit](#rib-overhang-limit), so they never start over air.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_start_z` | `--rib-start-z` | 0 mm (from the bed) | 0 mm | Below the top of the wing |

| Small: 0 mm | Large: 30 mm |
|---|---|
| ![Side view with ribs from the bed](settings/rib_start_z-small.png) | ![Side view with ribs from 30 mm](settings/rib_start_z-large.png) |

### Rib end height

Print height where the ribs stop. 0 runs them to the top. Above it, the spar holes are still joined to the skin and the top is still closed.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_end_z` | `--rib-end-z` | 0 mm (to the top) | Above the start height | The top of the wing |

| Small: 0 mm (to the top) | Large: 45 mm |
|---|---|
| ![Side view with ribs to the top](settings/rib_end_z-small.png) | ![Side view with ribs stopping at 45 mm](settings/rib_end_z-large.png) |

---

## Rib shape

### Lightening holes

Opens each rib between its crossings, to save weight. Off gives solid ribs from skin to skin.

| Plugin | Converter | Default |
|---|---|---|
| `lightening_holes` | `--solid-ribs` turns them off | On |

| Off | On |
|---|---|
| ![Rib profile of a solid rib](settings/lightening_holes-small.png) | ![Rib profile of a rib with lightening holes](settings/lightening_holes-large.png) |

### Rib strip

Depth of rib kept along each skin beside a lightening hole. A wider strip stiffens the skin; a narrower one is lighter.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_strip` | `--rib-strip` | 2 mm | None checked | None checked |

| Small: 0.5 mm | Large: 5 mm |
|---|---|
| ![Rib profile with a 0.5 mm strip](settings/rib_strip-small.png) | ![Rib profile with a 5 mm strip](settings/rib_strip-large.png) |

### Hole shape

Shape of the lightening holes. `straight` cuts 45° edges, which the strip flattens into a trapezoid. `arc` and `parabola` curve from the full-depth zone at each crossing to the strip halfway between crossings. Where the upper side of a curve would lean out further than the [rib overhang limit](#rib-overhang-limit), it becomes a straight line.

| Plugin | Converter | Default | Choices |
|---|---|---|---|
| `hole_shape` | `--hole-shape` | straight | straight, arc, parabola |

| straight | arc | parabola |
|---|---|---|
| ![Rib profile with straight holes](settings/hole_shape-straight.png) | ![Rib profile with arc holes](settings/hole_shape-arc.png) | ![Rib profile with parabolic holes](settings/hole_shape-parabola.png) |

### Rib return coefficient

How quickly a rib returns to the skin after each crossing. For `straight` holes, the edge of the hole leans at the coefficient × 90° from the span: 0.5 is the usual 45°. At 1 the rib stays full depth for the contact length, then turns straight back to the rib strip, like a column at each crossing. Lower values leave the rib deeper for longer, and 0 gives solid ribs. The upper side of each hole still keeps to the [rib overhang limit](#rib-overhang-limit), so at 1 only the lower side gets the sharp turn unless the limit is raised to 90°.

Arc and parabola holes are squeezed or stretched along the span by the same factor as a straight edge. At 0.5 the curve is drawn as in [hole shape](#hole-shape), reaching the rib strip halfway between crossings. Above 0.5 it reaches the strip sooner and runs along it to the middle, which makes a longer opening. Below 0.5 it is cut off at the middle before reaching the strip, so the ribs stay deeper, and 0 gives solid ribs. The first pictures below show straight holes, the second arc holes.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_return_coefficient` | `--rib-return-coefficient` | 0.5 (45°) | 0 (solid ribs) | 1 (at once) |

| Small: 0.25 | Large: 1 | 1, with no overhang limit |
|---|---|---|
| ![Rib profile with a coefficient of 0.25](settings/rib_return_coefficient-small.png) | ![Rib profile with a coefficient of 1](settings/rib_return_coefficient-large.png) | ![Rib profile with a coefficient of 1 and no overhang limit](settings/rib_return_coefficient-nolimit.png) |
| A narrow diamond: the rib stays deep for most of the way | A column at each crossing, then a sharp turn back to the strip. The upper side still closes at the 65° overhang limit | A square-cornered hole |

With arc holes:

| Small: 0.25, arc | Default: 0.5, arc | Large: 0.8, arc |
|---|---|---|
| ![Rib profile with arc holes and a coefficient of 0.25](settings/rib_return_coefficient-arc-small.png) | ![Rib profile with arc holes and a coefficient of 0.5](settings/hole_shape-arc.png) | ![Rib profile with arc holes and a coefficient of 0.8](settings/rib_return_coefficient-arc-large.png) |
| The arc stops short of the strip: a narrow opening, and the rib stays deep | The arc as drawn, reaching the strip halfway between crossings | The lower side curves to the strip quickly and runs along it. The upper side still closes at the 65° overhang limit |

Not sliced or printed.

### Contact length

Height around each crossing where both ribs stay full depth, skin to skin. Longer is stiffer and heavier.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `contact_length` | `--contact-length` | 3 mm | 0 mm | 50 mm |

| Small: 0 mm | Large: 10 mm |
|---|---|
| ![Rib profile with no contact length](settings/contact_length-small.png) | ![Rib profile with 10 mm contact length](settings/contact_length-large.png) |
| The halves meet only at a point at each crossing | Full depth for 10 mm around each crossing, leaving a small hole between |

### Rib overhang limit

How far a rib may lean out as it grows, in degrees from vertical. It sets the upper side of each lightening hole, and how fast ribs grow out of the skin above the [start height](#rib-start-height). Smaller is safer to print; larger lets curved holes keep their shape. 90 means no limit.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `rib_overhang_limit` | `--rib-overhang-limit` | 65° | More than 0° | 90° (no limit) |

The default was 45° until 0.6.0. It was raised after steep overhangs printed well for the author. Check the slicer preview for walls that start over air.

| Small: 25°, with arc holes | Large: 90° (no limit), with arc holes |
|---|---|
| ![Rib profile with a 25 degree limit](settings/rib_overhang_limit-small.png) | ![Rib profile with no limit](settings/rib_overhang_limit-large.png) |
| The lower side of the hole keeps its curve. The upper side is held to 25°, so it closes in a long straight point | Both sides keep the full arc |

### One-sided ribs

Normally each rib is two halves, one from each skin, that meet in the middle. One-sided ribs grow from one skin only, the one the spar holes open through (see [Seam side](#seam-side)), and reach across to touch the other. Where a hole is in the way, the far skin gets its own half.

| Plugin | Converter | Default |
|---|---|---|
| `one_sided_ribs` | `--one-sided-ribs` | Off |

| Off | On |
|---|---|
| ![Rib profile with two halves](settings/one_sided_ribs-small.png) | ![Rib profile of a one-sided rib](settings/one_sided_ribs-large.png) |
| Two halves meet in the middle | One rib from the lower skin, touching the upper skin at each crossing |

---

## Stringers

Stringers are short stiffeners on the inside of both skins that run along the span, between the ribs. They help keep the skin from bowing between widely spaced ribs, and they cross the heights where ribs cross. Each is a slit from the skin, like a rib that stops `stringer_height` in. They are not cut where a spar hole, a seam, or the start of the layer is in the way, or where the wing is too thin for the stringers on both skins to stay apart. After such a gap they grow back at `rib_overhang_limit`.

Where a stringer meets a rib, the skin has a short opening a few layers high, the same as where two ribs cross.

Stringers have been checked by the planner only. They have not been sliced or printed.

### Stringers per bay

How many stringers go in each bay: the space between two neighbouring rib crossings, along the chord. Each diamond between the ribs has crossings at its middle and at both sides, so it holds two bays side by side. Stringers are spaced evenly across each bay and centred on it, and each runs from the rib below to the rib above. With equal rib spacings and `--no-stagger`, they line up from one diamond to the next, and are joined into straight stringers that run the full height, halfway between the columns of crossings. With staggered ribs, each diamond's stringers sit between its own crossings. With a single set of ribs there are no crossings, so stringers run the full height, spaced evenly between the ribs. Stringers need at least one set of ribs, and must stay at least 3 mm apart.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `stringers_per_bay` | `--stringers-per-bay` | 1 | 0 | 10 |

| 1 | 3 |
|---|---|
| ![Side view with one stringer per bay](settings/stringers_per_bay-small.png) | ![Side view with three stringers per bay](settings/stringers_per_bay-large.png) |
| With the defaults, equal spacings and stringers in line with the crossings, each stringer runs straight through a column of crossings | Three in each diamond, spaced evenly across it: one through its crossings and one on each side. They line up from one diamond to the next, so each runs the full height |

### Stringer direction

Which way the stringers run.

| Plugin | Converter | Default |
|---|---|---|
| `stringer_direction` | `--stringer-direction` | span |

- **span**: straight along the span, placed by [stringer position](#stringer-position).
- **ribs**: parallel to each set of ribs, spaced evenly between neighbouring ribs of that set, and running the full height. With 1 per bay and an X pattern, the two sets of stringers cross in the middle of each diamond, which splits it into four smaller diamonds, and they cross the other set's ribs halfway between crossings. That's where the lightening holes are, so the rib there is only the rib strip. With a single set of ribs, the stringers are shallow ribs in between that never cross. `stringer_position` is not used.

Stringers parallel to the ribs cross more often than stringers along the span, so the skin has more of the short openings that come with each crossing. Without staggering, their crossings share layers, like the rib crossings that once printed as a weak line.

| span | ribs |
|---|---|
| ![Side view with stringers along the span](settings/stringer_direction-small.png) | ![Side view with stringers parallel to the ribs](settings/stringer_direction-large.png) |
| 1 per bay, in line with the crossings | 1 between neighbouring ribs of each set. The two sets cross in the middle of each diamond |

### Stringer position

Where stringers along the span sit relative to the rib crossings. Not used when `stringer_direction` is `ribs`.

| Plugin | Converter | Default |
|---|---|---|
| `stringer_position` | `--stringer-position` | intersection |

- **bay**: centred between neighbouring crossings, as described above. Seen from above, the stringers sit in the middle of the openings in the ribs, and never at a crossing.
- **intersection**: in line with the crossings. Each diamond's stringers are spaced evenly across the whole diamond, so with 1 per bay there is one in its middle, which lines up with the crossings above and below it. With equal spacings and `--no-stagger`, it runs through them as one straight stringer.

| bay | intersection |
|---|---|
| ![Side view with stringers between the crossings](settings/stringer_position-bay.png) | ![Side view with stringers through the crossings](settings/stringer_position-intersection.png) |
| 1 per bay with `--no-stagger`: straight stringers halfway between the columns of crossings (red circles) | 1 per bay with `--no-stagger`: straight stringers through the crossings |

### Stringer height

How far each stringer reaches in from the skin, in mm.

| Plugin | Converter | Default |
|---|---|---|
| `stringer_height` | `--stringer-height` | 1.5 mm |

| Small: 1 mm | Large: 4 mm |
|---|---|
| ![Layer with 1 mm stringers](settings/stringer_height-small.png) | ![Layer with 4 mm stringers](settings/stringer_height-large.png) |
| Short stringers from both skins, with 1 stringer per bay | Deeper stringers, 4 mm in from each skin. Wherever the wing is too thin for the stringers on both skins to stay apart, they are left out |

### Stringer zigzag

Stringers weave from side to side, like the [seams of the spar holes](#seam-zigzag), instead of running straight. The zigzag leans 42° from the stringer, so each layer moves at most 0.9 layer heights sideways. All stringers weave in step, so neighbours never close up. Stringers along the span are kept only where their zigzag stays inside the bay.

The zigzag never leans further than the [rib overhang limit](#rib-overhang-limit) allows. Stringers parallel to the ribs already lean with them, so only what is left of the limit goes to the zigzag: with the default 65° limit, 45° ribs still leave room for the full 42°. With a 45° limit, 30° ribs leave about 23°, and 45° ribs nothing, so the zigzag is refused. A lower limit also reduces the zigzag of stringers along the span.

| Plugin | Converter | Default |
|---|---|---|
| `stringer_zigzag` | `--stringer-zigzag` | Off |

| Off | On, 2 mm wide | On, parallel to 30° ribs |
|---|---|---|
| ![Side view with straight stringers](settings/stringer_zigzag-small.png) | ![Side view with zigzag stringers](settings/stringer_zigzag-large.png) | ![Side view with zigzag stringers parallel to 30 degree ribs](settings/stringer_direction-zigzag.png) |
| | | With the default 65° overhang limit, the zigzag keeps its full 42° lean from the ribs, so its sections alternate between about 56° from the span and 18° the other way |

### Stringer zigzag width

Distance from one side of the stringer zigzag to the other, in mm. It must fit between neighbouring stringers.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `stringer_zigzag_width` | `--stringer-zigzag-width` | 2 mm | 0.6 mm | 20 mm, and the gap between stringers |

| Small: 1 mm | Large: 6 mm |
|---|---|
| ![Side view with a 1 mm stringer zigzag](settings/stringer_zigzag_width-small.png) | ![Side view with a 6 mm stringer zigzag](settings/stringer_zigzag_width-large.png) |
| A tight weave | A wide weave, shorter in each bay because the zigzag must stay inside it. The dots near the edges are short pieces where the wing is barely thick enough |

---

## Lines

### Slit width

Gap between the two lines of a rib. The line goes into the slit and back out, so a narrow slit lays the two lines over each other and makes a thicker, better-joined rib.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `slit_width` | `--slit` | 0.02 mm in the plugin, 0.11 mm in the converter | 0.02 mm | 0.3 mm |

**0.02 mm is recommended**, and has worked well for the author. Converter users: below 0.1 mm, the slicer's **slice gap closing radius** must be 0.004 mm, or the slicer seals the slits and the ribs disappear. A 3MF stores this if you open it as a project. The plugin does not need it. Only the converter checks the min and max.

| Small: 0.02 mm | Large: 0.3 mm |
|---|---|
| ![Nozzle path with a 0.02 mm slit](settings/slit_width-small.png) | ![Nozzle path with a 0.3 mm slit](settings/slit_width-large.png) |
| The two lines lie almost on top of each other: one thick rib | The two lines are 0.3 mm apart, with a gap between them |

### Line width

Width of the printed line. It must match the slicer's outer wall line width. The plugin reads it from the slicer.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| Read from the slicer | `--line-width` | 0.45 mm | 0.2 mm | 2 mm |

| Small: 0.35 mm | Large: 0.6 mm |
|---|---|
| ![Nozzle path with 0.35 mm lines](settings/line_width-small.png) | ![Nozzle path with 0.6 mm lines](settings/line_width-large.png) |

### Layer height

Height of each layer. It must match the slicer. The plugin reads it from the slicer. The pictures show ribs that start 1 mm above the bed and grow out of the skin at 45°: the steps are one layer each.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| Read from the slicer | `--layer-height` | 0.2 mm | 0.05 mm | 0.6 mm |

| Small: 0.1 mm | Large: 0.3 mm |
|---|---|
| ![Rib profile growing in 0.1 mm steps](settings/layer_height-small.png) | ![Rib profile growing in 0.3 mm steps](settings/layer_height-large.png) |

---

## Spar holes

### Seam zigzag

Each spar hole is joined to the lower skin by one seam and braced to the upper skin by another. A straight seam can unzip along its length. A zigzag seam lies across the gap in the layers below it, so it cannot. The value is how far a seam weaves, as a part of the hole's width. The two seams of a hole weave a quarter wave apart.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `seam_zigzag` | `--seam-zigzag` | 0.25 | 0 (straight) | 0.5 |

A larger value is used as 0.5, with a note. Seams in small holes, or in holes shorter than 15 layers, stay straight. Zigzag seams have been sliced, not printed.

| Small: 0 (straight) | Large: 0.5 |
|---|---|
| ![Straight seams beside a spar hole](settings/seam_zigzag-small.png) | ![Zigzag seams beside a spar hole](settings/seam_zigzag-large.png) |

### Seam side

The skin that the spar holes and pockets open through. The joining seam shows on the outside as a thin line along the span, so you may want it on the bottom, or the top. `nearest` opens each hole through the skin it sits closest to, which gives the shortest seams. `bottom` and `top` find the top from the camber: the line halfway between the two skins bulges toward the top. [One-sided ribs](#one-sided-ribs) grow from the same skin.

| Plugin | Converter | Default | Choices |
|---|---|---|---|
| `seam_side` | `--seam-side` | nearest | nearest, bottom or top |

A symmetric section, such as most tails, has no top or bottom: `bottom` and `top` are refused when the mean camber is under 0.5% of the chord. With `nearest`, if the near skin does not give one line, the seams move to the other skin. With `bottom` or `top` they stay, and the wing is refused instead. The notes say which skin was used and the camber found. Seams on the far skin are longer. This setting has been checked with the planner, not sliced or printed.

---

## Layers

### Stagger crossings

When both rib spacings are equal, every crossing falls on the same few layers. A printed wing showed a weak line around it at each of those heights. Staggering widens the second spacing by up to 15%, so crossings spread over many heights. The red circles mark crossings, and the ticks on the right show their heights.

| Plugin | Converter | Default |
|---|---|---|
| `stagger_crossings` | `--stagger` turns it on | Off |

Staggered ribs have been sliced, not printed.

| Off | On |
|---|---|
| ![Side view with crossings on shared heights](settings/stagger_crossings-small.png) | ![Side view with crossings spread out](settings/stagger_crossings-large.png) |
| Crossings fall on 3 heights | Crossings spread over 6 heights, in close pairs |

### Top layers

Layers that close upward-facing ends, such as the tip. The same single line snakes across from skin to skin: the first layer straight across, the next ones at +45° and −45° in turn. Spar holes stay open. 0 leaves the ends open.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `top_layers` | `--top-layers` | 3 | 0 (open) | None checked |

3 and 4 have been sliced, not printed. The first closing layer bridges from skin to skin, so check it in the preview.

| Small: 0 (open) | Large: 4 |
|---|---|
| ![The open top layer](settings/top_layers-small.png) | ![The four closing layers](settings/top_layers-large.png) |

### Bottom layers

The number of solid bottom layers the slicer prints. Vase Wing fills the last of them with its own line, except for a small loose patch at the wing's edge. The slicer finishes that layer on the patch, so every layer above starts at the edge. Without this, a layer can start on a rib and hop halfway round the loop, which prints as a gap one layer high.

| Plugin | Converter | Default | Min | Max |
|---|---|---|---|---|
| `bottom_layers` | `--bottom-layers` | 3 | 0 (off) | None checked |

The plugin uses the slicer's own number of bottom layers; set it to 0 to turn this off. For the converter, set the same number in the slicer. 1 has the same effect as 0.

| Small: 0 | Large: 3 |
|---|---|
| ![Layers 3 and 4 with no filled layer](settings/bottom_layers-small.png) | ![Layer 3 filled, with the loose patch](settings/bottom_layers-large.png) |
| Layer 3 is an ordinary ribbed layer | Layer 3 is filled by the line, with the loose patch in red at the trailing edge |

---

## Wings that split

### Tie separate pieces

Some wings split into separate pieces near their end, such as at a notch. One line cannot draw two pieces, so Vase Wing ties them together with a double line that you **cut off after printing**. Off refuses such a wing instead. The pictures use the same wing with a 3 mm notch cut into its top 15 mm.

| Plugin | Converter | Default |
|---|---|---|
| `bridge_islands` | `--no-tie` turns it off | On |

A wing that splits and joins again across more than 10 mm, or splits twice, is refused either way.

| Off | On |
|---|---|
| ![The wing is refused](settings/bridge_islands-small.png) | ![A layer with the tie marked](settings/bridge_islands-large.png) |
| Refused, with the reason | The tie in red, across the top of the notch |

---

## Other

### Plugin on or off

`enabled` turns the plugin off without removing it from the process. Default: on.

### Converter only

These options change where the file goes or how it is read, not the shape of the ribs.

| Option | Default | What it does |
|---|---|---|
| `--up` | auto | CAD direction that points up in the print: `x`, `y`, `z`, or a negative such as `--up=-x`. auto keeps a part that already stands on end the way it came in, and stands one lying down along its span, larger end on the bed |
| `--original-coords` | Off | Keep the CAD position instead of standing the part on the bed, to check the fit in an assembly |
| `--density` | 1.24 g/cm³ (PLA) | Only for the weight estimate |
| `--preview` | Off | Also save a PNG with the rib layout and three nozzle paths |
| `--force` | Off | Replace an existing output file |
