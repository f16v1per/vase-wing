# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy>=2.0", "shapely>=2.0", "trimesh>=4.0", "manifold3d>=3.0", "scipy", "matplotlib"]
# ///
"""Converts a small generated wing and checks the result. Run: uv run tests/test_vase_wing.py"""
import json
import math
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np
import trimesh
from shapely.affinity import rotate, scale
from shapely.geometry import Point, Polygon, box

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
import vase_convert as vc  # noqa: E402

# The tests of particular settings were written against the defaults before 0.6.0, and keep them, so that changing a
# default does not quietly change what they check. test_convert runs the converter with the current defaults.
BASE = {**vc.core.DEFAULTS, "rib_spacing_1": 35.0, "rib_spacing_2": 35.0, "stringers_per_bay": 0, "stringer_height": 2.0,
        "stringer_position": "bay", "rib_overhang_limit": 45.0, "stagger_crossings": True}


def wing(span=30.0, chord=120.0):
    """Straight symmetrical wing with two spar holes, standing on end."""
    x = (1 - np.cos(np.linspace(0, np.pi, 60))) / 2
    y = 0.75 * (0.2969 * np.sqrt(x) - 0.126 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1015 * x**4) + 0.006 * x
    outline = np.r_[np.c_[x, y], np.c_[x, -y][::-1]] * chord
    p = Polygon(outline).buffer(0).difference(Point(36, 0).buffer(4)).difference(Point(75, 0).buffer(2.5))
    return trimesh.creation.extrude_polygon(p, span)


def run(*args):
    r = subprocess.run([sys.executable, str(ROOT / "vase_convert.py"), *map(str, args)], capture_output=True, text=True)
    return r.returncode, json.loads(r.stdout)


def test_convert(tmp):
    src, out = tmp / "wing.stl", tmp / "wing vase.3mf"
    wing().export(src)
    code, res = run("convert", src, "-o", out, "--up", "z", "--line-width", 0.42, "--slit", 0.02)
    assert code == 0 and res["ok"] and res["layers_not_one_line"] == 0, res
    assert any("starts at the wing's edge" in n for n in res["notes"]), res["notes"]
    with zipfile.ZipFile(out) as z:
        settings = z.read("Metadata/model_settings.config").decode()
    assert 'key="slice_closing_radius" value="0.004"' in settings and 'key="bottom_shell_layers" value="3"' in settings
    solid = vc.load(out)
    assert solid.is_watertight and solid.volume < wing().volume
    code, res = run("convert", src, "-o", out, "--up", "z")
    assert code == 1 and "already exists" in res["reason"], res


def test_rib_height_range(_):
    """Ribs stay between rib_start_z and rib_end_z, grow from the skin, and leave every layer one line."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)

    def plan(**kw):
        rec = {}
        out, notes = vc.core.plan(S, zs, 0.42, {**BASE, **kw}, rec)
        rows = [r for (kind, _), v in rec["slits"].items() if kind == "rib" for r in v]
        return out, notes, rec, rows

    full, _, _, rows = plan()
    assert min(r[0] for r in rows) == 0 and max(r[0] for r in rows) > 140
    out, notes, rec, rows = plan(rib_start_z=8, rib_end_z=20)
    used = sorted({r[0] for r in rows})
    assert zs[used[0]] >= 8 and zs[used[-1]] <= 20 and zs[used[-1]] > 19.8, used
    assert any(n.startswith("Ribs only from") for n in notes) and not any("over air" in n for n in notes), notes
    depth = lambda i: max(b - a - 1 for k, _, a, b in rows if k == i)        # slits reach 1 mm outside the skin
    assert depth(used[0]) < 0.7 and depth(used[-1]) > 3
    assert {r[0] for (kind, _), v in rec["slits"].items() if kind == "join" for r in v} == set(range(150))
    solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
    assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    _, _, _, rows = plan(rib_start_z=8)
    assert zs[min(r[0] for r in rows)] >= 8 and max(r[0] for r in rows) > 140
    for bad in ({"rib_start_z": 20, "rib_end_z": 8}, {"rib_start_z": 99}, {"rib_start_z": -1}, {"rib_start_z": 8.12, "rib_end_z": 8.15}):
        try:
            plan(**bad)
        except vc.core.Refuse as e:
            assert "rib_" in str(e)
        else:
            raise AssertionError(f"{bad} was accepted")


def test_rib_shape_options(_):
    """hole_shape, contact_length and one_sided_ribs change the ribs as described, and every layer stays one line."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)

    def plan(**kw):
        rec = {}
        _, notes = vc.core.plan(S, zs, 0.42, {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, **kw}, rec)
        ribs = {k: v for (kind, k), v in rec["slits"].items() if kind == "rib"}
        return rec, notes, ribs, sum(b - a - 1 for v in ribs.values() for _, _, a, b in v)

    _, _, ribs, straight = plan()
    _, _, _, arc = plan(hole_shape="arc")
    _, _, _, parabola = plan(hole_shape="parabola")
    _, _, _, long = plan(contact_length=8)
    assert arc < parabola < straight < long, (arc, parabola, straight, long)
    _, _, _, arc60 = plan(hole_shape="arc", rib_overhang_limit=60)
    _, _, _, gentle = plan(rib_overhang_limit=30)
    assert arc60 < arc and gentle > straight, (arc60, arc, gentle, straight)
    rec, _, ribs1, _ = plan(one_sided_ribs=True, hole_shape="arc")
    # the half from the lower skin reaches past the middle, and there are far fewer halves from the upper skin
    thick = max(b - a for g in S[70:80] for (a, b) in vc.core.column(vc.core.fill(g), 60))
    assert max(b - a - 1 for k, v in ribs1.items() if k > 0 for *_, a, b in v) > 0.6 * thick
    assert sum(len(v) for k, v in ribs1.items() if k < 0) < 0.2 * sum(len(v) for k, v in ribs.items() if k < 0)
    solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
    assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    for bad in ({"hole_shape": "round"}, {"contact_length": -1}, {"rib_overhang_limit": 95}, {"rib_overhang_limit": 0}):
        try:
            plan(**bad)
        except vc.core.Refuse:
            pass
        else:
            raise AssertionError(f"{bad} was accepted")


def test_stringers(_):
    """Stringers run straight along the span on both skins, stringer_height deep. "bay" centres them between neighbouring
    crossings, "intersection" in line with the crossings. In line from one diamond to the next, they join into one."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)

    def plan(**kw):
        rec = {}
        _, notes = vc.core.plan(S, zs, 0.42, {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, "stagger_crossings": False, **kw}, rec)
        return rec, notes, {k: v for (kind, k), v in rec["slits"].items() if kind == "stringer"}

    _, _, none = plan()
    assert not none
    for where, per_bay, height, p2, joined in (("bay", 1, 2.0, 25, True), ("bay", 2, 3.0, 25, True), ("bay", 1, 2.0, 30, None),
                                               ("intersection", 1, 2.0, 25, True), ("intersection", 2, 2.0, 25, False)):
        rec, notes, st = plan(stringers_per_bay=per_bay, stringer_height=height, rib_spacing_2=p2, stringer_position=where)
        # each diamond is 25 mm wide at its middle, the smaller spacing, with crossings at its middle and both sides
        if where == "bay":                            # each half of the diamond divided evenly
            want = [side * 6.25 + (j + 1) * 12.5 / (per_bay + 1) - 6.25 for side in (-1, 1) for j in range(per_bay)]
        else:
            want = [(j + 1) * 25 / (per_bay + 1) - 12.5 for j in range(per_bay)]
        assert any(k > 0 for k in st) and any(k < 0 for k in st), st.keys()
        checked, full_depth = 0, 0
        for rows in st.values():
            assert len({round(r[1], 6) for r in rows}) == 1   # straight along the span
            deepest = max(b - a - 1 for *_, a, b in rows)
            assert deepest < height + 1e-6
            full_depth += deepest > height - 1e-6     # short pieces, and ones cut short beside a hole, may never get there
            for i, x, _, _ in rows:                   # ribs run along x = k * 25 + z and x = k * p2 - z
                u, v = (x - zs[i]) / 25, (x + zs[i]) / p2
                if 0.02 < u % 1 < 0.98 and 0.02 < v % 1 < 0.98:
                    a, b = math.floor(u), math.floor(v)
                    zc = ((b + 0.5) * p2 - (a + 0.5) * 25) / 2
                    xc = (a + 0.5) * 25 + zc
                    assert min(abs(x - xc - w) for w in want) < 1e-6, (x, xc, want)
                    checked += 1
        assert checked > 500, checked
        assert full_depth > 0.8 * len(st), (full_depth, len(st))
        longest = max(len(v) for v in st.values())
        if joined is not None:                        # unequal spacings may still bring stringers in line by chance
            assert (longest > 140) == joined, (where, per_bay, p2, longest)
        assert any(n.startswith(f"{len(st) // 2} stringer lengths, {height:g} mm high") for n in notes), notes
        solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
        assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    for bad in ({"stringers_per_bay": 1, "stringer_position": "middle"}, {"stringers_per_bay": 1.5}, {"stringers_per_bay": -1}, {"stringers_per_bay": 11}, {"stringers_per_bay": 1, "stringer_height": 0.2},
                {"stringers_per_bay": 4, "rib_spacing_1": 10, "rib_spacing_2": 10}, {"stringers_per_bay": 1, "rib_spacing_1": 0, "rib_spacing_2": 0}):
        try:
            plan(**bad)
        except vc.core.Refuse as e:
            assert "stringer" in str(e), e
        else:
            raise AssertionError(f"{bad} was accepted")


def test_stringers_parallel_to_ribs(_):
    """stringer_direction ribs: stringers lean with each set, halfway between its ribs, so the two sets cross in the middle of
    each diamond. A zigzag leans no further than rib_overhang_limit leaves after the ribs' own lean, and is refused without room."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)
    base = {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, "stagger_crossings": False,
            "stringers_per_bay": 1, "stringer_direction": "ribs"}

    def plan(**kw):
        rec = {}
        _, notes = vc.core.plan(S, zs, 0.42, {**base, **kw}, rec)
        return rec, notes, {k: v for (kind, k), v in rec["slits"].items() if kind == "stringer"}

    for angle, zig in ((45, False), (30, True)):
        rec, notes, st = plan(rib_angle_1=angle, rib_angle_2=-angle, stringer_zigzag=zig)
        lean = math.tan(math.radians(angle))
        leans = set()
        for rows in st.values():
            at = {r[0]: r[1] for r in rows}
            steps = [abs(at[i] - at[i - 1]) for i in at if i - 1 in at]
            assert max(steps) <= lh + 1e-6, max(steps)                 # within the default 45 degree limit
            half = 2.0 / (1 - lean)                   # the zigzag leans what the 45 degree limit leaves: 1 - tan(30)
            wave = lambda z: 2.0 * (abs((z / half) % 2 - 1) - 0.5) if zig else 0.0
            # on its line, halfway between neighbouring ribs of its set, plus the zigzag, for one of the two sets
            off = {sign: max(abs((x - sign * lean * zs[i] - wave(zs[i])) % 25 - 12.5) for i, x in at.items()) for sign in (1, -1)}
            sign = min(off, key=off.get)
            assert off[sign] < 1e-6, off
            leans.add(sign)
        assert leans == {1, -1}, leans                # both sets
        assert any("stringers parallel to the ribs" in n for n in notes), notes
        assert zig == any("leaning at most 23 degrees" in n for n in notes), notes
        solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
        assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    for bad in ({"stringer_zigzag": True}, {"stringer_direction": "chord"}):
        try:
            plan(**bad)
        except vc.core.Refuse as e:
            assert "stringer" in str(e), e
        else:
            raise AssertionError(f"{bad} was accepted")


def test_presets_are_complete(_):
    """Every preset in docs/presets.md is a full plugin configuration: each setting, no stale ones, the right kind of value."""
    import re
    text = (ROOT / "docs" / "presets.md").read_text(encoding="utf-8")
    blocks = [json.loads(b) for b in re.findall(r"```json\n(.*?)```", text, re.S)]
    assert len(blocks) >= 7, len(blocks)
    for cfg in blocks:
        assert set(cfg) == set(vc.core.DEFAULTS), set(cfg) ^ set(vc.core.DEFAULTS)
        for k, v in cfg.items():
            d = vc.core.DEFAULTS[k]
            assert type(v) is type(d) or (isinstance(d, (int, float)) and not isinstance(d, bool) and type(v) in (int, float)), (k, v)
    # the converter command under each preset gives the same settings as its plugin configuration, whatever the defaults
    commands = re.findall(r"```text\nuv run vase_convert.py (convert .*?)\n```", text)
    assert len(commands) == len(blocks), (len(commands), len(blocks))
    ignore = {"enabled", "bottom_layers"}
    for cfg, cmd in zip(blocks, commands):
        got = vc.config(vc.parser().parse_args(cmd.split()))
        if cfg["stringers_per_bay"] == 0:
            ignore_here = ignore | {k for k in cfg if k.startswith("stringer_")}
        elif cfg["stringer_direction"] == "ribs":
            ignore_here = ignore | {"stringer_position"}
        else:
            ignore_here = ignore
        diff = {k: (cfg[k], got[k]) for k in cfg if k not in ignore_here and cfg[k] != got[k]}
        assert not diff, (cmd, diff)


def test_steep_rib_angles(_):
    """Rib angles up to 89 degrees are planned, steeper ones refused."""
    zs = (np.arange(60) + 0.5) * 0.2
    S = vc.section(wing(span=12.0), zs)
    vc.core.plan(S, zs, 0.42, {**BASE, "rib_angle_1": 75, "rib_angle_2": -75}, {})
    for a in (89.5, -90):
        try:
            vc.core.plan(S, zs, 0.42, {**BASE, "rib_angle_1": a}, {})
        except vc.core.Refuse as e:
            assert "89" in str(e), e
        else:
            raise AssertionError(f"rib_angle_1 {a} was accepted")


def test_rib_return_coefficient(_):
    """rib_return_coefficient sets the edge of straight holes to coefficient x 90 degrees. 0.5 is the old 45 degrees."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)

    def plan(**kw):
        rec = {}
        vc.core.plan(S, zs, 0.42, {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, **kw}, rec)
        ribs = {k: v for (kind, k), v in rec["slits"].items() if kind == "rib"}
        return rec, ribs, sum(b - a - 1 for v in ribs.values() for _, _, a, b in v)

    _, default, mid = plan()
    _, same, _ = plan(rib_return_coefficient=0.5)
    assert same == default
    _, _, gentle = plan(rib_return_coefficient=0.25)
    rec, _, sharp = plan(rib_return_coefficient=1)
    _, _, square = plan(rib_return_coefficient=1, rib_overhang_limit=90)
    assert gentle > mid > sharp > square, (gentle, mid, sharp, square)
    solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
    assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    for bad in (-0.1, 1.5):
        try:
            plan(rib_return_coefficient=bad)
        except vc.core.Refuse as e:
            assert "rib_return_coefficient" in str(e), e
        else:
            raise AssertionError(f"{bad} was accepted")


def test_rib_return_coefficient_curves(_):
    """rib_return_coefficient squeezes or stretches arc and parabola holes too. 0.5 keeps the curve as drawn, 0 gives solid ribs."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)

    def plan(**kw):
        rec = {}
        vc.core.plan(S, zs, 0.42, {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, **kw}, rec)
        ribs = {k: v for (kind, k), v in rec["slits"].items() if kind == "rib"}
        return rec, ribs, sum(b - a - 1 for v in ribs.values() for _, _, a, b in v)

    _, _, solid_ribs = plan(lightening_holes=False)
    for shape in ("arc", "parabola"):
        _, default, mid = plan(hole_shape=shape)
        _, same, _ = plan(hole_shape=shape, rib_return_coefficient=0.5)
        assert same == default, shape
        _, _, none = plan(hole_shape=shape, rib_return_coefficient=0)
        _, _, gentle = plan(hole_shape=shape, rib_return_coefficient=0.25)
        rec, _, sharp = plan(hole_shape=shape, rib_return_coefficient=0.8, rib_overhang_limit=90)
        assert none == solid_ribs, (shape, none, solid_ribs)
        assert none > gentle > mid > sharp, (shape, none, gentle, mid, sharp)
        solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
        assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2], shape


def test_stringer_zigzag(_):
    """With stringer_zigzag, stringers weave side to side by stringer_zigzag_width, in step, and each layer stays one line."""
    m, lh = wing(), 0.2
    zs = (np.arange(150) + 0.5) * lh
    S = vc.section(m, zs)
    base = {**BASE, "rib_spacing_1": 25, "rib_spacing_2": 25, "stagger_crossings": False, "stringers_per_bay": 1}
    for width in (1.0, 3.0):
        rec = {}
        _, notes = vc.core.plan(S, zs, 0.42, {**base, "stringer_zigzag": True, "stringer_zigzag_width": width}, rec)
        st = {k: v for (kind, k), v in rec["slits"].items() if kind == "stringer"}
        long = [v for v in st.values() if len(v) > 60]
        assert long, {k: len(v) for k, v in st.items()}
        full = 0
        for rows in long:
            at = {r[0]: r[1] for r in rows}
            xs = np.array(list(at.values()))
            assert np.ptp(xs) <= width + 1e-6, (np.ptp(xs), width)
            full += np.ptp(xs) >= width - 0.9 * lh    # layers may miss the very peak, and a peak beside a seam is left out
            steps = [abs(at[i] - at[i - 1]) for i in at if i - 1 in at]
            assert max(steps) <= 0.9 * lh + 1e-6, max(steps)        # leans no more than the seams
        assert full >= len(long) / 2, (full, len(long))
        phase = {round(float(np.mean([r[1] for r in v if r[0] == 100])) % 12.5, 3) for v in long if any(r[0] == 100 for r in v)}
        assert len(phase) == 1, phase                 # in step: every stringer sits at the same place in its sweep
        assert any(f"weaving {width:g} mm" in n for n in notes), notes
        solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
        assert not vc.check(solid, lh, 0.42, 0.004, rec["loose"])[2]
    for bad in ({"stringer_zigzag_width": 0.3}, {"stringer_zigzag_width": 13}):
        try:
            vc.core.plan(S, zs, 0.42, {**base, "stringer_zigzag": True, **bad})
        except vc.core.Refuse as e:
            assert "stringer_zigzag_width" in str(e), e
        else:
            raise AssertionError(f"{bad} was accepted")


def test_rib_overhang_limit_sets_growth(_):
    """Ribs grow by layer height x tan(rib_overhang_limit) per layer. The holes start above the bed, so their seams grow out
    of the skin first: that code once overwrote the rate, and the ribs grew far too slowly to meet at the crossings."""
    zs = (np.arange(150) + 0.5) * 0.2
    solid = vc.section(wing(), [15.0])[0]
    S = [vc.core.fill(solid)] * 40 + [solid] * 110
    for limit in (30, 45, 60):
        rec, rate, steps = {}, 0.2 * np.tan(np.radians(limit)), []
        vc.core.plan(S, zs, 0.42, {**BASE, "rib_overhang_limit": limit}, rec)
        for (kind, _), rows in rec["slits"].items():
            if kind == "rib":
                d = {i: b - a for i, _, a, b in rows}
                steps += [d[i] - d[i - 1] for i in d if i - 1 in d and d[i] - d[i - 1] > 0.01]
        assert sum(abs(s - rate) < 0.011 for s in steps) >= 50, (limit, sorted(steps)[-20:])


def test_seam_zigzag_is_capped(_):
    """seam_zigzag above 0.5 is used as 0.5, with a note."""
    zs = (np.arange(150) + 0.5) * 0.2
    S = vc.section(wing(), zs)
    a, notes = vc.core.plan(S, zs, 0.42, {**BASE, "seam_zigzag": 0.99})
    b, _ = vc.core.plan(S, zs, 0.42, {**BASE, "seam_zigzag": 0.5})
    c, _ = vc.core.plan(S, zs, 0.42, {**BASE, "seam_zigzag": 0.25})
    assert any("0.5 was used" in n for n in notes) and all(p.equals(q) for p, q in zip(a, b))
    assert not all(p.equals(q) for p, q in zip(b, c))


def cambered(span=30.0, chord=120.0):
    """The wing above with 4% camber toward +y, the top. Its spar holes sit 1 mm below the camber line, nearer the bottom."""
    x = (1 - np.cos(np.linspace(0, np.pi, 60))) / 2
    t = 0.75 * (0.2969 * np.sqrt(x) - 0.126 * x - 0.3516 * x**2 + 0.2843 * x**3 - 0.1015 * x**4) + 0.006 * x
    yc = 0.16 * x * (1 - x)
    outline = np.r_[np.c_[x, yc + t], np.c_[x, yc - t][::-1]] * chord
    p = Polygon(outline).buffer(0)
    for xh, r in ((0.3, 4), (0.625, 2.5)):
        p = p.difference(Point(xh * chord, 0.16 * xh * (1 - xh) * chord - 1).buffer(r))
    return trimesh.creation.extrude_polygon(p, span)


def test_seam_side(_):
    """seam_side bottom and top open the holes through the skin the camber names, whichever the holes sit nearest. A
    symmetric section has no top or bottom, so it is refused. nearest keeps the old choice."""
    m, zs = cambered(), (np.arange(150) + 0.5) * 0.2
    S = vc.section(m, zs)
    near = lambda turn, to: abs((turn - to + 180) % 360 - 180) < 30   # the model's +y, its top, lies along +y at turn 0
    turns = {}
    for side in ("nearest", "bottom", "top"):
        rec = {}
        _, notes = vc.core.plan(S, zs, 0.42, {**BASE, "seam_side": side}, rec)
        turns[side] = rec["turn"]
        where = "top" if side == "top" else "bottom"
        assert any(f"open through the {where} skin" in n for n in notes), (side, notes)
        assert {r[0] for (kind, _), v in rec["slits"].items() if kind == "join" for r in v} == set(range(150)), side
        solid, _ = vc.build(m, rec, zs, vc.core.DEFAULTS["slit_width"])
        assert not vc.check(solid, 0.2, 0.42, 0.004, rec["loose"])[2], side
    assert near(turns["bottom"], 0) and near(turns["top"], 180) and turns["nearest"] == turns["bottom"], turns
    a, _ = vc.core.plan(S, zs, 0.42, dict(BASE))
    b, _ = vc.core.plan(S, zs, 0.42, {**BASE, "seam_side": "nearest"})
    assert all(p.equals(q) for p, q in zip(a, b))
    flat = vc.section(wing(), zs)
    for side in ("bottom", "top"):
        try:
            vc.core.plan(flat, zs, 0.42, {**BASE, "seam_side": side})
            raise AssertionError("a symmetric section was given a " + side)
        except vc.core.Refuse as e:
            assert "symmetric" in str(e), e
    try:
        vc.core.plan(S, zs, 0.42, {**BASE, "seam_side": "upper"})
        raise AssertionError("seam_side upper was accepted")
    except vc.core.Refuse as e:
        assert "nearest, bottom or top" in str(e), e


def test_stagger_is_capped(_):
    """The second rib spacing is widened by 15% at most, and not at all when staggering is off."""
    zs = (np.arange(150) + 0.5) * 0.2

    def spacings(chord, **kw):
        rec, lines = {}, {}
        vc.core.plan(vc.section(wing(chord=chord), zs), zs, 0.42, {**BASE, "top_layers": 0, "rib_spacing_1": 25, "rib_spacing_2": 25, **kw}, rec)
        for (kind, k), rows in rec["slits"].items():
            if kind == "rib":
                lines.setdefault(abs(k), []).extend((zs[r[0]], r[1]) for r in rows)
        found = {1: [], -1: []}
        for r in lines.values():
            z, x = np.array(r).T
            if np.ptp(z) > 5:
                lean, at = np.polyfit(z, x, 1)
                found[round(lean)].append(at)
        gaps = [np.diff(sorted(found[s])) for s in (1, -1)]
        assert all(len(g) and np.ptp(g) < 0.01 for g in gaps), gaps
        return [round(float(g[0]), 2) for g in gaps]

    assert spacings(120) == [25, 28.75]
    assert spacings(225) == [25, 27.78]
    assert spacings(120, stagger_crossings=False) == [25, 25]


def test_empty_top_layer(_):
    """The slicer's last layer can lie level with the top face, where the section is empty. This once crashed on NaN."""
    m = wing(span=11.0)                               # 0.2 mm first layer, then 0.16 mm: the last slice is at 11.0 mm
    zs = [0.1] + [0.28 + 0.16 * k for k in range(68)]
    S = vc.section(m, zs)
    assert S[-1].is_empty and not S[-2].is_empty
    out, _ = vc.core.plan(S, zs, 0.42, dict(BASE))
    ref, _ = vc.core.plan(S[:-1], zs[:-1], 0.42, dict(BASE))
    assert len(out) == len(zs) and out[-1].is_empty
    assert all(a.equals(b) for a, b in zip(out, ref))
    S[20] = Polygon()
    try:
        vc.core.plan(S, zs, 0.42, dict(BASE))
        assert False, "a gap inside the wing must be refused"
    except vc.core.Refuse as e:
        assert "No material found at 3.3 mm" in str(e), e


def test_tabs_away_from_the_skin_are_tied(_):
    """Two tabs in the middle of the end face, away from both skins, with a pocket that opens through one skin."""
    zs = (np.arange(75) + 0.5) * 0.2
    tabs = box(15, -1, 25, 1).union(box(85, -1, 95, 1))
    for y in (-20, 0):                                # the pocket opens through the lower skin, then the upper
        solid = vc.section(wing(), [15.0])[0].difference(box(45, y, 65, y + 20).intersection(box(0, -3, 120, 20) if y == 0 else box(0, -20, 120, 3)))
        out, notes = vc.core.plan([solid] * 60 + [tabs] * 15, zs, 0.42, dict(BASE))
        assert any("CUT OFF AFTER PRINTING" in t for t in notes), notes
        for g in out[60:]:
            line = g.buffer(-0.215, join_style=2)
            assert line.geom_type == "Polygon" and not line.interiors
            assert line.intersects(box(16, -1, 20, 1)) and line.intersects(box(90, -1, 94, 1))


def test_slot_behind_the_skin_is_kept(tmp):
    """A 0.1 mm slot modelled just behind the nose adds a double wall. It once refused every layer."""
    zs = (np.arange(40) + 0.5) * 0.2
    solid = vc.section(wing(), [15.0])[0]
    nose = solid.bounds[0]
    slotted = solid.difference(box(nose + 0.1, -0.05, nose + 8.1, 0.05))
    assert len(slotted.interiors) == 3
    out, notes = vc.core.plan([slotted] * 40, zs, 0.42, dict(BASE))
    assert any("hairline slot" in t for t in notes), notes
    for g in out[3:]:
        line = g.buffer(-0.215, join_style=2)
        assert line.geom_type == "Polygon" and not line.interiors
        for x in (2, 5, 7.5):                         # the line runs along both sides of the slot
            p = Point(nose + x, 0)
            assert not g.intersects(p) and 0.2 < line.exterior.distance(p) < 0.3
    trimesh.creation.extrude_polygon(slotted, 12).export(tmp / "slot.stl")
    code, res = run("convert", tmp / "slot.stl", "-o", tmp / "slot.3mf", "--up", "z", "--line-width", 0.42)
    assert code == 0 and res["layers_not_one_line"] == 0, res
    g = vc.section(vc.load(tmp / "slot.3mf"), [6.1])[0]
    assert len(vc.core.parts(g)) == 1 and not g.interiors


def test_layers_start_clear_of_ribs(_):
    """The wing grows with height, so its edge moves away from the start and ribs would pass over it."""
    zs = (np.arange(200) + 0.5) * 0.2
    solid = vc.section(wing(), [15.0])[0]
    S = [scale(solid, 1 + 0.25 * i / 200, 1 + 0.25 * i / 200, origin=(60, 0)) for i in range(200)]
    rec = {}
    out, notes = vc.core.plan(S, zs, 0.42, {**BASE, "top_layers": 0}, rec)
    assert any("clear of the ribs" in t for t in notes), notes
    ribs = {}
    for k, rows in rec["slits"].items():
        for i, x, y0, y1 in rows if k[0] == "rib" else []:
            ribs.setdefault(i, []).append(box(x - 0.01, y0, x + 0.01, y1))
    ends = [min, max]
    met = []
    for end in ends:                                  # from either edge: the plan has to protect one of them
        ring = out[3].buffer(-0.21, join_style=2).exterior
        p, hit = Point(end(ring.coords)), 0
        for i in range(3, 200):
            ring = max(vc.core.parts(out[i].buffer(-0.21, join_style=2)), key=lambda g: g.area).exterior
            p = ring.interpolate(ring.project(p))
            hit += any(r.distance(p) < 0.42 for r in ribs.get(i, []))
        met.append(hit)
    assert min(met) == 0, met


def test_ribs_stay_clear_of_seams(_):
    """A rib running along a leg of a zigzag seam once shared its opening in the skin, or left a sliver beside it."""
    zs = (np.arange(200) + 0.5) * 0.2
    rec = {}
    vc.core.plan([vc.section(wing(), [15.0])[0]] * 200, zs, 0.42, {**BASE, "top_layers": 0}, rec)
    seams, near = {}, []
    for k, rows in rec["slits"].items():
        for i, x, y0, y1 in rows if k[0] != "rib" else []:
            seams.setdefault(i, []).append((x, y0, y1))
    for k, rows in rec["slits"].items():
        for i, x, y0, y1 in rows if k[0] == "rib" else []:
            near += [abs(x - a) for a, b0, b1 in seams.get(i, []) if y0 < b1 and y1 > b0]
    assert near and min(near) > 3 * 0.42 - 0.01, min(near)


def test_small_tabs_are_closed(_):
    """Tabs smaller than 40 mm2 were once left open at the top."""
    zs = (np.arange(75) + 0.5) * 0.2
    tabs = box(15, -1, 25, 1).union(box(85, -1, 95, 1))
    out, _ = vc.core.plan([vc.section(wing(), [15.0])[0]] * 60 + [tabs] * 15, zs, 0.42, {**BASE, "top_layers": 3})
    for i, g in enumerate(out[60:]):
        line = g.buffer(-0.215, join_style=2)
        assert line.geom_type == "Polygon" and not line.interiors
        for tab in tabs.geoms:                        # how much of the tab the line covers
            part = line.exterior.buffer(0.215).intersection(tab).area / tab.area
            assert part > 0.8 if i >= 12 else part < 0.7, (i, part)


def test_pocket_floor_is_closed_around_a_tube(_):
    """A pocket opens through one skin, with a tube in its floor and an undercut. Behind both, the floor was once open."""
    zs = (np.arange(90) + 0.5) * 0.2
    solid = vc.section(wing(chord=160.0), [15.0])[0]  # its spar holes are at x = 36 and 75
    pocket = box(24, -20, 50, 0).union(box(21, 0, 53, 5))
    out, _ = vc.core.plan([solid] * 60 + [solid.difference(pocket)] * 30, zs, 0.42, {**BASE, "top_layers": 3})
    floor = solid.intersection(pocket).buffer(-0.3)
    for g in out[57:60]:
        line = max(vc.core.parts(g.buffer(-0.21, join_style=2)), key=lambda q: q.area).exterior
        gaps = floor.difference(line.buffer(0.25)).buffer(-0.3).buffer(0.3)
        assert gaps.area < 0.04 * floor.area, (gaps.area, floor.area)


def test_ribs_reach_the_tubes(_):
    """Ribs beside a tube must touch it. Lightening holes, and the break at a seam, once left most of them short."""
    zs = (np.arange(300) + 0.5) * 0.2
    solid = vc.section(wing(), [15.0])[0]
    rec = {}
    vc.core.plan([solid] * 300, zs, 0.42, {**BASE, "top_layers": 0, "bottom_layers": 0}, rec)
    tubes = [Polygon(r) for r in rotate(solid, -rec["turn"], origin=(0, 0)).interiors]
    touch = []
    for k, rows in rec["slits"].items():
        for _, x, y0, y1 in rows if k[0] == "rib" else []:
            touch += [box(x - 0.01, y0, x + 0.01, y1).distance(t) < 0.68 for t in tubes if t.bounds[0] < x < t.bounds[2]]
    assert len(touch) > 100 and np.mean(touch) > 0.75, (len(touch), np.mean(touch))


def test_convert_rib_height_range(tmp):
    src, out = tmp / "wing.stl", tmp / "range.3mf"
    wing().export(src)
    code, res = run("convert", src, "-o", out, "--up", "z", "--rib-start-z", 8, "--rib-end-z", 20)
    assert code == 0 and any(n.startswith("Ribs only from 8.1 mm to 19.9 mm") for n in res["notes"]), res
    code, res = run("convert", src, "-o", tmp / "bad.3mf", "--up", "z", "--rib-start-z", 20, "--rib-end-z", 8)
    assert code == 2 and "--rib-start-z" in res["try"] and not (tmp / "bad.3mf").exists(), res


def test_keeps_incoming_orientation(_):
    """A part that stands on end stays the way it came, even with its larger end on top. One lying down is stood up,
    larger end on the bed."""
    m = wing(span=60.0)
    m.vertices[:, :2] *= (0.7 + 0.3 * m.vertices[:, 2] / 60.0)[:, None]   # larger end on top
    up, why = vc.find_up(m)
    assert up == "z" and "as it came in" in why, (up, why)
    flat = m.copy()
    flat.apply_transform(trimesh.transformations.rotation_matrix(np.pi / 2, [0, 1, 0]))   # span along x
    up, why = vc.find_up(flat)
    assert up in ("x", "-x") and "larger end" in why, (up, why)
    s, _ = vc.stand(flat, up)
    lo, hi = (vc.section(s, [z])[0].area for z in (1.0, s.extents[2] - 1.0))
    assert lo > hi, (lo, hi)


def test_refuses_lying_down(tmp):
    src, out = tmp / "wing.stl", tmp / "flat.3mf"
    wing(100).export(src)
    code, res = run("convert", src, "-o", out, "--up", "x")
    assert code == 2 and not res["ok"] and not out.exists(), res


def test_thin_triangles_keep_mesh_closed(tmp):
    """A closed mesh with a completely flat triangle must load. Such triangles were once dropped, which opened the mesh."""
    m = trimesh.creation.box((50, 50, 50))
    a, b, c = m.faces[0]
    # split the longest edge of the first face, and close the seam with a triangle of no height
    e = max([(a, b), (b, c), (c, a)], key=lambda q: np.linalg.norm(m.vertices[q[0]] - m.vertices[q[1]]))
    mid, k = (m.vertices[e[0]] + m.vertices[e[1]]) / 2, len(m.vertices)
    rest = next(v for v in (a, b, c) if v not in e)
    faces = m.faces.tolist()[1:] + [[e[0], k, rest], [k, e[1], rest], [e[0], e[1], k]]
    t = trimesh.Trimesh(np.vstack([m.vertices, mid]), faces, process=False)
    assert t.is_watertight and not t.nondegenerate_faces().all()
    t.export(tmp / "thin.ply")
    assert vc.load(tmp / "thin.ply").is_watertight


def test_open_mesh_is_refused(tmp):
    m = trimesh.creation.box((50, 50, 50))
    m.update_faces(np.arange(len(m.faces)) > 0)
    m.export(tmp / "open.stl")
    code, res = run("inspect", tmp / "open.stl")
    assert code == 1 and "open edges" in res["reason"], res


if __name__ == "__main__":
    for name, f in [(k, v) for k, v in globals().items() if k.startswith("test_")]:
        with tempfile.TemporaryDirectory() as d:
            f(Path(d))
        print("ok  ", name)
