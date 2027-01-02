<img src="docs/icon.png" width="120" alt="Vase Wing icon: a wing section drawn as one line">

# Vase Wing

**[Open the online converter and viewer](https://f16v1per.github.io/vase-wing/)**: convert a wing in your browser, with nothing to install.

Turns a solid 3D model of a wing into one that prints in **spiral vase mode**: one unbroken line per layer, with crossing ribs inside and tubes for the spars.

You model an ordinary solid wing. Vase Wing cuts thin slits into it, so the single line of a vase print also draws the ribs, joins the spar holes and pockets to the skin, and closes the top. It checks every layer, and refuses the wing if any layer cannot be drawn as one line.

![Rib layout and nozzle paths of a converted wing](docs/preview.png)

*Illustration only: a generated test wing with ribs every 25 mm along the chord. The default is now 50.*

> **Experimental.** One wing has been printed, with an earlier version. See [What has been tested](#what-has-been-tested). Print a short piece first.

## Which one do I use?

| | OrcaSlicer plugin | Converter script | Website |
|---|---|---|---|
| File | `vase_wing.py` | `vase_convert.py`, which also needs `vase_wing.py` beside it | [f16v1per.github.io/vase-wing](https://f16v1per.github.io/vase-wing/) |
| Works with | OrcaSlicer only | Bambu Studio and OrcaSlicer | Bambu Studio and OrcaSlicer |
| How it works | Converts the wing each time you slice. Change the ribs in the slicer | Run one command. It writes a new 3MF to open in the slicer | Open the wing in a browser, change the settings while watching a preview, and download a new 3MF or STL. The wing stays on your computer |
| Install | Inside OrcaSlicer | One free program, `uv` | Nothing |
| **Guide** | [**Plugin guide**](docs/plugin-guide.md) | [**Converter guide**](docs/converter-guide.md) | The help beside each setting |

**Using Bambu Studio?** It has no plugins, so use the converter or the website. Do not use both on the same wing.

## Configuration

**[Configuration guide](docs/settings.md)**: every setting, with a picture of a small and a large value, a short description, and its default, minimum, and maximum.

**[Presets](docs/presets.md)**: full configurations to copy and try, from featherweight to maximum strength, with the matching converter commands.

| Small: ribs every 20 mm | Large: ribs every 60 mm |
|---|---|
| <img src="docs/settings/rib_spacing-small.png" alt="Side view of a wing with ribs every 20 mm"> | <img src="docs/settings/rib_spacing-large.png" alt="Side view of a wing with ribs every 60 mm"> |

- **Rib layout:** [spacing](docs/settings.md#rib-spacing), [angle](docs/settings.md#rib-angle), [start height](docs/settings.md#rib-start-height), [end height](docs/settings.md#rib-end-height)
- **Rib shape:** [lightening holes](docs/settings.md#lightening-holes), [strip](docs/settings.md#rib-strip), [hole shape](docs/settings.md#hole-shape), [return coefficient](docs/settings.md#rib-return-coefficient), [contact length](docs/settings.md#contact-length), [overhang limit](docs/settings.md#rib-overhang-limit), [one-sided ribs](docs/settings.md#one-sided-ribs)
- **Stringers:** [stringers per bay](docs/settings.md#stringers-per-bay), [direction](docs/settings.md#stringer-direction), [position](docs/settings.md#stringer-position), [stringer height](docs/settings.md#stringer-height), [zigzag](docs/settings.md#stringer-zigzag), [zigzag width](docs/settings.md#stringer-zigzag-width)
- **Lines:** [slit width](docs/settings.md#slit-width), [line width](docs/settings.md#line-width), [layer height](docs/settings.md#layer-height)
- **Spar holes:** [seam zigzag](docs/settings.md#seam-zigzag), [seam side](docs/settings.md#seam-side)
- **Layers:** [stagger crossings](docs/settings.md#stagger-crossings), [top layers](docs/settings.md#top-layers), [bottom layers](docs/settings.md#bottom-layers)
- **Wings that split:** [tie separate pieces](docs/settings.md#tie-separate-pieces)

## Quick start

**Plugin:**

1. In OrcaSlicer, click the menu button beside **File**, choose **Plugins**, install `vase_wing.py` as a local plugin, and activate it.
2. Stand the solid wing on end. In the process settings, open the **Others** tab and turn on **Spiral vase**.
3. **Do not skip this:** scroll almost to the bottom of the same tab. Under **Slicing Pipeline Plugin**, click **Add plugin** and choose **Vase Wing**. Without this step you get no ribs, and no error.
4. Slice.

<img src="docs/orca-slicing-pipeline.png" width="436" alt="The bottom of the Others tab in OrcaSlicer, with Vase Wing added under Slicing Pipeline Plugin">

The [plugin guide](docs/plugin-guide.md) has pictures of every step.

**Converter:** install [uv](https://docs.astral.sh/uv/), then run this in the folder with both scripts:

```text
uv run vase_convert.py convert "wing.stl" -o "wing vase.3mf" --line-width 0.42 --slit 0.02 --preview
```

Set `--line-width` to your slicer's outer wall width. Open the result **as a project**, and turn on **Spiral vase**.

> [!IMPORTANT]
> **Converter users: check the slice gap closing radius.** With `--slit 0.02`, it must be **0.004 mm**. At the usual 0.049 mm, the slicer seals the slits and **the ribs disappear**. The 3MF stores the right value if you open it **as a project**. If you import only the geometry, or use an STL, set it yourself.
>
> The OrcaSlicer plugin does not need this. It adds the ribs after OrcaSlicer has closed small gaps.

## Settings

For the plugin, click **Configure** at the bottom of the **Others** tab. For the converter, add them to the command. The [configuration guide](docs/settings.md) has a picture of each setting, with its minimum and maximum.

| What it changes | Plugin | Converter | Default |
|---|---|---|---|
| Distance between ribs along the chord, in mm. The gap between the ribs is this × cos(angle), so 35.4 mm at 50 and 45°. Larger is lighter | `rib_spacing_1`, `rib_spacing_2` | `--rib-spacing 50 50` | 50 for both sets |
| Lean of the ribs from the span, up to 89°. For one set only (a / pattern), set `rib_spacing_2` to 0, or give one `--rib-angle` | `rib_angle_1`, `rib_angle_2` | `--rib-angle 45 -45` | 45 and -45 |
| Heights where the ribs begin and stop, in mm above the bed. 0 and 0 run them the full height | `rib_start_z`, `rib_end_z` | `--rib-start-z`, `--rib-end-z` | 0, 0 |
| Openings in the ribs, to save weight | `lightening_holes` | `--solid-ribs` turns them off | On |
| Rib kept along the skin beside the openings, in mm | `rib_strip` | `--rib-strip` | 2 |
| Shape of the openings: `straight`, `arc` or `parabola`. The upper side never leans past the overhang limit | `hole_shape` | `--hole-shape` | straight |
| How far a rib may lean out as it grows, in degrees from vertical, up to 90 for no limit: the upper side of each opening, and ribs growing out of the skin | `rib_overhang_limit` | `--rib-overhang-limit` | 65 |
| How quickly a rib returns to the skin after a crossing: a straight edge leans at this × 90°, so 0.5 is 45° and 1 is at once. Arc and parabola holes are squeezed or stretched by the same amount | `rib_return_coefficient` | `--rib-return-coefficient` | 0.5 |
| Height around each crossing where the ribs stay full depth, in mm | `contact_length` | `--contact-length` | 3 |
| Each rib grows from one skin and reaches across to the other, instead of two halves meeting in the middle | `one_sided_ribs` | `--one-sided-ribs` | Off |
| Stringers: stiffeners along the span on both skins, in each bay between neighbouring rib crossings. 0 is none | `stringers_per_bay` | `--stringers-per-bay` | 1 |
| Stringers straight along the span (`span`), or parallel to each set of ribs (`ribs`), where the two sets cross in the middle of each diamond | `stringer_direction` | `--stringer-direction` | span |
| Stringers along the span centred between the rib crossings (`bay`), or in line with them (`intersection`) | `stringer_position` | `--stringer-position` | intersection |
| How far each stringer reaches in from the skin, in mm | `stringer_height` | `--stringer-height` | 1.5 |
| Stringers weave from side to side like the spar seams, by this width in mm | `stringer_zigzag`, `stringer_zigzag_width` | `--stringer-zigzag`, `--stringer-zigzag-width` | Off, 2 |
| Gap between the two lines of a rib, in mm. Smaller puts them closer together | `slit_width` | `--slit` | 0.02 in the plugin, 0.11 in the converter. **Recommended: 0.02**, which has worked well for the author |
| How far spar hole seams weave from side to side, as a part of the hole's width, up to 0.5. The two seams of a hole weave a quarter wave apart. 0 is straight | `seam_zigzag` | `--seam-zigzag` | 0.25 |
| Skin the spar holes open through: the one they sit `nearest`, or the `bottom` or `top`, found from the camber. Symmetric sections only take `nearest` | `seam_side` | `--seam-side` | nearest |
| Keeping the ribs from all crossing on one layer, by widening the second spacing up to 15% when both are equal | `stagger_crossings` | `--stagger` turns it on | Off |
| Layers that close the top. 0 leaves it open | `top_layers` | `--top-layers` | 3 |
| Solid layers at the bottom. Must match the slicer | `bottom_layers`, follows the slicer | `--bottom-layers` | 3 |
| Tying separate pieces together with a strip that you cut off | `bridge_islands` | `--no-tie` turns it off | On |
| Line width and layer height, in mm. Must match the slicer | Read from the slicer | `--line-width`, `--layer-height` | 0.45 and 0.2 in the converter |

## What your wing needs

- One closed, **solid** wing or tail panel, in millimetres: no modelled ribs, infill, or hollow skin.
- Spar holes and pockets modelled as usual.
- It can print standing on end, with the span pointing up.

It is not made for fuselages. A wing that splits into pieces near its end, such as at a notch, is tied together with a strip that you cut off after printing. Some shapes are refused, such as a wing that splits in two places.

## What has been tested

**Printed:** one 225 mm wing panel, with an earlier version. It came out complete, with two faults. Both have been changed since, but not printed again:

| Fault in the print | Change since |
|---|---|
| Straight seams along the spars split easily | Seams weave from side to side |
| Weak lines about every 12 mm, where all the ribs crossed on one layer | Crossings are spread over different layers |

**Sliced, version 0.3.4:**

- **Converter:** four parts in both Bambu Studio 02.09 and OrcaSlicer 2.5.4, from the command line. Each gave one line per layer.
- **Plugin:** its layers were sliced in OrcaSlicer 2.5.4 as a model, and the plugin was run against a stand-in for OrcaSlicer. Earlier versions have been used in the real OrcaSlicer window.

**Version 0.4.0, ribs in only part of the height:** one generated wing was sliced as a model in OrcaSlicer, from the command line. The plugin with these settings has not been confirmed in the real OrcaSlicer window. It has not been sliced in Bambu Studio or printed.

**Version 0.4.1, second rib spacing widened by at most 15%, and new defaults (ribs every 35 mm, 3 closing layers, 0.02 mm slits in the plugin):** a 100 mm rectangle and one real wing were converted and sliced in OrcaSlicer 2.5.5, from the command line. The plugin has not been run in the real OrcaSlicer window with this change. It has not been sliced in Bambu Studio or printed.

**Version 0.4.2, empty top layer no longer stops the plugin:** checked with the automatic tests and the planner only. It has not been sliced or printed.

**Version 0.4.3, pieces that stand away from the skin are tied with short legs:** checked with the automatic tests, and two real wings pass the planner. The converter accepts one of them, and refuses the other for one layer well below the tie. It has not been sliced or printed.

**Version 0.4.4, the plugin reads the bottom layer count from the profile, and hairline slots next to the skin are filled (changed in 0.4.5):** G-code from the real OrcaSlicer window showed 0.4.3 planning for 3 bottom layers while the profile printed 4, which left one-layer gaps. The fix was checked with the automatic tests, a stand-in for OrcaSlicer, and the planner on three real wings. It has not been sliced or printed.

**Version 0.4.5, hairline slots modelled just behind the skin are kept as a double wall:** five parts were sliced in the real OrcaSlicer window. It has not been printed.

**Version 0.4.6, ribs stay clear of the layer start and of the zigzag seams, and small tabs are closed at the top:** checked with the automatic tests, a simulation of the slicer's start on three real wings, and the converter on two of them. One wing with tabs was sliced in the real OrcaSlicer window at the default settings with 4 bottom layers: its layer starts do not jump, and its tabs are closed. It has not been printed.

**Version 0.4.7, closed faces have no openings behind tubes or in undercut corners:** checked with the automatic tests and the planner on three real wings. The converter still refuses one of them, for one layer at the floor of its pocket. It has not been sliced or printed.

**Version 0.4.8, ribs beside a spar tube reach its wall:** checked with the automatic tests and the planner on four real wings. It has not been sliced or printed.

**Version 0.5.0, rib opening shapes, contact length, one-sided ribs, rib overhang limit, seam zigzag up to half the hole width (it was limited to 3 mm), and the two seams of a spar hole weave out of step:** checked with the automatic tests and the converter on one generated wing and one real wing. The ribs with default settings are the same as 0.4.8. The seams differ: the upper seam of each spar hole now runs a quarter wave behind the lower one, and seams in holes wider than 12 mm weave further. It has not been sliced or printed.

**Version 0.5.1, stringers, stringers parallel to the ribs, and the rib return coefficient:** checked with the automatic tests and the converter on one generated wing. With the new settings at their defaults, stringers off and a coefficient of 0.5, the output is the same as 0.5.0. It has not been sliced or printed.

**Version 0.5.2, seam side:** the spar holes and pockets can open through the bottom or top skin, found from the camber. Checked with the automatic tests on one generated cambered wing. With the default, nearest, the output is the same as 0.5.1, apart from a new note naming the skin. It has not been sliced or printed.

**Version 0.6.0, new defaults, and rib angles up to 89°:** ribs every 50 mm in both sets, 1 stringer per bay in line with the crossings, 1.5 mm high, a rib overhang limit of 65°, and no staggering. The rib angle may now be up to 89°, where it was 60°. This follows good overhang results in the author's prints. The converter has `--stagger` to turn staggering back on. The presets keep their own settings. Checked with the automatic tests on generated wings. These defaults have not been sliced or printed together, and ribs steeper than 60° have not been sliced.

**Version 0.5.3, return coefficient for arc and parabola holes:** `rib_return_coefficient` now squeezes or stretches curved holes as well as straight ones. Checked with the automatic tests on one generated wing. At the default, 0.5, the output is the same as 0.5.2. It has not been sliced or printed. The converter also keeps a part that already stands on end the way it came in, where it used to put the larger end on the bed. Turning a converted part over in the slicer printed its filled bottom layer as a false top.

**Website:** a rewrite of the planner and converter in Rust, run in the browser as WebAssembly, with manifold doing the cut. On eight real wings it gives the same outcome as the converter: it converts the same three, within 1% of the same weight, and refuses the same five for the same reasons, though the count of failing layers can differ by a few. The three files it made open in the converter's own reader, which finds every layer one line. The page was tested in Node, not in a browser. Nothing from it has been sliced or printed. The buttons under the preset copy the settings as a converter command or as the OrcaSlicer plugin's settings, and Paste reads either back.

Development was on Windows. The automatic tests also run on Linux. Strength has not been tested.

## Files

| File | What it is |
|---|---|
| `vase_wing.py` | The OrcaSlicer plugin. It also holds the rib planner that the converter uses |
| `vase_convert.py` | The converter |
| `AGENTS.md` | Short instructions for AI agents that run the converter |
| `docs/` | The two guides, the [configuration guide](docs/settings.md), their pictures, and the icon |
| `docs/make_setting_images.py` | Draws the pictures in the configuration guide from the planner. Run it again after changing the planner |
| `tests/` | Automatic checks, run on every push |
| `engine/` | The Rust planner and converter behind the website, built to WebAssembly |
| `web/` | The website. GitHub Pages builds `engine/` and publishes it on every push to main |

## Related

The [Printable Aircraft Design Reference Library](https://github.com/f16v1per/PADRL) explains how vase-mode wings work (CONC-WING-001) and how to design one by hand (PROC-WING-001).

## License

[MIT](LICENSE)
