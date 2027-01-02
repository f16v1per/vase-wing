# Presets

Ready-made configurations to try, from the lightest to the strongest. Each is a full plugin configuration: copy it into the plugin's **Configure** box in OrcaSlicer, replacing everything there, and click **Save**. Each also has the matching converter command.

**None of these has been sliced or printed.** They were checked with the planner and the converter's own layer check on a generated wing, 120 mm chord, 15% thick and 80 mm tall, where every layer is one line. Print a short piece of the wing first, 40 to 50 mm including a spar hole, and try to pull a rib and a spar seam apart.

| Preset | Walls on the test wing | In short |
|---|---|---|
| [Featherweight](#featherweight) | 16.1 g | Lightest: fewest ribs, rounded openings |
| [Light with stringers](#light-with-stringers) | 17.0 g | Light ribs, with stringers to keep the skin flat |
| [Skin grid](#skin-grid) | 17.8 g | Stringers parallel to the ribs, crossing in each diamond |
| [Columns](#columns) | 17.9 g | Full-depth columns at each crossing, sharp turns back to the skin |
| [Stringers on and between crossings](#stringers-on-and-between-crossings) | 20.6 g | One stringer through each crossing, two between |
| [Reinforced](#reinforced) | 22.9 g | Close, deep ribs and zigzag stringers |
| [Maximum](#maximum) | 23.7 g | Solid ribs and a stringer grid |
| *Defaults* | *17.9 g* | *For comparison* |

The weights are for the walls only, from the generated wing. On a panel this small the skin is most of the weight, so the presets differ by less than half. On a larger wing the ribs take a bigger share. The solid bottom layers, brim, and purge are extra.

In the plugin, `bottom_layers` follows the slicer profile's own setting. The converter's slit is 0.11 mm unless you add `--slit 0.02`, which the plugin uses, and which then needs a slice gap closing radius of 0.004 mm. See [Slit width](settings.md#slit-width). Every setting is explained, with pictures, in the [configuration guide](settings.md).

---

## Featherweight

The fewest ribs, with rounded openings and a thin strip along the skin. For light wings that carry little load. Expect the skin to bow most between these widely spaced ribs.

![Side view of the featherweight preset](settings/preset-featherweight.png)

A `rib_strip` of 1.5 mm is below anything tried before. Check that the strips print cleanly.

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 2,
  "enabled": true,
  "hole_shape": "arc",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.5,
  "rib_spacing_1": 60,
  "rib_spacing_2": 60,
  "rib_start_z": 0,
  "rib_strip": 1.5,
  "seam_side": "nearest",
  "seam_zigzag": 0.25,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "span",
  "stringer_height": 2,
  "stringer_position": "bay",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 0,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --rib-spacing 60 --stagger --hole-shape arc --rib-strip 1.5 --contact-length 2 --rib-overhang-limit 45 --stringers-per-bay 0
```

---

## Light with stringers

Featherweight's ribs, with shallow stringers along the span to keep the skin from bowing between them. This is the trade the stringers were requested for: fewer ribs, and a flat skin.

![Side view of the light with stringers preset](settings/preset-light-stringers.png)

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 2,
  "enabled": true,
  "hole_shape": "arc",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.5,
  "rib_spacing_1": 60,
  "rib_spacing_2": 60,
  "rib_start_z": 0,
  "rib_strip": 2,
  "seam_side": "nearest",
  "seam_zigzag": 0.25,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "span",
  "stringer_height": 1.5,
  "stringer_position": "bay",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 1,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --rib-spacing 60 --stagger --hole-shape arc --contact-length 2 --rib-overhang-limit 45 --stringer-position bay
```

---

## Skin grid

Stringers parallel to the ribs, as a user requested. The two sets cross in the middle of each diamond and split it into four smaller ones, for the most support against the skin buckling.

![Side view of the skin grid preset](settings/preset-skin-grid.png)

It has the most crossings of any preset, so the outer skin has more of the short openings that come with each crossing.

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 3,
  "enabled": true,
  "hole_shape": "straight",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.5,
  "rib_spacing_1": 50,
  "rib_spacing_2": 50,
  "rib_start_z": 0,
  "rib_strip": 2,
  "seam_side": "nearest",
  "seam_zigzag": 0.25,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "ribs",
  "stringer_height": 2,
  "stringer_position": "bay",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 1,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --stagger --rib-overhang-limit 45 --stringer-direction ribs --stringer-height 2
```

---

## Columns

Ribs that drop straight back to the skin after a full-depth column at each crossing, with two stringers in each diamond. With an even number in `intersection`, they sit about 8.3 mm either side of each column of crossings, not on it. Use 3 for one through the crossings as well.

![Side view of the columns preset](settings/preset-columns.png)

An overhang limit of 65° is above the 45° that has been printed.

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 3,
  "enabled": true,
  "hole_shape": "straight",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 65,
  "rib_return_coefficient": 0.8,
  "rib_spacing_1": 50,
  "rib_spacing_2": 50,
  "rib_start_z": 0,
  "rib_strip": 2,
  "seam_side": "nearest",
  "seam_zigzag": 0.25,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "span",
  "stringer_height": 2,
  "stringer_position": "intersection",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 2,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --stagger --rib-return-coefficient 0.8 --stringers-per-bay 2 --stringer-height 2
```

---

## Stringers on and between crossings

As a user requested: one stringer through each column of rib crossings, and two between neighbouring columns, 8.3 mm apart, 2 mm deep like the rib strip. The ribs are wider apart than the default. For k stringers between crossings, set `stringers_per_bay` to 2k + 1.

![Side view of the stringers on and between crossings preset](settings/preset-on-and-between.png)

`stagger_crossings` must be off for the stringers to form continuous lines. The user who asked for this printed with it off in SBS with 0.02 mm slits and found no weak lines, but the author's earlier print had weak lines with it off, so print a short piece first. For less weight, use a `stringer_height` of 1.5, or 3 per bay for one stringer between crossings.

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 3,
  "enabled": true,
  "hole_shape": "straight",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.5,
  "rib_spacing_1": 50,
  "rib_spacing_2": 50,
  "rib_start_z": 0,
  "rib_strip": 2,
  "seam_side": "nearest",
  "seam_zigzag": 0.25,
  "slit_width": 0.02,
  "stagger_crossings": false,
  "stringer_direction": "span",
  "stringer_height": 2,
  "stringer_position": "intersection",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 5,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --rib-overhang-limit 45 --stringers-per-bay 5 --stringer-height 2
```

---

## Reinforced

Close, deep ribs that stay full depth for 8 mm around each crossing and return to the skin at about 32° instead of 45°. A wider strip along the skin, zigzag stringers, and the widest seam zigzag.

![Side view of the reinforced preset](settings/preset-reinforced.png)

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 8,
  "enabled": true,
  "hole_shape": "straight",
  "lightening_holes": true,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.35,
  "rib_spacing_1": 28,
  "rib_spacing_2": 28,
  "rib_start_z": 0,
  "rib_strip": 3,
  "seam_side": "nearest",
  "seam_zigzag": 0.5,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "span",
  "stringer_height": 2,
  "stringer_position": "bay",
  "stringer_zigzag": true,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 1,
  "top_layers": 3
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --rib-spacing 28 --stagger --rib-strip 3 --contact-length 8 --rib-overhang-limit 45 --rib-return-coefficient 0.35 --stringer-height 2 --stringer-position bay --stringer-zigzag --seam-zigzag 0.5
```

---

## Maximum

Solid ribs from skin to skin, with a grid of 3 mm stringers parallel to them, the widest seam zigzag, and four closing layers. The side view cannot show that the ribs are solid.

![Side view of the maximum preset](settings/preset-maximum.png)

Four closing layers have been sliced, not printed.

Plugin:

```json
{
  "bottom_layers": 3,
  "bridge_islands": true,
  "contact_length": 3,
  "enabled": true,
  "hole_shape": "straight",
  "lightening_holes": false,
  "one_sided_ribs": false,
  "rib_angle_1": 45,
  "rib_angle_2": -45,
  "rib_end_z": 0,
  "rib_overhang_limit": 45,
  "rib_return_coefficient": 0.5,
  "rib_spacing_1": 30,
  "rib_spacing_2": 30,
  "rib_start_z": 0,
  "rib_strip": 2,
  "seam_side": "nearest",
  "seam_zigzag": 0.5,
  "slit_width": 0.02,
  "stagger_crossings": true,
  "stringer_direction": "ribs",
  "stringer_height": 3,
  "stringer_position": "bay",
  "stringer_zigzag": false,
  "stringer_zigzag_width": 2,
  "stringers_per_bay": 1,
  "top_layers": 4
}
```

Converter:

```text
uv run vase_convert.py convert wing.stl -o wing_vase.3mf --slit 0.02 --rib-spacing 30 --stagger --solid-ribs --rib-overhang-limit 45 --stringer-direction ribs --stringer-height 3 --seam-zigzag 0.5 --top-layers 4
```
