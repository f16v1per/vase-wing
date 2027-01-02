# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy>=2.0", "shapely>=2.0", "trimesh>=4.0", "manifold3d>=2.4", "scipy", "matplotlib"]
# ///
"""Draws the pictures in docs/settings.md from real planner output.

    uv run docs/make_setting_images.py            all pictures
    uv run docs/make_setting_images.py rib_strip  only the pictures whose name starts with rib_strip

Every picture comes from the same generated wing, so they can be compared. Run it again after changing the planner.
"""
import math
import sys
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import shapely
import trimesh
from shapely import affinity
from shapely.geometry import Point, Polygon, box

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import vase_convert as vc  # noqa: E402

core = vc.core
OUT = ROOT / "docs" / "settings"
WING_C, SKIN_C, RIB_C, SEAM_C, HOLE_C, MARK_C = "#e4e4e4", "#5a5a5a", "#e07b39", "#1f6fb4", "#cfe3f5", "#c0392b"
STRINGER_C = "#2e8b57"
DPI = 100


def wing(span=80.0, chord=120.0, notch=False):
    """Straight wing, 15% thick, with two spar holes, standing on end. notch: the top 15 mm splits into two pieces."""
    x = (1 - np.cos(np.linspace(0, np.pi, 80))) / 2
    y = 0.75 * (0.2969 * np.sqrt(x) - 0.126 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1015 * x**4)
    outline = np.r_[np.c_[x, y], np.c_[x, -y][::-1]] * chord
    p = Polygon(outline).buffer(0).difference(Point(36, 0).buffer(4)).difference(Point(80, 0).buffer(2.5))
    m = trimesh.creation.extrude_polygon(p, span)
    if notch:
        m = m.difference(trimesh.creation.box((3, 60, 30), trimesh.transformations.translation_matrix((60, 0, span))))
    return m


_cache = {}


def plan(lw=0.45, lh=0.2, notch=False, **kw):
    """Plan the wing with these settings. Returns (rec, zs, lw) or (message, zs, lw) if it is refused."""
    key = (lw, lh, notch, tuple(sorted(kw.items())))
    if key not in _cache:
        m = wing(notch=notch)
        zs = (np.arange(int(round(m.extents[2] / lh))) + 0.5) * lh
        zs = zs[zs < m.extents[2]]
        cfg = {**core.DEFAULTS, **kw}
        rec = {}
        try:
            core.plan(vc.section(m, zs), zs, lw, cfg, rec)
            rec["x0"] = min(g.bounds[0] for g in rec["section"] if not g.is_empty)
            for (kind, k), rows in rec["slits"].items():
                rec["slits"][(kind, k)] = [(i, x - rec["x0"], y0, y1) for i, x, y0, y1 in rows]
            _cache[key] = rec, zs[:len(rec["dz"])], lw
        except core.Refuse as e:
            _cache[key] = str(e), zs, lw
    return _cache[key]


def frame(rec, g):
    """A layer with its chord starting at 0. The records are already in the planner's frame: chord along x, thickness along y."""
    return affinity.translate(g, -rec["x0"])


def save(fig, name):
    OUT.mkdir(parents=True, exist_ok=True)
    fig.savefig(OUT / f"{name}.png", dpi=DPI)
    plt.close(fig)
    print("wrote", name)


def refused(name, title, msg):
    fig, ax = plt.subplots(figsize=(6, 4.2))
    ax.set_axis_off()
    ax.set_title(title, fontsize=12, loc="left")
    ax.text(0.5, 0.55, "Refused", ha="center", fontsize=20, color=MARK_C, transform=ax.transAxes)
    ax.text(0.5, 0.35, "\n".join(_wrap(msg, 60)), ha="center", va="top", fontsize=9, transform=ax.transAxes)
    fig.tight_layout()
    save(fig, name)


def _wrap(s, n):
    out, line = [], ""
    for w in s.split():
        if len(line) + len(w) > n:
            out.append(line)
            line = ""
        line += (" " if line else "") + w
    return out + [line]


def ribs_of(rec):
    """Each rib as {layer: x}, with its set: +1 or -1 by which way it leans."""
    by = {}
    for (kind, k), rows in rec["slits"].items():
        if kind == "rib":
            for i, x, _, _ in rows:
                by.setdefault(abs(k), {})[i] = x
    out = []
    for k, xs in by.items():
        ii = sorted(xs)
        if len(ii) > 5:
            lean = np.sign(xs[ii[-1]] - xs[ii[0]]) or 1
            out.append((k, xs, lean))
    return out


# ------------------------------------------------------------------ views
def layout(name, title, rec, zs, marks=False, note=None):
    """Side view of the whole panel: chord across, print height up. Ribs, spar holes and seams."""
    fig, ax = plt.subplots(figsize=(6, 4.2))
    L = [frame(rec, g) for g in rec["layers"]]
    b = [g.bounds for g in L]
    ax.fill_betweenx(zs, [q[0] for q in b], [q[2] for q in b], color=WING_C, lw=0)
    for i in range(0, len(zs), 2):                    # spar holes
        for p in core.parts(frame(rec, rec["section"][i])):
            for r in p.interiors:
                x0, _, x1, _ = Polygon(r).bounds
                if x1 - x0 > 2:
                    ax.fill_between([x0, x1], zs[i] - 0.2, zs[i] + 0.2, color=HOLE_C, lw=0)
    R = ribs_of(rec)
    for k, xs, lean in R:
        ii = sorted(xs)
        ax.plot([xs[i] for i in ii], [zs[i] for i in ii], ".", ms=1.2, color=RIB_C)
    for (kind, k), rows in rec["slits"].items():
        if kind in ("join", "web", "stringer"):
            rows = sorted(rows)
            ax.plot([r[1] for r in rows], [zs[r[0]] for r in rows], ".", ms=1, color=STRINGER_C if kind == "stringer" else SEAM_C)
    if marks:                                         # crossings, and the heights they fall on
        hz = []
        A = [r for r in R if r[2] > 0]
        B = [r for r in R if r[2] < 0]
        for _, a, _ in A:
            for _, c, _ in B:
                common = sorted(set(a) & set(c))
                for i, j in zip(common, common[1:]):
                    if j == i + 1 and (a[i] - c[i]) * (a[j] - c[j]) <= 0:
                        ax.plot(a[i], zs[i], "o", ms=4, mfc="none", color=MARK_C)
                        hz.append(zs[i])
        x1 = max(q[2] for q in b)
        for z in hz:
            ax.plot([x1 + 2, x1 + 8], [z, z], "-", color=MARK_C, lw=1)
        ax.text(x1 + 5, zs[-1] + 2, "crossing\nheights", ha="center", va="bottom", fontsize=7, color=MARK_C)
    ax.set_aspect("equal")
    ax.set_xlabel("along the chord, mm")
    ax.set_ylabel("print height, mm")
    ax.set_title(title, fontsize=12, loc="left")
    if note:
        ax.text(0.0, -0.22, note, transform=ax.transAxes, fontsize=8, color="#444", va="top")
    fig.tight_layout()
    save(fig, name)


def pick_rib(rec, zs, at=60.0):
    """The rib nearest the given chord position at half height, away from the spar holes."""
    mid = len(zs) // 2
    best = None
    for k, xs, lean in ribs_of(rec):
        if mid in xs:
            d = abs(xs[mid] - at)
            if best is None or d < best[0]:
                best = (d, k, lean)
    return best[1], best[2]


def profile(name, title, rec, zs, lw, window=(29, 57), k=None, note=None):
    """One rib, looking square at it: thickness of the wing across, print height up. Openings show as gaps."""
    if k is None:
        k, _ = pick_rib(rec, zs)
    rows = {}
    for sign in (1, -1):
        for i, x, y0, y1 in rec["slits"].get(("rib", sign * k), []):
            rows.setdefault(i, []).append((sign, x, y0, y1))
    fig, ax = plt.subplots(figsize=(4.2, 5.2))
    z0, z1 = window
    lay = [i for i in range(len(zs)) if z0 <= zs[i] <= z1]
    # the rib's path through the wing: its x on each layer, from the nearest row
    xs = {i: r[0][1] for i, r in rows.items()}
    known = sorted(xs)
    for i in lay:
        if not known:
            break
        x = xs.get(i, xs[min(known, key=lambda j: abs(j - i))])
        full = core.column(core.fill(frame(rec, rec["section"][i])), x)
        if not full:
            continue
        ya, yb = full[0][0], full[-1][1]
        h = zs[i] - rec["dz"][i] / 2, zs[i] + rec["dz"][i] / 2
        ax.fill_between([ya, ya + lw], *h, color=SKIN_C, lw=0)
        ax.fill_between([yb - lw, yb], *h, color=SKIN_C, lw=0)
        for sign, _, y0, y1 in rows.get(i, []):      # the printed line wraps round the tip of the slit: one line width further
            y0, y1 = (y0, y1 + lw) if sign > 0 else (y0 - lw, y1)
            ax.fill_between([max(y0, ya + lw), min(y1, yb - lw)], *h, color=RIB_C, lw=0)
    ax.set_ylim(z0, z1)
    ax.set_aspect("equal")
    ax.set_xlabel("across the wing, mm\n(grey: skins   orange: printed rib   white: open)")
    ax.set_ylabel("print height, mm")
    ax.set_title(title, fontsize=12, loc="left")
    if note:
        ax.text(0.0, -0.2, note, transform=ax.transAxes, fontsize=8, color="#444", va="top")
    fig.tight_layout()
    save(fig, name)


def nozzle(name, title, rec, zs, lw, z=40.0, win=None, note=None):
    """One layer from above, around a rib where it leaves the lower skin: the nozzle path and the printed line, to scale."""
    i = int(np.argmin(abs(zs - z)))
    g = frame(rec, rec["layers"][i])
    if win is None:
        k, _ = pick_rib(rec, zs)
        r = [q for q in rec["slits"][("rib", k)] if q[0] == i]
        x, y = r[0][1], r[0][2] + 1
        win = (x - 3, y - 1, x + 3, y + 4)
    W = box(*win)
    fig, ax = plt.subplots(figsize=(4.2, 4.2))
    for p in core.parts(g.intersection(W.buffer(1))):
        ax.fill(*p.exterior.xy, color=WING_C, lw=0)
        for q in p.interiors:
            ax.fill(*q.xy, color="white", lw=0)
    path = g.buffer(-lw / 2, join_style=2)
    line = path.boundary.intersection(W.buffer(1))
    band = line.buffer(lw / 2, cap_style=2, join_style=2)
    for p in core.parts(band):
        ax.fill(*p.exterior.xy, color=RIB_C, alpha=0.55, lw=0)
        for q in p.interiors:
            ax.fill(*q.xy, color="white", lw=0)
    for seg in getattr(line, "geoms", [line]):
        if seg.length:
            ax.plot(*seg.xy, "-", color=SEAM_C, lw=1)
    ax.set_xlim(win[0], win[2])
    ax.set_ylim(win[1], win[3])
    ax.set_aspect("equal")
    ax.set_xlabel("mm")
    ax.set_title(title, fontsize=12, loc="left")
    ax.text(0.0, -0.16, note or "grey: the model   orange: the printed line   blue: the nozzle path", transform=ax.transAxes, fontsize=8, color="#444", va="top")
    fig.tight_layout()
    save(fig, name)


def seams(name, title, rec, zs, window=(20, 50)):
    """Side view around the larger spar hole: the seams that join it to the lower and upper skin."""
    fig, ax = plt.subplots(figsize=(4.2, 5.2))
    z0, z1 = window
    L = [frame(rec, g) for g in rec["section"]]
    x0s, x1s = [], []
    for i in range(len(zs)):
        if z0 <= zs[i] <= z1:
            for p in core.parts(L[i]):
                for r in p.interiors:
                    a, _, c, _ = Polygon(r).bounds
                    if c - a > 6:
                        ax.fill_between([a, c], zs[i] - 0.1, zs[i] + 0.1, color=HOLE_C, lw=0)
                        x0s.append(a)
                        x1s.append(c)
    hole = (min(x0s), max(x1s))
    for kind, col, lab in (("join", RIB_C, "seam to the lower skin"), ("web", SEAM_C, "seam to the upper skin")):
        for (kd, _), rows in rec["slits"].items():
            if kd == kind:
                rows = sorted(r for r in rows if z0 <= zs[r[0]] <= z1 and hole[0] - 1 <= r[1] <= hole[1] + 1)
                if rows:
                    ax.plot([r[1] for r in rows], [zs[r[0]] for r in rows], "-", color=col, lw=1.6, label=lab)
                    lab = None
    ax.set_xlim(hole[0] - 1.5, hole[1] + 1.5)
    ax.set_ylim(z0, z1)
    ax.set_aspect("equal")
    ax.set_xlabel("along the chord, mm")
    ax.set_ylabel("print height, mm")
    ax.set_title(title, fontsize=12, loc="left")
    ax.legend(loc="upper center", bbox_to_anchor=(0.5, -0.13), fontsize=8, ncol=1, frameon=False)
    fig.tight_layout()
    save(fig, name)


def layers_at(name, title, rec, zs, lw, which, labels, highlight=None, note=None, zoom=None):
    """Whole layers from above, one under another: the nozzle path of each. zoom: (x0, x1, y0, y1) adds a close-up of the last."""
    n = len(which)
    tall = [1] * n + ([2.2] if zoom is not None else [])
    fig, axs = plt.subplots(len(tall), 1, figsize=(6, 1.25 * sum(tall) + 0.9), squeeze=False, height_ratios=tall)
    if zoom is not None:
        which, labels = list(which) + [which[-1]], list(labels) + ["close-up"]
    for k, (ax, i, lab) in enumerate(zip(axs[:, 0], which, labels)):
        g = frame(rec, rec["layers"][i])
        for p in core.parts(g):
            ax.fill(*p.exterior.xy, color=WING_C, lw=0)
            for q in p.interiors:
                ax.fill(*q.xy, color="white", lw=0)
        if highlight:
            for p in core.parts(highlight(i)):
                ax.fill(*p.exterior.xy, color=MARK_C, alpha=0.45, lw=0)
                ax.plot(*p.exterior.xy, "-", color=MARK_C, lw=1.2)
        path = g.buffer(-lw / 2, join_style=2)
        for p in core.parts(path):
            ax.plot(*p.exterior.xy, "-", color=SEAM_C, lw=0.6)
            for q in p.interiors:
                ax.plot(*q.xy, "-", color=SEAM_C, lw=0.6)
        ax.set_aspect("equal")
        ax.set_axis_off()
        ax.set_title(lab, fontsize=8, loc="left")
        if zoom is not None and k == len(which) - 1:
            ax.set_xlim(zoom[0], zoom[1])
            ax.set_ylim(zoom[2], zoom[3])
    fig.suptitle(title, fontsize=12, x=0.02, ha="left")
    if note:
        fig.text(0.02, 0.01, note, fontsize=8, color="#444")
    fig.tight_layout()
    save(fig, name)


# ------------------------------------------------------------------ pictures
def pictures():
    P = {}

    def pic(name):
        def deco(f):
            P[name] = f
            return f
        return deco

    def pair(setting, values, view, fmt=lambda v: f"{v:g}", **common):
        for tag, v in zip(("small", "large"), values):
            kw = {**common, **(v if isinstance(v, dict) else {setting: v})}
            label = fmt(v)

            def f(kw=kw, label=label, tag=tag):
                rec, zs, lw = plan(**kw)
                if isinstance(rec, str):
                    return refused(f"{setting}-{tag}", f"{setting} = {label}", rec)
                view(f"{setting}-{tag}", f"{setting} = {label}", rec, zs, lw)
            P[f"{setting}-{tag}"] = f

    lay = lambda n, t, r, z, lw: layout(n, t, r, z)
    pair("rib_spacing", ({"rib_spacing_1": 20, "rib_spacing_2": 20}, {"rib_spacing_1": 60, "rib_spacing_2": 60}), lay,
         fmt=lambda v: f"{v['rib_spacing_1']:g} mm")
    pair("rib_angle", ({"rib_angle_1": 25, "rib_angle_2": -25}, {"rib_angle_1": 60, "rib_angle_2": -60}), lay,
         fmt=lambda v: f"{v['rib_angle_1']:g} and {v['rib_angle_2']:g}")
    P["rib_angle-single"] = lambda: layout("rib_angle-single", "one set: rib_spacing_2 = 0", *plan(rib_spacing_2=0)[:2])
    pair("rib_start_z", (0, 30), lay, fmt=lambda v: f"{v:g} mm")
    pair("rib_end_z", (0, 45), lay, fmt=lambda v: f"{v:g} mm")
    prof = lambda n, t, r, z, lw: profile(n, t, r, z, lw)
    pair("lightening_holes", (False, True), prof, fmt=lambda v: "on" if v else "off")
    pair("rib_strip", (0.5, 5), prof, fmt=lambda v: f"{v:g} mm")
    for shape in ("straight", "arc", "parabola"):
        P[f"hole_shape-{shape}"] = (lambda s: lambda: profile(f"hole_shape-{s}", f"hole_shape = {s}", *plan(hole_shape=s)))(shape)
    pair("contact_length", (0, 10), prof, fmt=lambda v: f"{v:g} mm")
    pair("rib_return_coefficient", (0.25, 1), prof, fmt=lambda v: f"{v:g}")
    P["rib_return_coefficient-nolimit"] = lambda: profile("rib_return_coefficient-nolimit", "rib_return_coefficient = 1, no overhang limit",
                                                          *plan(rib_return_coefficient=1, rib_overhang_limit=90))
    for c, tag in ((0.25, "small"), (0.8, "large")):
        P[f"rib_return_coefficient-arc-{tag}"] = (lambda c, n: lambda: profile(n, f"rib_return_coefficient = {c:g}, arc",
                                                                               *plan(rib_return_coefficient=c, hole_shape="arc")))(c, f"rib_return_coefficient-arc-{tag}")
    pair("rib_overhang_limit", (25, 90), prof, fmt=lambda v: f"{v:g} degrees, arc", hole_shape="arc")
    pair("one_sided_ribs", (False, True), prof, fmt=lambda v: "on" if v else "off")
    noz = lambda n, t, r, z, lw: nozzle(n, t, r, z, lw)
    pair("slit_width", (0.02, 0.3), noz, fmt=lambda v: f"{v:g} mm")
    pair("line_width", ({"lw": 0.35}, {"lw": 0.6}), noz, fmt=lambda v: f"{v['lw']:g} mm")
    pair("layer_height", ({"lh": 0.1}, {"lh": 0.3}), lambda n, t, r, z, lw: profile(n, t, r, z, lw, window=(0, 14)),
         fmt=lambda v: f"{v['lh']:g} mm", rib_start_z=1)
    pair("seam_zigzag", (0, 0.5), lambda n, t, r, z, lw: seams(n, t, r, z), fmt=lambda v: f"{v:g}")
    pair("stagger_crossings", (False, True), lambda n, t, r, z, lw: layout(n, t, r, z, marks=True),
         fmt=lambda v: "on" if v else "off")

    pair("stringers_per_bay", (1, 3), lambda n, t, r, z, lw: layout(n, t, r, z, note="green: stringers   orange: ribs   blue: spar seams"),
         fmt=lambda v: f"{v}")

    for where in ("bay", "intersection"):
        P[f"stringer_position-{where}"] = (lambda w: lambda: layout(f"stringer_position-{w}", f"stringer_position = {w}",
                                                                    *plan(stringers_per_bay=1, stringer_position=w, stagger_crossings=False)[:2],
                                                                    marks=True))(where)
    pair("stringer_direction", ("span", "ribs"), lambda n, t, r, z, lw: layout(n, t, r, z, note="green: stringers   orange: ribs   blue: spar seams"),
         fmt=lambda v: v, stringers_per_bay=1)
    P["stringer_direction-zigzag"] = lambda: layout("stringer_direction-zigzag", "ribs at 30 degrees, with stringer_zigzag",
                                                    *plan(stringers_per_bay=1, stringer_direction="ribs", stringer_zigzag=True, rib_angle_1=30, rib_angle_2=-30)[:2],
                                                    note="green: stringers   orange: ribs   blue: spar seams")
    pair("stringer_zigzag", (False, True), lambda n, t, r, z, lw: layout(n, t, r, z, note="green: stringers   orange: ribs   blue: spar seams"),
         fmt=lambda v: "on" if v else "off", stringers_per_bay=1)
    pair("stringer_zigzag_width", (1, 6), lambda n, t, r, z, lw: layout(n, t, r, z, note="green: stringers   orange: ribs   blue: spar seams"),
         fmt=lambda v: f"{v:g} mm", stringers_per_bay=1, stringer_zigzag=True)

    def stringer_layer(n, t, rec, zs, lw):
        i = int(np.argmin(abs(zs - 40)))
        layers_at(n, t, rec, zs, lw, [i], [f"layer at {zs[i]:.1f} mm"], zoom=(44, 76, -9, 9),
                  note="Each stringer is a slit from the skin: the line runs in along one side and back out along the other")
    pair("stringer_height", (1, 4), stringer_layer, fmt=lambda v: f"{v:g} mm", stringers_per_bay=1)

    # presets in docs/presets.md: only the settings that differ from the defaults
    presets = {
        "featherweight": dict(rib_spacing_1=60, rib_spacing_2=60, hole_shape="arc", rib_strip=1.5, contact_length=2),
        "light-stringers": dict(rib_spacing_1=60, rib_spacing_2=60, hole_shape="arc", contact_length=2, stringers_per_bay=1, stringer_height=1.5),
        "skin-grid": dict(rib_spacing_1=50, rib_spacing_2=50, stringer_direction="ribs", stringers_per_bay=1),
        "columns": dict(rib_spacing_1=50, rib_spacing_2=50, rib_overhang_limit=65, rib_return_coefficient=0.8,
                        stringer_position="intersection", stringers_per_bay=2),
        "on-and-between": dict(rib_spacing_1=50, rib_spacing_2=50, stagger_crossings=False, stringers_per_bay=5, stringer_position="intersection"),
        "reinforced": dict(rib_spacing_1=28, rib_spacing_2=28, contact_length=8, rib_strip=3, rib_return_coefficient=0.35,
                           stringers_per_bay=1, stringer_zigzag=True, seam_zigzag=0.5),
        "maximum": dict(rib_spacing_1=30, rib_spacing_2=30, lightening_holes=False, stringer_direction="ribs", stringers_per_bay=1,
                        stringer_height=3, seam_zigzag=0.5, top_layers=4),
    }
    for key, kw in presets.items():
        P[f"preset-{key}"] = (lambda k, kw: lambda: layout(f"preset-{k}", k.replace("-", " ").capitalize(), *plan(**kw)[:2],
                                                           note="green: stringers   orange: ribs   blue: spar seams"))(key, kw)

    def tops(n, t, rec, zs, lw):
        top = len(zs) - 1
        which = sorted(rec["combs"])[-4:] if rec["combs"] else []
        which = [i for i in which if i > len(zs) / 2] or [top]
        layers_at(n, t, rec, zs, lw, which, [f"layer at {zs[i]:.1f} mm" for i in which])
    pair("top_layers", (0, 4), tops, fmt=lambda v: f"{v}")

    def bottoms(n, t, rec, zs, lw):
        i = 2
        def patch_r(j):                               # the cut frees the part of the layer on the side with no slits
            if rec.get("loose") != j:
                return Polygon()
            g, cut = frame(rec, rec["layers"][j]), frame(rec, rec["combs"][j][-1]).centroid.x
            rest = np.mean([frame(rec, q).centroid.x for q in rec["combs"][j][:-1]])
            return g.intersection(box(-5, -50, cut, 50) if rest > cut else box(cut, -50, 200, 50))
        layers_at(n, t, rec, zs, lw, [i, i + 1], [f"layer 3, at {zs[i]:.1f} mm", f"layer 4, at {zs[i + 1]:.1f} mm"], highlight=patch_r,
                  note="red: the loose patch, filled last by the slicer, so every layer above starts at that edge" if rec.get("loose") == i else None)
    pair("bottom_layers", (0, 3), bottoms, fmt=lambda v: f"{v}")

    def ties(n, t, rec, zs, lw):
        i = int(np.argmin(abs(zs - 74)))
        layers_at(n, t, rec, zs, lw, [i], [f"layer at {zs[i]:.1f} mm, above the notch"], highlight=lambda j: frame(rec, rec["ties"][j]),
                  note="red: the strip that ties the two pieces together. Cut it off after printing", zoom=(50, 70, -6, 10))
    pair("bridge_islands", (False, True), ties, fmt=lambda v: "on" if v else "off", notch=True)
    return P


if __name__ == "__main__":
    want = sys.argv[1:]
    for name, f in pictures().items():
        if not want or any(name.startswith(w) for w in want):
            f()
