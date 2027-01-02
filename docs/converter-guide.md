# Converter guide: Bambu Studio and OrcaSlicer

This guide takes a solid wing panel from your CAD program to a sliced vase-mode print. You type a few commands, but you do not need to know Python. The commands are for Windows. [Notes for macOS and Linux](#macos-and-linux) are at the end.

> **Experimental.** One wing has been printed, with an earlier version of this tool. It came out complete, but its spar seams split easily and it had weak lines at the rib crossings. The changes meant to fix that have only been sliced. Print a short piece first (step 7).

## What you need

- A wing or tail panel saved as an **STL or 3MF**, in millimetres.
  - It must be **one solid body**: no ribs, infill, or hollow skin. The tool adds those.
  - Model the holes for spar tubes and the pockets as usual.
- Bambu Studio or OrcaSlicer.
- An internet connection the first time, to download the parts the tool needs.

## 1. Install uv (once)

[uv](https://docs.astral.sh/uv/) is a free program that downloads Python and everything else the tool needs.

1. Press the Windows key, type `PowerShell`, and open it.
2. Paste this and press Enter:

   ```powershell
   winget install --id astral-sh.uv -e
   ```

3. Close PowerShell and open it again, so it can find uv.

## 2. Get the tool (once)

1. On the main page of this repository, choose **Code**, then **Download ZIP**.
2. Unzip it. Keep `vase_convert.py` and `vase_wing.py` together.

## 3. Open PowerShell in the tool's folder

In File Explorer, open the folder that holds `vase_convert.py`, click the address bar, type `powershell`, and press Enter.

## 4. Check your wing

```powershell
uv run vase_convert.py inspect "C:\path\to\wing.stl"
```

**To get a path:** hold Shift, right-click the file, and choose **Copy as path**. Paste it in place of the example. Keep the quotes, because file names often contain spaces.

Look at three things in the answer:

| Look for | It should be |
|---|---|
| `"ok"` | `true` |
| `"size_mm"` | The size of your wing in millimetres |
| `"suggested_up"` | The direction in your model that will point up in the print. A model that already stands on end keeps the way it came in. If it is wrong, add `--up` in the next step |

## 5. Convert it

**Bambu Studio**, with its usual 0.42 mm outer wall:

```powershell
uv run vase_convert.py convert "C:\path\to\wing.stl" -o "C:\path\to\wing vase.3mf" --line-width 0.42 --slit 0.02 --preview
```

**OrcaSlicer**, if you are not using the [plugin](plugin-guide.md), with a 0.45 mm outer wall:

```powershell
uv run vase_convert.py convert "C:\path\to\wing.stl" -o "C:\path\to\wing vase.3mf" --line-width 0.45 --slit 0.02 --preview
```

`--line-width` must match the outer wall width in your slicer profile. If your layers are not 0.2 mm, add `--layer-height` with your value.

This took about a minute for a 225 mm panel. Then read the answer:

- **`"ok": true`** means the file was written.
- **`"ok": false`** means nothing was written. `"reason"` says why, and `"try"` says what to change. See [If something goes wrong](#if-something-goes-wrong).
- **`"notes"`** may mention a strip marked **CUT OFF AFTER PRINTING**. It holds separate pieces of the wing together while they print. It is not part of the wing.

`--preview` also saves a picture named `wing vase_preview.png`. Open it to check that the ribs look the way you want.

## 6. Slice it

1. Open the 3MF with **File > Open Project**. If you are asked, choose **Open as project**, not **Import geometry only**. The file stores two settings that the ribs depend on, and importing only the geometry loses them.
2. Choose your printer, filament, and process. Do not rotate or scale the wing. It is already standing the right way up.
3. Turn on **Spiral vase**, under **Others**. If the slicer offers to change other settings to suit it, accept.
4. Check these settings. If you cannot find one, use the settings search.

   | Setting | Value |
   |---|---|
   | Layer height | 0.2 mm, or the value you gave with `--layer-height` |
   | Outer wall line width | The value you gave with `--line-width` |
   | Bottom shell layers | 3 |
   | Slice gap closing radius | 0.004 mm |
   | Supports | Off |
   | Vase Wing plugin | Not selected. The ribs are already in the model |

   The file stores the bottom shell layers and the slice gap closing radius with the part, so look for them in the settings of the part, not of the whole print. If they are not there, set them by hand.
5. Slice, then look through the preview with the layer slider.

![One layer with its ribs, and the same layer with the slits sealed](ribs.png)

*Illustration only. One layer of a generated test wing. Its shape and hole positions are not design recommendations.*

Check these before you print:

- **The ribs are there**, as in the upper picture. If they are missing, the slice gap closing radius is too large.
- **There are no travel moves** above the bottom layers, apart from the end of the last layer. Turn on travel moves in the preview to see them.
- **The start of each layer stays at one thin edge of the wing** all the way up.
- **Layers near the heights listed under "Walls that start over air"** look acceptable. Short lengths of line there may sag.

## 7. Print a short piece first

Vase wings depend on two thin lines fusing together, and that varies with filament and printer.

1. In your slicer, cut the **original solid wing** to a piece about 40 to 50 mm tall that includes a spar hole. Export that piece as an STL.
2. Convert and slice it as in steps 5 and 6.
3. Print it. Then try to pull a rib and a spar seam apart, and slide the spar tube in.

If the lines separate, raise the flow a little and print the piece again.

## 8. Print the wing

Print the full panel with the settings that worked. Afterwards, cut off any strip the notes told you about, and test fit the spars.

## Changing the ribs

Add these to the `convert` command. Add `--force` as well to replace the file you made before. The [configuration guide](settings.md) has a picture of every option, with its minimum and maximum.

| To get | Add |
|---|---|
| A lighter wing | `--rib-spacing 45` |
| Closer ribs | `--rib-spacing 25` |
| Second spacing [up to 15% wider](plugin-guide.md#rib-spacing) when both are equal, so the ribs do not all cross on one layer. Off by default | `--stagger` |
| Ribs at other angles | `--rib-angle 30 -50` |
| More rib along the skin | `--rib-strip 4` |
| Ribs only between two heights in the print, in mm | `--rib-start-z 20 --rib-end-z 150` |
| Ribs without openings | `--solid-ribs` |
| Rounded openings in the ribs | `--hole-shape arc` or `--hole-shape parabola` |
| Openings closer to round on both sides, with steeper overhangs | `--hole-shape arc --rib-overhang-limit 60` |
| No overhang limit on the ribs, for printers that bridge well | `--rib-overhang-limit 90` |
| Ribs that stay full depth further either side of each crossing | `--contact-length 8` |
| Ribs that reach from one skin to the other, instead of two halves meeting in the middle | `--one-sided-ribs` |
| Spar hole seams on the bottom skin, out of sight. Needs a cambered wing | `--seam-side bottom` |
| Stringers along the span in each bay, to keep the skin from bowing | `--stringers-per-bay 1 --stringer-height 2` |
| Stringers that weave like the spar seams | `--stringers-per-bay 1 --stringer-zigzag --stringer-zigzag-width 2` |
| Stringers in line with the rib crossings, instead of between them | `--stringers-per-bay 1 --stringer-position intersection` |
| Stringers parallel to the ribs, crossing in the middle of each diamond | `--stringers-per-bay 1 --stringer-direction ribs` |
| Ribs that drop straight back to the skin after each crossing | `--rib-return-coefficient 1` |
| One set of ribs, a / pattern instead of an X | `--rib-angle 45` |
| Open ends, with no closing layers | `--top-layers 0` |

These values show how the options work. They are not recommended sizes. For combinations of options checked with the planner, though not yet printed, see [Presets](presets.md). To see every option, run `uv run vase_convert.py convert --help`, or read the table in [AGENTS.md](../AGENTS.md).

## If something goes wrong

| What you see | What to do |
|---|---|
| `uv` is not recognized | Close PowerShell and open it again. If that does not help, repeat step 1 |
| `File not found` | Copy the path again, and keep the quotes around it |
| `already exists` | Choose another name after `-o`, or add `--force` |
| `The mesh has open edges` | Repair the mesh in your slicer and export it again, or export one solid body from CAD |
| `Expected one part, found ...` | Export the wing on its own |
| `The part is only ... units long` | Export it in millimetres |
| `does not look like a wing standing on end` | Choose the direction yourself, such as `--up x` or `--up=-x`. Its span must point up |
| `layers cannot be drawn as one line` | Follow `"try"` in the answer. If the model already contains ribs or slits, use the solid version instead |
| The ribs are missing in the slicer | Set the slice gap closing radius to 0.004 mm |
| A gap one layer high runs around the wing | Check that bottom shell layers matches `--bottom-layers`, which is 3 unless you changed it |

## macOS and Linux

Install uv with the command on [its website](https://docs.astral.sh/uv/getting-started/installation/). Open a terminal in the folder that holds `vase_convert.py`, and use the same `uv run` commands with your own file paths. On Linux, only the automatic tests have been run. macOS has not been tried.
