<img src="docs/icon.png" width="120" alt="Vase Wing icon: a wing section drawn as one line">

# Vase Wing

Turns a solid 3D model of a wing into one that prints in **spiral vase mode**: one unbroken line per layer, with crossing ribs inside and tubes for the spars.

You model an ordinary solid wing. Vase Wing cuts thin slits into it, so the single line of a vase print also draws the ribs, joins the spar holes and pockets to the skin, and closes the top. It checks every layer, and refuses the wing if any layer cannot be drawn as one line.

![Rib layout and nozzle paths of a converted wing](docs/preview.png)

*Illustration only: a generated test wing at the default settings.*

> **Experimental.** One wing has been printed, with an earlier version. See [What has been tested](#what-has-been-tested). Print a short piece first.

## Which one do I use?

| | OrcaSlicer plugin | Converter script |
|---|---|---|
| File | `vase_wing.py` | `vase_convert.py`, which also needs `vase_wing.py` beside it |
| Works with | OrcaSlicer only | Bambu Studio and OrcaSlicer |
| How it works | Converts the wing each time you slice. Change the ribs in the slicer | Run one command. It writes a new 3MF to open in the slicer |
| Install | Inside OrcaSlicer | One free program, `uv` |
| **Guide** | [**Plugin guide**](docs/plugin-guide.md) | [**Converter guide**](docs/converter-guide.md) |

**Using Bambu Studio?** It has no plugins, so use the converter. Do not use both on the same wing.

## Quick start

**Plugin:** in OrcaSlicer, open **File > Plugins**, install `vase_wing.py` as a local plugin, and activate it. Stand the solid wing on end, turn on **Spiral vase**, select **Vase Wing** as the slicing pipeline plugin, and slice.

**Converter:** install [uv](https://docs.astral.sh/uv/), then run this in the folder with both scripts:

```text
uv run vase_convert.py convert "wing.stl" -o "wing vase.3mf" --line-width 0.42 --slit 0.02 --preview
```

Set `--line-width` to your slicer's outer wall width. Open the result **as a project**, and turn on **Spiral vase**.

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

Development was on Windows. The automatic tests also run on Linux. Strength has not been tested.

## Files

| File | What it is |
|---|---|
| `vase_wing.py` | The OrcaSlicer plugin. It also holds the rib planner that the converter uses |
| `vase_convert.py` | The converter |
| `AGENTS.md` | Short instructions for AI agents that run the converter |
| `docs/` | The two guides, their pictures, and the icon |
| `tests/` | Automatic checks, run on every push |

## Related

The [Printable Aircraft Design Reference Library](https://github.com/f16v1per/PADRL) explains how vase-mode wings work (CONC-WING-001) and how to design one by hand (PROC-WING-001).

## License

[MIT](LICENSE)
