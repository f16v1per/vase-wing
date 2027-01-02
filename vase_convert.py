# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy>=2.0", "shapely>=2.0", "trimesh>=4.0", "manifold3d>=3.0", "scipy", "matplotlib"]
# ///
"""Convert a solid wing or tail panel into one that prints in spiral vase mode.

    python vase_convert.py inspect wing.stl
    python vase_convert.py convert wing.stl -o wing_vase.3mf --rib-spacing 35 --rib-angle 45 -45
    python vase_convert.py preview wing_vase.3mf

Every command prints one JSON object. Exit code: 0 worked, 2 this part cannot be converted
(see "reason" and "try"), 1 wrong input or an internal error. AGENTS.md explains the fields.
The rib planner is shared with the OrcaSlicer plugin: vase_wing.py must be in the same folder.
"""
import argparse
import json
import math
import sys
import time
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

import numpy as np
import shapely
import trimesh
from shapely.geometry import LineString, Polygon
from shapely.ops import unary_union

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vase_wing as core  # noqa: E402

DIRS = {"x": (0, 1), "-x": (0, -1), "y": (1, 1), "-y": (1, -1), "z": (2, 1), "-z": (2, -1)}
NS = "{http://schemas.microsoft.com/3dmanufacturing/core/2015/02}"
UNIT = {"micron": 0.001, "millimeter": 1.0, "centimeter": 10.0, "inch": 25.4, "foot": 304.8, "meter": 1000.0}


class BadInput(Exception):
    pass


# ------------------------------------------------------------------ files
def _matrix(text):
    M = np.eye(4)
    if text:
        M[:3, :] = np.array([float(v) for v in text.split()]).reshape(4, 3).T
    return M


def read_3mf(path):
    """All solid parts of a 3MF, including files that keep each object in its own model part."""
    with zipfile.ZipFile(path) as f:                  # read it all, so the file is not left open
        z = {n: f.read(n) for n in f.namelist() if n.lower().endswith(".model")}
    docs, meshes = {}, []

    def doc(name):
        name = name.lstrip("/")
        if name not in docs:
            root = ET.fromstring(z[name])
            docs[name] = (root, {o.get("id"): o for o in root.iter(NS + "object")}, UNIT.get(root.get("unit", "millimeter"), 1.0))
        return docs[name]

    def add(name, oid, M, depth=0):
        if depth > 20:
            raise BadInput("The 3MF's objects refer to each other in a loop.")
        o = doc(name)[1][oid]
        if o.get("type", "model") != "model":
            return
        m = o.find(NS + "mesh")
        if m is not None:
            V = np.array([[float(v.get(k)) for k in "xyz"] for v in m.iter(NS + "vertex")])
            T = np.array([[int(t.get(k)) for k in ("v1", "v2", "v3")] for t in m.iter(NS + "triangle")])
            meshes.append(trimesh.Trimesh(V @ M[:3, :3].T + M[:3, 3], T))
        for c in o.iter(NS + "component"):
            part = next((v for k, v in c.attrib.items() if k.endswith("}path")), name)
            add(part, c.get("objectid"), M @ _matrix(c.get("transform")), depth + 1)

    main = next(n for n in z if n.lower().endswith("3dmodel.model"))
    for item in doc(main)[0].iter(NS + "item"):
        part = next((v for k, v in item.attrib.items() if k.endswith("}path")), main)
        add(part, item.get("objectid"), _matrix(item.get("transform")))
    for m in meshes:
        m.apply_scale(docs[main][2])
    return meshes


def load(path):
    path = Path(path)
    if not path.is_file():
        raise BadInput(f"File not found: {path}")
    kind = path.suffix.lower()
    if kind == ".3mf":
        meshes = read_3mf(path)
    elif kind in (".stl", ".obj", ".ply"):
        meshes = [trimesh.load(path, force="mesh")]
    else:
        raise BadInput(f"{kind or 'This file type'} is not supported. Export the part as STL or 3MF in millimetres.")
    if len(meshes) != 1:
        raise BadInput(f"Expected one part, found {len(meshes)}. Export the wing panel on its own.")
    m = meshes[0]
    whole = m
    for digits in (5, 4, 3):                          # join corners that differ only by rounding, more loosely if needed
        m = whole.copy()
        m.merge_vertices(digits_vertex=digits)
        f = m.faces                                   # drop only collapsed triangles. Thin ones still close the mesh
        m.update_faces((f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2]))
        m.remove_unreferenced_vertices()
        if m.is_watertight:
            break
    if not len(m.faces):
        raise BadInput("The file has no solid geometry.")
    if not m.is_watertight:
        raise BadInput("The mesh has open edges, so it is not a closed solid. A slicer may still accept it. Repair it there and export it again, or export it from CAD as one solid body.")
    if m.volume < 0:
        m.invert()
    if m.extents.max() < 10:
        raise BadInput(f"The part is only {m.extents.max():.2f} units long. Export it in millimetres.")
    return m


def save(m, path, closing=None, bed=(128, 128), bottom=0):
    """closing: gap closing radius to store with the part. Bambu Studio and OrcaSlicer read it when the 3MF is opened as a project."""
    path = Path(path)
    if path.suffix.lower() == ".stl":
        m.export(path)
        return
    v = "".join(f'<vertex x="{a:.5f}" y="{b:.5f}" z="{c:.5f}"/>' for a, b, c in m.vertices.tolist())
    t = "".join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in m.faces.tolist())
    top, item, name = "", '<item objectid="1"/>', escape(path.stem, {'"': "&quot;"})
    if closing is not None or bottom:                 # the slicers attach settings to a wrapping object
        top = '<object id="2" type="model"><components><component objectid="1"/></components></object>'
        item = f'<item objectid="2" transform="1 0 0 0 1 0 0 0 1 {bed[0]} {bed[1]} 0"/>'
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>')
        z.writestr("_rels/.rels", '<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>')
        z.writestr("3D/3dmodel.model", f'<?xml version="1.0" encoding="UTF-8"?><model unit="millimeter" xml:lang="en-US" xmlns="{NS[1:-1]}"><resources><object id="1" type="model"><mesh><vertices>{v}</vertices><triangles>{t}</triangles></mesh></object>{top}</resources><build>{item}</build></model>')
        if closing is not None or bottom:
            keep = {"slice_closing_radius": closing, "bottom_shell_layers": bottom or None}
            extra = "".join(f'    <metadata key="{k}" value="{v}"/>\n' for k, v in keep.items() if v is not None)
            z.writestr("Metadata/model_settings.config", f'<?xml version="1.0" encoding="UTF-8"?>\n<config>\n  <object id="2">\n    <metadata key="name" value="{name}"/>\n    <metadata key="extruder" value="1"/>\n{extra}    <part id="1" subtype="normal_part">\n      <metadata key="name" value="{name}"/>\n      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>\n    </part>\n  </object>\n</config>\n')


# ------------------------------------------------------------------ orientation
def section(m, zs):
    return core.slice_mesh(np.asarray(m.vertices), np.asarray(m.faces), zs)


def stand(m, up):
    """Copy of the part with direction `up` pointing to +Z and its lowest point at 0, and the matrix used."""
    axis, sign = DIRS[up]
    # keep a right-handed frame, so the part is turned and never mirrored
    R = np.zeros((3, 3))
    R[2, axis] = sign
    a, b = [i for i in range(3) if i != axis]
    R[0, a], R[1, b] = 1, 1
    if np.linalg.det(R) < 0:
        R[1, b] = -1
    M = np.eye(4)
    M[:3, :3] = R
    out = m.copy()
    out.apply_transform(M)
    M2 = np.eye(4)
    M2[2, 3] = -out.bounds[0, 2]
    out.apply_transform(M2)
    return out, M2 @ M


def find_up(m):
    """Best direction to point up, with the reason: along the span. A part that already stands on end stays as it came,
    since that is how its user means to print it. One lying down stands with the end that starts in one piece on the bed."""
    ends = {}
    for a in np.argsort(m.extents)[1:]:               # never the thinnest direction
        s, _ = stand(m, "xyz"[a])
        h = s.extents[2]
        A = [q.area for q in section(s, [0.03 * h, 0.5 * h, 0.97 * h])]
        ends["xyz"[a]] = min(A[0], A[2]) / max(max(A), 1e-9)
    up = max(ends, key=ends.get)                      # across the chord a wing tapers to nothing, along the span it does not
    if up == "z":
        return "z", "standing on end as it came in, so kept that way up. --up=-z turns it over"
    s, _ = stand(m, up)
    h = s.extents[2]
    zs = np.linspace(0.1, h - 0.1, 160)
    S = section(s, zs)
    many = [len(core.parts(q, 1.0)) > 1 for q in S]
    low, high = sum(many[:80]), sum(many[80:])
    if low > high:
        return "-" + up, "the other end is split into pieces, so it goes on top"
    if high > low:
        return up, "the other end is split into pieces, so it goes on top"
    if core.fill(S[-2]).area > 1.02 * core.fill(S[1]).area:
        return "-" + up, "larger end on the bed"
    return up, "larger end on the bed"


# ------------------------------------------------------------------ building the solid
def thin(c, tol=0.004):
    """Drop rows that a straight line between their neighbours already describes."""
    keep, todo = {0, len(c) - 1}, [(0, len(c) - 1)]
    while todo:
        i, j = todo.pop()
        if j - i < 2:
            continue
        f = ((c[i + 1:j, 0] - c[i, 0]) / (c[j, 0] - c[i, 0]))[:, None]
        e = np.abs(c[i + 1:j, 1:] - c[i, 1:] - f * (c[j, 1:] - c[i, 1:])).max(1)
        k = int(e.argmax())
        if e[k] > tol:
            k += i + 1
            keep.add(k)
            todo += [(i, k), (k, j)]
    return c[sorted(keep)]


def ribbon(rows, slit):
    """Thin solid through rows of (z, x, y from, y to)."""
    V, F = [], []
    for z, x, a, b in rows:
        V += [(x - slit / 2, a, z), (x + slit / 2, a, z), (x + slit / 2, b, z), (x - slit / 2, b, z)]
    for i in range(len(rows) - 1):
        for j in range(4):
            k = (j + 1) % 4
            p, q, r, s = 4 * i + j, 4 * i + k, 4 * i + 4 + k, 4 * i + 4 + j
            F += [(p, q, r), (p, r, s)]
    e = len(V) - 4
    F += [(0, 2, 1), (0, 3, 2), (e, e + 1, e + 2), (e, e + 2, e + 3)]
    return trimesh.Trimesh(V, F, process=False)


def slab(p, z0, z1):
    m = trimesh.creation.extrude_polygon(p, z1 - z0)
    m.apply_translation((0, 0, z0))
    return m


def build(m, rec, zs, slit):
    """Subtract the planned cuts from the original mesh. Its outer skin is not remeshed."""
    c, s = math.cos(math.radians(-rec["turn"])), math.sin(math.radians(-rec["turn"]))
    M = np.eye(4)
    M[:2, :2] = [[c, -s], [s, c]]
    base = m.copy()
    base.apply_transform(M)
    dz, top = rec["dz"], zs[-1] + rec["dz"][-1] / 2
    cuts = []
    for rows in rec["slits"].values():
        rows = sorted(rows)
        i = 0
        while i < len(rows):
            j = i
            while j + 1 < len(rows) and rows[j + 1][0] == rows[j][0] + 1:
                j += 1
            a = np.array([(zs[k], x, y0, y1) for k, x, y0, y1 in rows[i:j + 1]])
            first, last = a[0].copy(), a[-1].copy()
            first[0] -= dz[rows[i][0]] / 2 + (1 if rows[i][0] == 0 else 0)
            last[0] += dz[rows[j][0]] / 2 + (1 if rows[j][0] == len(zs) - 1 else 0)
            # carry the lean on past the ends
            if len(a) > 1:
                first[1] += (a[1, 1] - a[0, 1]) / (a[1, 0] - a[0, 0]) * (first[0] - a[0, 0])
                last[1] += (a[-1, 1] - a[-2, 1]) / (a[-1, 0] - a[-2, 0]) * (last[0] - a[-1, 0])
            cuts.append(ribbon(np.vstack([first, thin(a) if len(a) > 2 else a, last]), slit))
            i = j + 1
    e = 0.002
    for i, (seat, side) in enumerate(zip(rec["seats"], rec["sides"])):
        for p in core.parts(unary_union([seat] + side), 0.005):
            cuts.append(slab(p, zs[i] - dz[i] / 2 - e, zs[i] + dz[i] / 2 + e))
    for i, combs in rec["combs"].items():
        cuts += [slab(p, zs[i] - dz[i] / 2 - e, zs[i] + dz[i] / 2 + (1 if i == len(zs) - 1 else e)) for p in combs]
    ties = [slab(p.buffer(0.01), zs[i] - dz[i] / 2 - e, min(zs[i] + dz[i] / 2 + e, top))
            for i, t in enumerate(rec["ties"]) for p in core.parts(t, 0.005)]
    ties += [slab(p.buffer(0.01, join_style=2), zs[i] - dz[i] / 2 - e, zs[i] + dz[i] / 2 + e)
             for i, t in enumerate(rec["fills"]) for p in core.parts(t)]
    B = trimesh.boolean
    if ties:
        base = B.union([base] + ties, engine="manifold")
    out = B.difference([base] + cuts, engine="manifold")
    if not len(out.faces) or not out.is_watertight:
        raise RuntimeError("The boolean cut did not give a closed solid.")
    return out, M


# ------------------------------------------------------------------ checking the finished file
def path_of(g, lw):
    return unary_union(core.parts(g)).buffer(-lw / 2 - 0.005, join_style=2)


def check(m, lh, lw, closing=0.049, loose=None):
    """Slice the finished mesh again and confirm every layer is one line, after the slicer has closed small gaps."""
    n = int(round(m.extents[2] / lh))
    zs = (np.arange(n) + 0.5) * lh
    bad, S = [], section(m, zs)
    for i, g in enumerate(S):
        g = g.buffer(closing, join_style=2).buffer(-closing, join_style=2)
        e = sorted((p.area for p in core.parts(path_of(g, lw), 1e-3)), reverse=True)
        holes = any(Polygon(r).area > 0.02 for p in core.parts(path_of(g, lw), 1e-3) for r in p.interiors)
        if not e or holes or sum(e[1:]) > 1.5 and not (i == loose and len([a for a in e if a > 0.5]) == 2):        # specks below 1.5 mm2 are left out by the slicer
            bad.append(round(float(zs[i]), 2))
        S[i] = g
    return S, zs, bad


def weight(S, zs, lw, density):
    lh = zs[1] - zs[0]
    bead = lh * (lw - lh * (1 - math.pi / 4))
    walls = sum(unary_union(core.parts(g)).buffer(-lw / 2, join_style=2).length for g in S) * bead
    return walls * density / 1000


def draw(S, zs, out, title):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(4, 1, figsize=(10, 11), height_ratios=[4, 1, 1, 1])
    b = unary_union([shapely.box(*s.bounds) for s in S if not s.is_empty]).bounds
    xs = np.arange(b[0], b[2], 0.6)
    img = np.full((len(S), len(xs)), np.nan)
    for i, s in enumerate(S):                         # how much of the thickness is slit open at each point
        f = core.fill(s.buffer(0.1, join_style=2).buffer(-0.1, join_style=2))
        if f.is_empty:
            continue
        o = f.difference(s)
        shapely.prepare(o)
        shapely.prepare(f)
        L = [LineString([(x, b[1] - 5), (x, b[3] + 5)]) for x in xs]
        t = shapely.length(shapely.intersection(f, L))
        w = np.array([shapely.box(x - 0.3, b[1] - 5, x + 0.3, b[3] + 5) for x in xs])
        d = shapely.area(shapely.intersection(o, w))
        img[i] = np.where(t > 0, d / np.maximum(t, 1e-6), np.nan)
    ax[0].imshow(img, origin="lower", extent=(b[0], b[2], zs[0], zs[-1]), cmap="Greys", vmin=-0.02, vmax=0.12, aspect="equal", interpolation="nearest")
    ax[0].set_title(title + "\nSide view: dark = rib or tube wall", fontsize=10)
    ax[0].set_ylabel("height in the print, mm")
    for a, f in zip(ax[1:], (0.15, 0.5, 0.97)):
        i = int(f * (len(S) - 1))
        for p in core.parts(S[i].buffer(-0.225, join_style=2)):
            a.plot(*p.exterior.xy, "-", color="#1f5fa8", lw=0.9)
        a.set_aspect("equal")
        a.set_title(f"Nozzle path at {zs[i]:.0f} mm", fontsize=9)
    fig.tight_layout()
    fig.savefig(out, dpi=80)
    plt.close(fig)


# ------------------------------------------------------------------ commands
def advice(text):
    t = text.lower()
    if "seam_side" in t and "symmetric" in t:
        return "Use --seam-side nearest: this section has no camber, so it has no top or bottom."
    if "seam_side nearest" in t:
        return "Try --seam-side nearest, which lets the seams move to the other skin. Otherwise try --rib-spacing 40 or 50, or a smaller --line-width."
    if "bridge_islands" in t:
        return "Convert again without --no-tie."
    if "rib_start_z" in t:
        return "Use --rib-start-z and --rib-end-z heights within the print, with the end above the start. 0 means the bed and the top."
    if "rib_angle" in t:
        return "Use --rib-angle values from -89 to 89."
    if "no room to lean" in t:
        return "Raise --rib-overhang-limit, use smaller --rib-angle values, or leave out --stringer-zigzag."
    if "stringer" in t:
        return "Use --stringers-per-bay from 0 to 10 with ribs turned on, fewer of them or a larger --rib-spacing if they are too close, a --stringer-height from 0.5 to 20, and a --stringer-zigzag-width from 0.6 mm up to the gap between stringers."
    if "rib_spacing" in t:
        return "Use --rib-spacing values of 5 or more."
    if "contact_length" in t:
        return "Use a --contact-length from 0 to 50."
    if "rib_return_coefficient" in t:
        return "Use a --rib-return-coefficient from 0 to 1, where 0.5 is 45 degrees."
    if "rib_overhang_limit" in t:
        return "Use a --rib-overhang-limit above 0 and up to 90, where 90 means no limit."
    if "other end" in t:
        return "Convert again with --up pointing the opposite way."
    if "cannot be drawn as one line" in t:
        return "Try --rib-spacing 40 or 50, or a smaller --line-width. If the same heights fail, a wall there needs to be thicker in the CAD model."
    if "does not look like a wing" in t:
        return "Set --up to the span direction, or the part is not a wing or tail panel."
    if "splits" in t or "overlap" in t:
        return "Split the panel at that height in CAD and convert the pieces separately."
    return "Correct the setting named in the reason."


def inspect(a):
    m = load(a.input)
    up, why = find_up(m)
    s, _ = stand(m, up)
    h = s.extents[2]
    zs = np.linspace(0.1, h - 0.1, 80)
    S = section(s, zs)
    many = [round(float(z), 1) for z, g in zip(zs, S) if len(core.parts(g, 1.0)) > 1]
    mid = S[40]
    q = np.array(core.fill(mid).minimum_rotated_rectangle.exterior.coords)
    sides = sorted(np.linalg.norm(np.diff(q[:3], axis=0), axis=1).tolist(), reverse=True)
    holes = sorted((round(Polygon(r).area, 1) for p in core.parts(mid) for r in p.interiors if Polygon(r).area > 0.5), reverse=True)
    wing = sides[0] >= 2 * sides[1]
    return {"ok": True, "size_mm": np.round(m.extents, 1).tolist(), "solid_volume_cm3": round(m.volume / 1000, 1),
            "suggested_up": up, "why": why, "print_height_mm": round(float(h), 1),
            "mid_span": {"chord_mm": round(sides[0], 1), "thickness_mm": round(sides[1], 1), "hole_areas_mm2": holes[:10]},
            "splits_into_pieces_mm": [many[0], many[-1]] if many else None,
            "looks_like_wing": wing, "solid_fraction_mid_span": round(mid.area / core.fill(mid).area, 2)}


def config(a):
    """The planner's settings from the convert command's options."""
    sp = a.rib_spacing * 2 if len(a.rib_spacing) == 1 else a.rib_spacing
    ang = a.rib_angle if len(a.rib_angle) == 2 else a.rib_angle * 2
    if len(a.rib_angle) == 1:
        sp = [sp[0], 0]                               # one angle means one set of ribs
    return {**core.DEFAULTS, "rib_spacing_1": sp[0], "rib_spacing_2": sp[1], "rib_angle_1": ang[0], "rib_angle_2": ang[1],
            "rib_start_z": a.rib_start_z, "rib_end_z": a.rib_end_z,
            "slit_width": a.slit, "rib_strip": a.rib_strip, "lightening_holes": not a.solid_ribs, "bridge_islands": not a.no_tie,
            "top_layers": a.top_layers, "bottom_layers": a.bottom_layers, "seam_zigzag": a.seam_zigzag, "stagger_crossings": a.stagger and not a.no_stagger,
            "hole_shape": a.hole_shape, "contact_length": a.contact_length, "one_sided_ribs": a.one_sided_ribs,
            "rib_overhang_limit": a.rib_overhang_limit, "stringers_per_bay": a.stringers_per_bay, "stringer_height": a.stringer_height,
            "stringer_zigzag": a.stringer_zigzag, "stringer_zigzag_width": a.stringer_zigzag_width,
            "rib_return_coefficient": a.rib_return_coefficient, "stringer_position": a.stringer_position,
            "stringer_direction": a.stringer_direction, "seam_side": a.seam_side}


def convert(a):
    t0 = time.time()
    if len(a.rib_spacing) > 2 or len(a.rib_angle) > 2:
        raise BadInput("Give one or two values for --rib-spacing and --rib-angle.")
    if not 0.05 <= a.layer_height <= 0.6 or not 0.2 <= a.line_width <= 2:
        raise BadInput("--layer-height must be 0.05 to 0.6 and --line-width 0.2 to 2.")
    if not 0.02 <= a.slit <= 0.3:
        raise BadInput("--slit must be 0.02 to 0.3.")
    closing = 0.049 if a.slit >= 0.1 else 0.004       # slicers seal gaps up to twice this value
    src = Path(a.input)
    out = Path(a.output) if a.output else src.with_name(src.stem + "_vase.3mf")
    if out.suffix.lower() not in (".3mf", ".stl"):
        raise BadInput("The output must end in .3mf or .stl.")
    if out.exists() and (not a.force or out.resolve() == src.resolve()):
        raise BadInput(f"{out} already exists. Choose another -o" + ("." if out.resolve() == src.resolve() else ", or add --force."))
    png = out.with_name(out.stem + "_preview.png")
    if a.preview and png.exists() and not a.force:
        raise BadInput(f"{png} already exists. Choose another -o, or add --force.")
    m0 = load(src)
    up, why = (a.up, "chosen by the caller") if a.up != "auto" else find_up(m0)
    m, M = stand(m0, up)
    cfg = config(a)
    n = int(round(m.extents[2] / a.layer_height))
    zs = (np.arange(n) + 0.5) * a.layer_height
    zs = zs[zs < m.extents[2]]
    rec = {}
    _, notes = core.plan(section(m, zs), zs, a.line_width, cfg, rec)
    zs = zs[:len(rec["dz"])]                          # empty layers at the top are left out of the plan
    solid, R = build(m, rec, zs, a.slit)
    S, z2, bad = check(solid, a.layer_height, a.line_width, closing, rec["loose"])
    res = {"ok": not bad, "output": str(out), "up": up, "why_up": why, "layers": len(z2),
           "print_height_mm": round(float(m.extents[2]), 1), "estimated_weight_g": round(weight(S, z2, a.line_width, a.density), 1),
           "triangles": len(solid.faces), "layers_not_one_line": len(bad), "notes": notes[1:],
           "slicer": {"spiral_vase": True, "layer_height": a.layer_height, "line_width": a.line_width, "bottom_layers": a.bottom_layers or 3}}
    if a.slit < 0.1:
        res["slicer"]["slice_gap_closing_radius"] = closing
        res["notes"].insert(0, (f"The 3MF stores a slice gap closing radius of {closing} mm. Bambu Studio and OrcaSlicer use it only if the file is OPENED AS A PROJECT. If it is imported as geometry, set it by hand, or the ribs disappear."
                                if out.suffix.lower() == ".3mf" else f"SET THE SLICE GAP CLOSING RADIUS TO {closing} mm. At the usual 0.049 the slicer seals these slits, and the ribs disappear."))
    if bad:
        res.update(reason=f"The finished solid has {len(bad)} layers that are not one line, from {bad[0]} to {bad[-1]} mm. No file was written.",
                   **{"try": "Try --rib-spacing 40 or 50."})
        res.pop("output")
        return res
    if a.original_coords:
        solid.apply_transform(np.linalg.inv(R @ M))
        res["pose"] = f"original CAD position. Turn {up} upward before printing"
    else:
        solid.apply_translation((*-solid.bounds.mean(0)[:2], 0))
        res["pose"] = "ready to print, standing on the bed"
    save(solid, out, closing if a.slit < 0.1 else None, (0, 0) if a.original_coords else (128, 128), a.bottom_layers)
    if a.preview:
        draw(S[::max(1, len(S) // 250)], z2[::max(1, len(S) // 250)], png, out.name)
        res["preview"] = str(png)
    res["seconds"] = round(time.time() - t0)
    return res


def preview(a):
    out = Path(a.output) if a.output else Path(a.input).with_name(Path(a.input).stem + "_preview.png")
    if out.suffix.lower() != ".png":
        raise BadInput("The preview output must end in .png.")
    if out.exists() and not a.force:
        raise BadInput(f"{out} already exists. Choose another -o, or add --force.")
    m = load(a.input)
    if a.up != "z":
        m, _ = stand(m, a.up)
    m.apply_translation((0, 0, -m.bounds[0, 2]))
    zs = np.linspace(0.1, m.extents[2] - 0.1, 250)
    S = section(m, zs)
    turn = core._chord_angle(S)
    draw([shapely.affinity.rotate(s, -turn, origin=(0, 0)) for s in S], zs, out, Path(a.input).name)
    return {"ok": True, "preview": str(out)}


class Parser(argparse.ArgumentParser):
    def error(self, message):
        raise BadInput(message)


def parser():
    p = Parser(description="Convert a solid wing or tail panel for spiral vase printing.", allow_abbrev=False)
    sub = p.add_subparsers(dest="cmd", required=True, parser_class=Parser)
    q = sub.add_parser("inspect", help="report size, holes and print direction")
    q.add_argument("input")
    q = sub.add_parser("convert", help="make the vase-mode solid and check every layer")
    q.add_argument("input")
    q.add_argument("-o", "--output", help=".3mf or .stl (default: <input>_vase.3mf)")
    q.add_argument("--up", choices=["auto", *DIRS], default="auto", help="direction of the CAD model that points up in the print; write --up=-x for negatives. auto keeps a part that already stands on end the way it came in, and stands one lying down along its span, larger end on the bed")
    q.add_argument("--rib-spacing", type=float, nargs="+", default=[50.0], metavar="MM", help="along the chord; one value for both sets, or two")
    q.add_argument("--rib-angle", type=float, nargs="+", default=[45.0, -45.0], metavar="DEG", help="from the span; one value makes a single set")
    q.add_argument("--rib-start-z", type=float, default=0.0, metavar="MM", help="height above the bed where the ribs begin, growing out of the skin at --rib-overhang-limit; 0 is the bed")
    q.add_argument("--rib-end-z", type=float, default=0.0, metavar="MM", help="height above the bed where the ribs stop; 0 is the top")
    q.add_argument("--rib-strip", type=float, default=2.0, metavar="MM", help="rib kept along the skin beside the lightening holes")
    q.add_argument("--solid-ribs", action="store_true", help="no lightening holes")
    q.add_argument("--hole-shape", choices=["straight", "arc", "parabola"], default="straight", help="edge of the lightening holes; the upper side never leans past --rib-overhang-limit")
    q.add_argument("--rib-return-coefficient", type=float, default=0.5, metavar="C", help="how quickly a rib returns to the skin: a straight edge leans at C x 90 degrees, so 0.5 is 45 and 1 returns at once; arc and parabola holes are squeezed or stretched by the same amount; the upper side still keeps to --rib-overhang-limit")
    q.add_argument("--rib-overhang-limit", type=float, default=65.0, metavar="DEG", help="degrees from vertical that a rib may lean out as it grows; 90 means no limit")
    q.add_argument("--contact-length", type=float, default=3.0, metavar="MM", help="height around each crossing where the ribs stay full depth")
    q.add_argument("--one-sided-ribs", action="store_true", help="each rib grows from one skin and reaches across to the other")
    q.add_argument("--stringers-per-bay", type=int, default=1, metavar="N", help="straight stiffeners along the span on both skins, in each gap between the lines where ribs cross; 0 is none")
    q.add_argument("--stringer-height", type=float, default=1.5, metavar="MM", help="how far each stringer reaches in from the skin")
    q.add_argument("--stringer-direction", choices=["span", "ribs"], default="span", help="span: stringers straight along the span; ribs: parallel to each set of ribs, crossing in the middle of each diamond")
    q.add_argument("--stringer-position", choices=["bay", "intersection"], default="intersection", help="bay: stringers centred between neighbouring rib crossings; intersection: in line with the crossings")
    q.add_argument("--stringer-zigzag", action="store_true", help="stringers weave from side to side like the spar seams")
    q.add_argument("--stringer-zigzag-width", type=float, default=2.0, metavar="MM", help="side to side width of the stringer zigzag, 0.6 mm up to the gap between stringers")
    q.add_argument("--seam-zigzag", type=float, default=0.25, metavar="PART", help="tube seams sweep side to side by this part of the hole width, up to 0.5; 0 keeps them straight")
    q.add_argument("--seam-side", choices=["nearest", "bottom", "top"], default="nearest", help="skin the spar holes and pockets open through: the one they sit nearest, or the bottom or top, found from the camber; one-sided ribs grow from it too")
    q.add_argument("--top-layers", type=int, default=3, metavar="N", help="close upward-facing ends with N layers; 0 leaves them open")
    q.add_argument("--stagger", action="store_true", help="widen the second of two equal rib spacings by up to 15%% so the ribs do not all cross on one layer")
    q.add_argument("--no-stagger", action="store_true", help="keep equal rib spacings exactly (the default); overrides --stagger")
    q.add_argument("--no-tie", action="store_true", help="refuse a wing that splits into pieces instead of tying it together")
    q.add_argument("--layer-height", type=float, default=0.2, metavar="MM")
    q.add_argument("--line-width", type=float, default=0.45, metavar="MM")
    q.add_argument("--bottom-layers", type=int, default=3, metavar="N", help="solid bottom layers the slicer will print. The last is filled so every layer above starts at the edge of the wing. 0 leaves it alone")
    q.add_argument("--slit", type=float, default=0.11, metavar="MM", help="gap between the two lines of a rib; below 0.1 also needs a lower gap closing radius in the slicer")
    q.add_argument("--density", type=float, default=1.24, metavar="G/CM3", help="for the weight estimate (PLA 1.24)")
    q.add_argument("--original-coords", action="store_true", help="keep the CAD position instead of standing the part up")
    q.add_argument("--preview", action="store_true", help="also save a PNG")
    q.add_argument("--force", action="store_true", help="replace an existing output file")
    q = sub.add_parser("preview", help="save a PNG of a converted part")
    q.add_argument("input")
    q.add_argument("-o", "--output")
    q.add_argument("--up", choices=list(DIRS), default="z")
    q.add_argument("--force", action="store_true", help="replace an existing PNG")
    return p


def main():
    code = 0
    try:
        a = parser().parse_args()
        res = {"inspect": inspect, "convert": convert, "preview": preview}[a.cmd](a)
        code = 0 if res["ok"] else 2
    except core.Refuse as e:
        res, code = {"ok": False, "reason": str(e).split(" Set bridge_islands")[0], "try": advice(str(e))}, 2
    except BadInput as e:
        res, code = {"ok": False, "reason": str(e), "try": "Correct the input. Run with --help for the options."}, 1
    except Exception as e:
        res, code = {"ok": False, "reason": f"Internal error: {type(e).__name__}: {e}", "try": "Report this. The part was not converted."}, 1
    print(json.dumps(res))
    sys.exit(code)


if __name__ == "__main__":
    main()
