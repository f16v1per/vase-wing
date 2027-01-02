# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy>=2.0", "shapely>=2.0"]
#
# [tool.orcaslicer.plugin]
# name = "Vase Wing"
# description = "Turns a solid wing panel, standing on end, into one that prints in spiral vase mode with ribs and spar tubes."
# author = "f16v1per"
# version = "0.5.3"
# type = "slicing-pipeline"
# ///
"""Vase Wing: print an ordinary solid wing panel in spiral vase mode.

Stand the wing on end, turn on spiral vase, select this plugin, and slice. Thin slits are
cut into every layer so the single line also draws crossing ribs, spar tubes, and pockets.

It finds holes itself, starts every new wall at 45 degrees so nothing begins in mid-air, and
checks each layer. If a layer cannot be drawn as one line, slicing stops with the reason.
"""
import json
import math

import numpy as np
import shapely
from shapely import affinity
from shapely.geometry import LineString, Polygon, box
from shapely.ops import unary_union

DEFAULTS = {
    "enabled": True,
    "rib_angle_1": 45.0,      # degrees from vertical, leaning toward one edge. 0 runs straight along the span
    "rib_angle_2": -45.0,     # degrees from vertical, second set of ribs
    "rib_spacing_1": 35.0,    # mm between ribs of the first set, measured along the chord. The gap square to the ribs is this times cos(angle). 0 turns the set off
    "rib_spacing_2": 35.0,    # mm between ribs of the second set. stagger_crossings widens it by up to 15% if both sets are equal
    "rib_start_z": 0.0,       # mm above the bed where the ribs begin. They grow out of the skin at rib_overhang_limit from there. 0 = from the bed
    "rib_end_z": 0.0,         # mm above the bed where the ribs stop. 0 = to the top
    "lightening_holes": True, # leave ribs open between crossings
    "slit_width": 0.02,       # mm. The two lines of a rib sit this far apart
    "rib_strip": 2.0,         # mm of rib kept along the skin beside the lightening holes
    "hole_shape": "straight", # edge of each lightening hole: straight (45 degrees), arc or parabola. The upper side never leans past rib_overhang_limit
    "rib_return_coefficient": 0.5, # how quickly a rib returns to the skin after a crossing. Straight edge angle = this x 90 degrees: 0.5 = 45, 1 = at once, 0 = never (solid ribs). Curves are squeezed or stretched by the same amount
    "contact_length": 3.0,    # mm along the span, around each crossing, where the ribs stay full depth
    "one_sided_ribs": False,  # each rib grows from one skin and reaches across to the other, instead of two halves meeting in the middle
    "stringers_per_bay": 0,   # straight stiffeners along the span on both skins, in each gap between the lines where ribs cross. 0 = none
    "stringer_height": 2.0,   # mm each stringer reaches in from the skin
    "stringer_direction": "span", # span: straight along the span. ribs: parallel to each set of ribs, so the two sets of stringers cross in the middle of each diamond
    "stringer_position": "bay", # bay: centred between neighbouring rib crossings. intersection: in line with the crossings, centred on each diamond between ribs
    "stringer_zigzag": False, # stringers weave from side to side like the spar seams, instead of running straight
    "stringer_zigzag_width": 2.0, # mm from one side of the zigzag to the other
    "rib_overhang_limit": 45.0, # degrees from vertical that a rib may lean out as it grows: the upper edge of each opening, and ribs growing out of the skin. Above 0, up to 90 = no limit
    "seam_zigzag": 0.25,      # tube seams sweep side to side by this part of the hole width, up to 0.5. 0 keeps them straight
    "seam_side": "nearest",   # skin that spar holes and pockets open through: nearest (the skin they sit closest to), bottom or top. Top is the side the camber bulges toward. One-sided ribs grow from the same skin
    "stagger_crossings": True, # keep rib crossings off a shared layer, which prints as a weak line around the wing
    "top_layers": 3,          # layers that close upward-facing ends, 0 = open. The same single line snakes from skin to skin
    "bottom_layers": 3,       # solid bottom layers. In OrcaSlicer the slicer's own setting is used. The last one is filled so that every layer above starts at the wing's edge, clear of the ribs. 0 = leave it
    "bridge_islands": True,   # tie a wing that splits into pieces together with a double line you cut off later
}
MIN_THICK = 3.0
MAX_BRIDGE = 10.0         # mm a tie or wall may span over air
SHORT_BRIDGE = 6.0        # mm a rib between the skin and a hole may span over air
MAX_STAGGER = 0.15        # most that the second rib spacing is widened, as a part of it
MAX_ZIGZAG = 0.5          # widest zigzag of a seam, as a part of the hole width: it then swings a quarter of the width each way
MAX_ANGLE = 60.0          # steeper ribs would overhang too far from one layer to the next
MAX_STRINGERS = 10        # most stringers in one gap between ribs
MIN_STRINGER_GAP = 3.0    # mm along the chord between stringers, or the skin between them could not be printed
MIN_CAMBER = 0.005        # mean camber, as a part of the chord, below which a section counts as symmetric: it has no top or bottom
SEAM_SIDES = ("nearest", "bottom", "top")


class Refuse(Exception):
    """The wing cannot be printed as one line. The message is shown to the user."""


class NoLine(Refuse):
    """Some layers failed. Joining the holes to the other skin may still work."""


# ------------------------------------------------------------------ geometry helpers
def parts(g, min_area=0.0):
    return [p for p in getattr(g, "geoms", [g]) if p.geom_type == "Polygon" and not p.is_empty and p.area > min_area]


def fill(g):
    return unary_union([Polygon(p.exterior) for p in parts(g)])


def grooves(g, width=0.3):
    """Hairline grooves cut into the walls of holes. A seam replaces them, and crossing one would leave slivers."""
    out = []
    for p in parts(g):
        for r in p.interiors:
            h = Polygon(r)
            wide = h.buffer(-width / 2, join_style=2).buffer(width / 2 + 1e-3, join_style=2)
            if not wide.is_empty:                     # leave a slot alone if all of it is this thin
                out += [q for q in parts(h.difference(wide), 0.02)]
    return unary_union(out)


def slots(g, near, width=0.3):
    """Openings from hairline slots just behind the skin out through it. Such a slot is drawn on purpose: the line runs
    in along one side and back along the other, which adds a double wall there."""
    out = []
    for p in parts(g):
        for h in map(Polygon, p.interiors):
            if h.area > 0.02 and h.buffer(-width / 2, join_style=2).is_empty and h.distance(p.exterior) < near:
                (ax, ay), (bx, by) = shapely.shortest_line(h, p.exterior).coords
                d = math.hypot(bx - ax, by - ay)
                if d > 1e-6:
                    ux, uy = (bx - ax) / d * 0.05, (by - ay) / d * 0.05
                    out.append(LineString([(ax - ux, ay - uy), (bx + ux, by + uy)]).buffer(0.03, cap_style=2))
    return unary_union(out)


def column(g, x):
    """Intervals of a shape along the vertical line at x, lowest first."""
    c = g.intersection(LineString([(x, -1e4), (x, 1e4)]))
    out = [(q.bounds[1], q.bounds[3]) for q in getattr(c, "geoms", [c]) if q.geom_type == "LineString" and not q.is_empty]
    return sorted(out)


def _chains(P1, k1, P2, k2):
    """Join one layer's segments into loops with numpy, the same loops _chains_walk finds: same start, direction and
    order. Segment i runs from edge k1[i] at P1[i] to edge k2[i] at P2[i]. None unless every edge is in two segments."""
    K = np.stack([k1, k2], 1).reshape(-1)             # in the order the walk meets them
    P = np.stack([P1, P2], 1).reshape(-1, 2)
    keys, e, count = np.unique(K, return_inverse=True, return_counts=True)
    if (count != 2).any():
        return None
    n = len(keys)
    occ = np.argsort(e, kind="stable").reshape(n, 2)  # both sightings of each edge, earlier first
    pt = P[occ[:, 1]]                                 # the walk keeps the later one's point
    rank = np.empty(n, dtype=np.int64)
    rank[np.argsort(occ[:, 0], kind="stable")] = np.arange(n)
    tri, E = occ // 2, e.reshape(-1, 2)
    # A state is an edge and the segment the walk leaves it by: 2u for its earlier segment, 2u + 1 for its later one.
    u = np.repeat(np.arange(n), 2)
    side = np.tile([0, 1], n)
    j = tri[u, side]
    u2 = np.where(E[j, 0] == u, E[j, 1], E[j, 0])
    nxt = 2 * u2 + (tri[u2, 0] == j)
    steps = int(2 * n).bit_length() + 1
    val = 2 * rank[u] + side                          # the walk starts each loop at its first-met edge, earlier segment
    lo, jump = val, nxt
    for _ in range(steps):
        lo, jump = np.minimum(lo, lo[jump]), jump[jump]
    keep = lo % 2 == 0                                # the direction the walk takes round each loop
    start = keep & (val == lo)
    idx = np.arange(2 * n)
    d, jump = np.where(start, 0, 1), np.where(start, idx, nxt)
    for _ in range(steps):
        d, jump = d + d[jump], jump[jump]
    s, lo, d = idx[keep], lo[keep], d[keep]
    L = np.bincount(lo // 2, minlength=n)[lo // 2]
    pos = np.where(d == 0, 0, L - d)
    order = np.lexsort((pos, lo))
    s, lo = s[order], lo[order]
    cut = np.flatnonzero(np.diff(lo)) + 1
    return [pt[q // 2] for q in np.split(s, cut) if len(q) > 2]


def _chains_walk(P1, k1, P2, k2, z):
    """Join one layer's segments into loops by walking them. For meshes _chains turns down."""
    k1, k2 = k1.tolist(), k2.tolist()
    link, pt = {}, {}
    for i in range(len(k1)):
        link.setdefault(k1[i], []).append((k2[i], i))
        link.setdefault(k2[i], []).append((k1[i], i))
        pt[k1[i]], pt[k2[i]] = P1[i], P2[i]
    used, loops = set(), []
    for start in link:
        loop, k = [], start
        while True:
            nxt = next(((j, i) for j, i in link[k] if i not in used), None)
            if nxt is None:
                break
            used.add(nxt[1])
            loop.append(pt[k])
            k = nxt[0]
        if len(loop) > 2:
            if k != start:
                raise Refuse(f"The wing's mesh is not closed near {z:.1f} mm. Repair the model first.")
            loops.append(loop)
    return loops


def slice_mesh(V, T, zs):
    """Cross-sections of a closed triangle mesh, following shared edges so loops always close."""
    _, first, inv = np.unique(np.round(V, 5), axis=0, return_index=True, return_inverse=True)
    V, T = V[first], inv.reshape(-1)[T]
    T = T[(T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 0] != T[:, 2])]
    tz = V[:, 2][T]
    lo, hi = tz.min(1), tz.max(1)
    out, n = [], len(V)
    for z in zs:
        z = z + 1.3e-6
        t = T[(lo < z) & (hi > z)]
        if not len(t):
            out.append(Polygon())
            continue
        up = V[:, 2][t] > z
        lone = np.where(up.sum(1) == 1, up.argmax(1), (~up).argmax(1))
        r = np.arange(len(t))
        a, b, c = t[r, lone], t[r, (lone + 1) % 3], t[r, (lone + 2) % 3]

        def cross(p, q):
            f = ((z - V[p, 2]) / (V[q, 2] - V[p, 2]))[:, None]
            return V[p, :2] + f * (V[q, :2] - V[p, :2]), np.minimum(p, q) * n + np.maximum(p, q)

        P1, k1 = cross(a, b)
        P2, k2 = cross(a, c)
        chains = _chains(P1, k1, P2, k2)
        if chains is None:
            chains = _chains_walk(P1, k1, P2, k2, z)
        loops = [Polygon(loop).buffer(0) for loop in chains]
        g = Polygon()
        for p in sorted(loops, key=lambda p: -p.area):
            g = g.symmetric_difference(p)
        out.append(g)
    return out


# ------------------------------------------------------------------ the planner
def plan(S, zs, lw, cfg, rec=None):
    """S: solid cross-section per layer, zs: heights. Returns the slit layers and a report.

    rec: optional dict that receives every cut and added strip, so vase_convert.py can build a solid.
    Its lists stop at the last layer that holds material."""
    full = [bool(parts(s, 0.05)) for s in S]
    if not any(full):
        raise Refuse("No material found in any layer. Is this one solid wing panel?")
    n = len(S) - full[::-1].index(True)               # a slice level with the top face, or through a sharp tip, is empty
    if not all(full[:n]):
        raise Refuse(f"No material found at {zs[full.index(False)]:.1f} mm, with the wing above it. Is this one solid wing panel?")
    side = _seam_side(cfg)
    try:
        out, note = _plan(S[:n], zs[:n], lw, cfg, None, rec)
    except NoLine as first:
        if side != "nearest":                         # the other skin might work, but it was not asked for
            raise NoLine(f"{first} The seams were kept on the {side} skin. seam_side nearest lets them move to the other skin, which may work.")
        try:
            out, note = _plan(S[:n], zs[:n], lw, cfg, first.turn + 180, rec)
        except Refuse:
            raise first
    return out + [Polygon()] * (len(S) - n), note


def _seam_side(cfg):
    side = str(cfg.get("seam_side", "nearest")).strip().lower()
    if side not in SEAM_SIDES:
        raise Refuse("seam_side must be nearest, bottom or top.")
    return side


def _camber(S):
    """Mean camber of sections laid with the chord along x, as a part of the chord. Positive when the camber line bulges
    toward +y, which makes +y the top. The chord runs from the middle of one end to the middle of the other, so a slight
    turn of the whole section does not read as camber."""
    total, weight = 0.0, 0.0
    for s in S[::max(1, len(S) // 40)]:
        g = fill(s)
        if g.is_empty:
            continue
        x0, _, x1, _ = g.bounds
        c = x1 - x0
        if c < 5:
            continue
        ends = [column(g, x) for x in (x0 + 0.01 * c, x1 - 0.01 * c)]
        if not all(ends):
            continue
        (xa, ya), (xb, yb) = [(x, (e[0][0] + e[-1][1]) / 2) for x, e in zip((x0 + 0.01 * c, x1 - 0.01 * c), ends)]
        mids = []
        for x in np.linspace(x0 + 0.05 * c, x1 - 0.05 * c, 37):
            col = column(g, x)
            if col:
                mids.append((col[0][0] + col[-1][1]) / 2 - (ya + (yb - ya) * (x - xa) / (xb - xa)))
        if mids:
            total += float(np.mean(mids))             # mm, summed over sections of every chord
            weight += c
    return total / weight if weight else 0.0


def _chord_angle(S, side="nearest"):
    """Turn that lays the chord along x, with the skin that the seams open through underneath: the one the holes sit
    closest to, or the bottom or top as the camber shows it."""
    ref = S[len(S) // 2]
    if ref.is_empty:
        raise Refuse("No material found halfway up. Is this one solid wing panel?")
    q = np.array(fill(ref).minimum_rotated_rectangle.exterior.coords)
    e = max((q[1] - q[0], q[2] - q[1]), key=np.linalg.norm)
    ang = (math.degrees(math.atan2(e[1], e[0])) + 90) % 180 - 90
    below, above = 1e9, 1e9
    for s in S[::4]:
        for p in parts(affinity.rotate(s, -ang, origin=(0, 0)), 1.0):
            for h in p.interiors:
                h = Polygon(h)
                x = (h.bounds[0] + h.bounds[2]) / 2
                a, b = column(h, x), column(Polygon(p.exterior), x)
                if h.area > 0.5 and a and b:
                    below, above = min(below, a[0][0] - b[0][0]), min(above, b[-1][1] - a[-1][1])
    if side == "nearest":
        return ang if below <= above else ang + 180
    camber = _camber([affinity.rotate(s, -ang, origin=(0, 0)) for s in S])
    if abs(camber) < MIN_CAMBER:                      # no top or bottom: _plan refuses, once it knows this is a wing
        return ang
    return ang if (camber > 0) == (side == "bottom") else ang + 180   # the seams open through the skin at -y


def _plan(S, zs, lw, cfg, turn, rec=None):
    n, note = len(S), []
    zs = np.asarray(zs, float)
    dz = np.diff(zs, prepend=zs[0] - (zs[1] - zs[0]))
    slit, stub = float(cfg["slit_width"]), float(cfg["rib_strip"])
    sets = []
    for j in ("1", "2"):
        a, p = float(cfg["rib_angle_" + j]), float(cfg["rib_spacing_" + j])
        if p == 0:
            continue
        if p < 5:
            raise Refuse(f"rib_spacing_{j} must be 0 (off) or at least 5 mm.")
        if abs(a) > MAX_ANGLE:
            raise Refuse(f"rib_angle_{j} must be between -{MAX_ANGLE:.0f} and {MAX_ANGLE:.0f} degrees, or the ribs would print over air.")
        sets.append((math.tan(math.radians(a)), p))
    start, end = float(cfg["rib_start_z"]), float(cfg["rib_end_z"])
    if not (start >= 0 and end >= 0):
        raise Refuse("rib_start_z and rib_end_z must be 0 or more, in mm above the bed.")
    if end and end <= start:
        raise Refuse(f"rib_end_z ({end:g} mm) must be above rib_start_z ({start:g} mm), or 0 to run the ribs to the top.")
    if start > zs[-1]:
        raise Refuse(f"rib_start_z ({start:g} mm) is above the top of the wing. To leave out the ribs, set rib_spacing_1 and rib_spacing_2 to 0.")
    rib_from, rib_to = int(np.searchsorted(zs, start)), int(np.searchsorted(zs, end, side="right")) if end else n
    if rib_from >= rib_to:
        raise Refuse(f"No layer lies between rib_start_z ({start:g} mm) and rib_end_z ({end:g} mm).")
    if sets and (rib_from > 0 or rib_to < n):
        note.append(f"Ribs only from {zs[rib_from]:.1f} mm to {zs[rib_to - 1]:.1f} mm. Spar holes and pockets are still joined to the skin outside that range.")
    shape, contact = str(cfg["hole_shape"]).strip().lower(), float(cfg["contact_length"])
    if shape not in ("straight", "arc", "parabola"):
        raise Refuse("hole_shape must be straight, arc or parabola.")
    if not 0 <= contact <= 50:
        raise Refuse("contact_length must be 0 to 50 mm.")
    one_sided = bool(cfg["one_sided_ribs"])
    overhang = float(cfg["rib_overhang_limit"])
    if not 0 < overhang <= 90:
        raise Refuse("rib_overhang_limit must be more than 0 and at most 90 degrees from vertical. 90 means no limit.")
    # mm a rib may grow per mm of height. 45 degrees gives exactly 1. 90 lets it reach any depth at once: a large number
    # rather than infinity, which would turn the height left before a hole, 0 at the hole itself, into nan
    rib_rate = 1e6 if overhang >= 90 else round(math.tan(math.radians(overhang)), 12)
    back = float(cfg["rib_return_coefficient"])
    if not 0 <= back <= 1:
        raise Refuse("rib_return_coefficient must be 0 to 1. 0.5 gives 45 degree edges, 1 returns to the skin at once.")
    back_rate = 1e6 if back >= 1 else round(math.tan(math.radians(back * 90)), 12)   # mm of depth lost per mm of height
    try:
        stringers, stringer_h = float(cfg["stringers_per_bay"]), float(cfg["stringer_height"])
    except (TypeError, ValueError):
        raise Refuse("stringers_per_bay and stringer_height must be numbers.")
    if stringers != int(stringers) or not 0 <= stringers <= MAX_STRINGERS:
        raise Refuse(f"stringers_per_bay must be a whole number from 0 to {MAX_STRINGERS}.")
    stringers = int(stringers)
    if stringers and not 0.5 <= stringer_h <= 20:
        raise Refuse("stringer_height must be 0.5 to 20 mm.")
    stringer_zig, stringer_zw = bool(cfg["stringer_zigzag"]), float(cfg["stringer_zigzag_width"])
    on_crossings = str(cfg["stringer_position"]).strip().lower()
    if on_crossings not in ("bay", "intersection"):
        raise Refuse("stringer_position must be bay or intersection.")
    on_crossings = on_crossings == "intersection"
    along_ribs = str(cfg["stringer_direction"]).strip().lower()
    if along_ribs not in ("span", "ribs"):
        raise Refuse("stringer_direction must be span or ribs.")
    along_ribs = along_ribs == "ribs"
    if stringers and stringer_zig and not 0.6 <= stringer_zw <= 20:
        raise Refuse("stringer_zigzag_width must be 0.6 to 20 mm. A narrower zigzag would not cross the gap between the lines.")
    if stringers and not sets:
        raise Refuse("stringers_per_bay needs at least one set of ribs, whose spacing sets the gaps the stringers divide.")
    if float(cfg["seam_zigzag"]) > MAX_ZIGZAG:
        note.append(f"seam_zigzag {float(cfg['seam_zigzag']):g} is more than the largest, {MAX_ZIGZAG:g}, so {MAX_ZIGZAG:g} was used.")
    gap = lw * 1.55                                 # solid left between slits: room for two overlapping lines
    hs = slit / 2
    S = [unary_union(parts(s, 0.05)) for s in S]
    thin, slot = [grooves(s) for s in S], [slots(s, gap) for s in S]
    if any(not t.is_empty for t in slot):
        note.append(f"Kept a hairline slot just behind the skin in {sum(not t.is_empty for t in slot)} layers, as a double wall that the line runs in and out of.")
    S = [s if t.is_empty else unary_union([s, t.buffer(2e-3, join_style=2)]) for s, t in zip(S, thin)]
    if any(not t.is_empty for t in thin):
        note.append(f"Filled hairline grooves inside holes in {sum(not t.is_empty for t in thin)} layers. The new seams replace them.")
    S = [s if t.is_empty else s.difference(t) for s, t in zip(S, slot)]

    # work in a frame with the chord along x
    side = _seam_side(cfg)
    ang = _chord_angle(S, side) if turn is None else turn
    S = [affinity.rotate(s, -ang, origin=(0, 0)) for s in S]
    b = fill(S[n // 2]).bounds
    if (b[2] - b[0]) < 2 * (b[3] - b[1]):
        raise Refuse("This does not look like a wing standing on end. Rotate it so the span points up.")
    camber = _camber(S)
    if side != "nearest" and abs(camber) < MIN_CAMBER:
        raise Refuse(f"seam_side {side} needs a cambered section, but this one is symmetric (mean camber {100 * abs(camber):.1f}% of the chord), "
                     "so it has no top or bottom. Use seam_side nearest.")
    if abs(camber) >= MIN_CAMBER:
        note.append(f"Spar holes and pockets open through the {'bottom' if camber > 0 else 'top'} skin "
                    f"(mean camber {100 * abs(camber):.1f}% of the chord), " + ("as seam_side asked." if side != "nearest" else
                    "the skin they sit nearest." if turn is None else "the skin they sit furthest from, because the near one did not give one line."))
    else:
        note.append("The section is symmetric, so it has no top or bottom. Spar holes and pockets open through the skin they sit "
                    + ("nearest." if turn is None else "furthest from, because the near one did not give one line."))

    if cfg["stagger_crossings"] and len(sets) == 2 and abs(sets[0][1] - sets[1][1]) < 0.02 * sets[0][1] and abs(sets[0][0] - sets[1][0]) > 0.05:
        wide = 1 + min(MAX_STAGGER, 1 / max(1, round((b[2] - b[0]) / sets[1][1])))
        sets[1] = (sets[1][0], sets[1][1] * wide)
        note.append(f"Second rib spacing widened by {100 * (wide - 1):.0f}% to {sets[1][1]:.1f} mm, so the ribs do not all cross on the same layer. Turn off staggering to keep the spacings equal.")

    # layers that split into pieces
    pieces = [len(parts(s, 1.0)) for s in S]
    S = [unary_union(parts(s, 1.0)) if k > 1 else s for s, k in zip(S, pieces)]
    split, gaps, untied = None, [], list(S)
    if max(pieces) > 1:
        split = next(i for i, k in enumerate(pieces) if k > 1)
        where = f"From {zs[split]:.1f} mm up, the wing splits into {pieces[split]} separate pieces, which one line cannot print."
        if split == 0:
            raise Refuse(where + " Try standing it on its other end.")
        if not cfg["bridge_islands"]:
            raise Refuse(where + " Set bridge_islands to true in the plugin's Config tab to tie them together with a strip that you cut off after printing.")
        last = next((i for i in range(split, n) if pieces[i] < 2), n)      # where the pieces join again, if they do
        if max(pieces[last:], default=1) > 1:
            raise Refuse(where + " It splits more than once along the span, which this version cannot tie together.")
        ps = sorted(parts(S[split]), key=lambda p: p.bounds[0])
        gaps = [(p.bounds[2], r.bounds[0]) for p, r in zip(ps, ps[1:])]
        near2 = [shapely.shortest_line(p, r) for p, r in zip(ps, ps[1:])]
        if last < n and max(s.length for s in near2) > MAX_BRIDGE:
            raise Refuse(where + f" They join again at {zs[last]:.1f} mm, so a wide wall there would start in mid-air. Try its other end.")
        short = all(s.length <= MAX_BRIDGE for s in near2)
        if short:                                     # the shortest straight tie, the same on every layer
            ties = []
            for s in near2:
                (ax, ay), (bx, by) = s.coords[0], s.coords[-1]
                ux, uy = (bx - ax) / s.length, (by - ay) / s.length
                ties.append(LineString([(ax - ux, ay - uy), (bx + ux, by + uy)]).buffer(gap / 2, cap_style=2))
            for i in range(split, last):
                S[i] = unary_union([S[i]] + ties)
            length = sum(s.length for s in near2)
        else:                                         # too wide to bridge: lie on the skin, which has a wall under it
            if any(g1 <= g0 for g0, g1 in gaps):
                raise Refuse(where + " They overlap along the chord, so they cannot be tied along the skin.")
            whole = fill(S[split - 1])
            ends = [gaps[0][0] - 1, gaps[-1][1] + 1]

            def skin_band(sign):
                b = whole.difference(affinity.translate(whole, 0, sign * gap))
                b = b.intersection(box(ends[0] - 1, -1e4, ends[1] + 1, 1e4))
                return max(parts(b), key=lambda p: p.area)

            def broken(b):                            # a pocket that opens through this skin cuts the band short
                return b.bounds[0] > gaps[0][0] or b.bounds[2] < gaps[-1][1]
            _, k, sign = min((broken(skin_band(q)), skin_band(q).length, q) for q in (1, -1))      # the shorter unbroken skin
            band, at = skin_band(sign), 0 if sign > 0 else -1
            back = int(np.searchsorted(zs, zs[split - 1] - 5))             # follow the skin as it moves with height
            old = fill(S[back])
            edge = (lambda g, x: column(g, x)[0][0]) if sign > 0 else (lambda g, x: column(g, x)[-1][1])
            rate = [(edge(whole, x) - edge(old, x)) / (zs[split - 1] - zs[back]) for x in ends]
            tilt = (rate[1] - rate[0]) / (ends[1] - ends[0])
            legs = {}
            for i in range(split, last):
                ps = sorted(parts(S[i]), key=lambda p: p.bounds[0])
                if len(ps) != len(gaps) + 1:
                    raise Refuse(where + " The number of pieces changes higher up, which this version cannot tie together.")
                up = zs[i] - zs[split - 1]
                moved = affinity.affine_transform(band, [1, 0, tilt * up, 1, 0, (rate[0] - tilt * ends[0]) * up])
                add = [moved.intersection(box(p.bounds[2] - 0.8, -1e4, q.bounds[0] + 0.8, 1e4)) for p, q in zip(ps, ps[1:])]
                for j, (p, q) in enumerate(zip(ps, ps[1:])):
                    for e, x in ((p, p.bounds[2] - 0.1 - gap / 2), (q, q.bounds[0] + 0.1 + gap / 2)):
                        a, c = column(e, x), column(add[j], x)
                        if not a or not c or e.intersection(add[j]).area > 0.1:
                            continue
                        y0, y1 = sorted((sum(a[0]) / 2, sum(c[0]) / 2))        # a tab away from the skin: a leg joins it to the band
                        if y1 - y0 > MAX_BRIDGE:
                            raise Refuse(where + f" A piece stands {y1 - y0:.0f} mm from the skin, too far to tie to it.")
                        legs[(j, e is q)] = y1 - y0
                        add.append(box(x - gap / 2, y0, x + gap / 2, y1))
                S[i] = unary_union([S[i]] + add)
            length = k / 2 - 4 + sum(legs.values())
        note.append(f"CUT OFF AFTER PRINTING: a double line about {length:.0f} mm long ties the pieces together from "
                    f"{zs[split]:.1f} mm to {zs[last - 1]:.1f} mm, " + ("straight across the gap." if short else "along the skin."))

    F = [fill(s) for s in S]
    room = [f.buffer(-gap) for f in F]
    U = [unary_union([Polygon(r) for p in parts(s) for r in p.interiors if Polygon(r).area > 0.02]) for s in S]
    U0 = list(U)
    # blind holes: taper both ends at 45 degrees, so tubes and pockets never start in mid-air
    for order, step in ((range(n - 2, -1, -1), 1), (range(1, n), -1)):
        for i in order:
            j = i + step
            if U[j].is_empty:
                continue
            d = dz[max(i, j)]
            seat = U[j].buffer(-d, join_style=2)
            if seat.is_empty or U[i].covers(seat):
                continue
            seat = seat.intersection(room[i]).difference(U[i].buffer(1e-4))
            seat = [p for p in parts(seat, 0.01)]
            if seat:
                U[i] = unary_union([U[i]] + [p.buffer(2e-4) for p in seat])
    comps = [parts(u, 0.01) for u in U]

    # follow each hole down the wing
    side = [[] for _ in S]
    tracks, live = [], []
    for i in range(n - 1, -1, -1):
        free, nxt = set(range(len(comps[i]))), []
        for t in sorted(live, key=lambda t: -len(t["at"])):
            prev = comps[i + 1][t["at"][i + 1]]
            best = max(((prev.intersection(comps[i][k]).area, k) for k in free), default=(0, None))
            if best[0] > 0:
                t["at"][i] = best[1]
                free.discard(best[1])
                nxt.append(t)
        for k in free:
            t = {"at": {i: k}, "x": {}, "xw": {}}
            tracks.append(t)
            nxt.append(t)
        live = nxt
    for t in tracks:
        x = None
        for i in sorted(t["at"], reverse=True):
            x0, _, x1, _ = comps[i][t["at"][i]].bounds
            c, m = (x0 + x1) / 2, min(1.0, (x1 - x0) / 3)
            x = c if x is None else x + float(np.clip(c - x, -0.9 * dz[i], 0.9 * dz[i]))
            x = min(max(x, x0 + m), x1 - m)
            t["x"][i] = x
        # weave the seam: its lines then lie across the gap in the layers below, so it cannot unzip
        width = float(np.median([comps[i][k].bounds[2] - comps[i][k].bounds[0] for i, k in t["at"].items()]))
        sweep = min(max(0.0, float(cfg["seam_zigzag"])), MAX_ZIGZAG) * width
        if sweep >= 0.6 and len(t["at"]) > 15:        # a smaller sweep would not cross the gap
            half, at, aw = sweep / 0.9, None, None    # mm of height per sweep, leaning 42 degrees
            for i in sorted(t["at"], reverse=True):   # the upper seam runs a quarter wave behind, like cos beside sin
                x0, _, x1, _ = comps[i][t["at"][i]].bounds
                m, c = min(1.0, (x1 - x0) / 5), t["x"][i]
                want, ww = (c + sweep * (abs((zs[i] / half + q) % 2 - 1) - 0.5) for q in (0, 0.5))
                at = want if at is None else at + float(np.clip(want - at, -dz[i], dz[i]))
                aw = ww if aw is None else aw + float(np.clip(ww - aw, -dz[i], dz[i]))
                t["x"][i] = at = min(max(at, x0 + m), x1 - m)
                t["xw"][i] = aw = min(max(aw, x0 + m), x1 - m)
    keep = []
    for t in tracks:                                  # slots that start just inside an edge open sideways
        ids = sorted(t["at"])
        i1, i0 = ids[-1], ids[0]
        edge = False
        for i, j in ((i1, i1 + 1), (i0, i0 - 1)):
            if 0 <= j < n and len(ids) <= 12:
                p = comps[i][t["at"][i]]
                edge = edge or p.difference(F[j]).area > 0.2 * p.area
        if edge:
            for i in ids:
                x0, y0, x1, y1 = comps[i][t["at"][i]].bounds
                fx0, _, fx1, _ = F[i].bounds
                m = 0.05 * (y1 - y0)
                side[i].append(box(fx0 - 1, y0 + m, x1 - 0.01, y1 - m) if x0 - fx0 < fx1 - x1 else box(x0 + 0.01, y0 + m, fx1 + 1, y1 - m))
        else:
            keep.append(t)
    tracks = sorted(keep, key=lambda t: -len(t["at"]))

    # join every hole to the lower skin, and brace it toward the upper skin
    low, web = [[] for _ in S], [[] for _ in S]
    joined = [set() for _ in S]
    slits = {}                                        # (kind, number) -> [(layer, x, y from, y to)]

    def add_low(i, x, top, name, own=None):
        c = column(F[i], x)
        if not c:
            return
        y0 = c[0][0] - 1
        for k in joined[i]:                           # start from a hole that is already joined
            if k != own:
                for a in column(comps[i][k], x):
                    if a[0] < top:
                        y0 = max(y0, a[1] - 0.02)
        if top - y0 > 0.02:
            r = box(x - hs, y0, x + hs, top)
            low[i].append(r)
            slits.setdefault(("join", name), []).append((i, x, y0, top))
            for k, p in enumerate(comps[i]):
                if k not in joined[i] and p.intersects(r):
                    joined[i].add(k)

    for name, t in enumerate(tracks):
        ids = sorted(t["at"])
        i0 = ids[0]
        for i in ids:
            k, x = t["at"][i], t["x"][i]
            col = column(comps[i][k], x)
            if not col:
                continue
            if k not in joined[i]:
                add_low(i, x, col[0][0] + 0.03, name, k)
            x = t["xw"].get(i, x)                     # the upper seam may weave out of step with the lower one
            col = column(comps[i][k], x)
            if not col:
                continue
            ins = [column(room[i], q) for q in (x - hs, x + hs)]          # clearance square to the skin, which may slope
            up = min(q[-1][1] for q in ins) if all(ins) else -1e9
            up = min(up, zs[i] - zs[i0] + col[-1][1]) if i0 > 0 else up
            for j, p in enumerate(comps[i]):
                if j != k:
                    up = min([up] + [a[0] - gap for a in column(p, x) if a[0] > col[-1][1]])
            if up > col[-1][1] + 0.3 and comps[i][k].bounds[2] - comps[i][k].bounds[0] > 3 * 1.0:
                web[i].append(box(x - hs, col[-1][1] - 0.03, x + hs, up))
                slits.setdefault(("web", name), []).append((i, x, col[-1][1] - 0.03, up))
        if i0 > 0:                                    # the joining slit grows up from the skin first
            x = t["x"][i0]
            col, sk = column(comps[i0][t["at"][i0]], x), column(F[i0], x)
            if col and sk:
                reach = col[0][0] - sk[0][0]
                for i in range(i0 - 1, -1, -1):
                    grow = reach - (zs[i0] - zs[i])
                    c = column(F[i], x)
                    if grow < 0.3 or not c:
                        break
                    add_low(i, x, c[0][0] + grow, name)

    # Where each layer will start. The slicer begins at the point nearest to where the last layer ended, and the last solid
    # layer ends in a patch at one edge of the wing (see below). Follow that patch upward, to keep every rib clear of it.
    base = [S[i].difference(unary_union([U[i]] + side[i] + low[i] + web[i])) for i in range(n)]
    last_solid, patch, seeds, starts = int(float(cfg["bottom_layers"])) - 1, None, [], [[] for _ in S]

    def follow(shapes, points):
        """The start of each layer above the solid ones, for every point where the last solid layer may end."""
        for i in range(last_solid + 1, n):
            e = parts(shapes[i].buffer(-lw / 2, join_style=2))
            if not e or not points:
                return
            ring = max(e, key=lambda q: q.area).exterior
            points = [ring.interpolate(ring.project(p)) for p in points]
            points = list({(round(p.x, 2), round(p.y, 2)): p for p in points}.values())
            yield i, points

    if 0 < last_solid < n - 1:
        i = last_solid
        (x0, _, x1, _), (t0, _, t1, _) = F[i].bounds, F[min(n - 1, split or n) - 1].bounds
        clear = [next((d for d in np.arange(0.5, (x1 - x0) / 4, 0.5) if sum(b_ - a_ for a_, b_ in column(F[i], e_ + s_ * d)) > MIN_THICK), 0)
                 for e_, s_ in ((x0, 1), (x1, -1))]   # how far in from each edge the ribs begin
        lean_in = (t0 - x0) - (x1 - t1)               # the edge that moves inward with height keeps the start on its tip
        step = 1 if (lean_in > 0 if abs(lean_in) > 0.02 * zs[-1] else clear[0] >= clear[1]) else -1
        tip = x0 if step > 0 else x1
        wide = next((d for d in np.arange(3.0, (x1 - x0) / 4, 0.5) if sum(b_ - a_ for a_, b_ in column(F[i], tip + step * d)) > 2.5), None)
        if wide is not None:
            wide += 1.5
            patch = F[i].intersection(box(min(tip, tip + step * wide) - 1, -1e4, max(tip, tip + step * wide) + (1 if step < 0 else 0), 1e4))
            at = tip + step * wide
            seeds = [p for q in parts(patch) for p in map(q.exterior.interpolate, np.arange(0, q.exterior.length, 1.0)) if abs(p.x - at) > 0.5]
            for i, points in follow(base, seeds):
                starts[i] = points

    # ribs
    near = [unary_union([U[i], fill(F[i].buffer(1, join_style=2).buffer(-1, join_style=2)).difference(F[i]).buffer(-0.04).buffer(0.04)] + side[i]).buffer(gap, quad_segs=4) for i in range(n)]
    near_up = [unary_union([near[i]] + [r.buffer(gap, quad_segs=2) for r in low[i] + web[i]]) for i in range(n)]
    # Beside a seam, a rib would share its opening in the skin, or leave a sliver between the two. Stop it well short.
    apart = [unary_union([box(r.bounds[0] - 3 * lw, r.bounds[1] - gap, r.bounds[2] + 3 * lw, r.bounds[3] + gap) for r in low[i] + web[i]]) for i in range(n)]
    for g in S + F + near + near_up + apart:
        shapely.prepare(g)
    ribs = [[] for _ in S]
    xs = np.array([f.bounds for f in F])
    x_min, x_max = xs[:, 0].min(), xs[:, 2].max()

    ids_ = [0]

    def hole_cut(at, s):
        """Depth cut from a rib. at: (height to the nearest crossing, half the height between crossings), or None.
        s: depth that can be cut here before only the strip is left. Curves reach it halfway between crossings."""
        if at is None:
            return 0.0
        u, w = at[0] - contact / 2, at[1] - contact / 2   # measured from the edge of the full-depth zone
        if u <= 0 or w <= 0:
            return 0.0
        if shape == "straight":
            return u * back_rate                      # 45 degrees at 0.5, which the strip then flattens into a trapezoid
        # Curves advance along their own shape back_rate times as fast: 1 at 0.5, the curve as drawn. Faster, they reach
        # the strip early and run along it; slower, they stop short of it at the midpoint; 0 never leaves full depth
        u = min(w, u * back_rate)
        if s <= 0 or u <= 0:
            return 0.0
        v = max(0.0, w - u)                           # height from the midpoint between crossings
        if shape == "parabola":
            return s * (1 - (v / w) ** 2)
        if s >= w:                                    # a half circle is the deepest arc there is
            return math.sqrt(w * w - v * v)
        r = (w * w + s * s) / (2 * s)                 # the circle through both ends of the opening and its deepest point
        return math.sqrt(r * r - v * v) - (r - s)

    def rib(xf, opened, i_from=0, i_to=n, depth=None):
        """depth: a stringer, which reaches this far in from each skin and no further. Returns whether any of it was kept."""
        ids_[0] += 1
        sided, kept = one_sided and depth is None, False
        rows = {}                                     # layer: x, both skins, both full lengths, and which ends rest on a hole
        for i in range(i_from, i_to):
            x = xf(zs[i])
            if xs[i, 0] + 1.5 < x < xs[i, 2] - 1.5:
                c = column(F[i], x)
                if c and c[-1][1] - c[0][0] >= MIN_THICK and min(q[1] - q[0] for q in c) > gap:
                    y0, y1 = c[0][0], c[-1][1]
                    mid = (y0 + y1) / 2
                    # one-sided: the lower half runs on to the far skin, or to the first hole in its way
                    top = c[0][1] - gap if sided else min(mid - gap / 2, c[0][1] - gap)
                    free_top = top
                    for a in column(near[i], x):
                        if a[1] > y0:
                            top = min(top, a[0])
                    bot = max(top + gap if sided else mid + gap / 2, c[-1][0] + gap)
                    free = free_top, bot
                    for a in column(near_up[i], x):
                        if a[0] < y1:
                            bot = max(bot, a[1])
                    on = top < free[0], bot > free[1]
                    for a in column(apart[i], x):
                        if a[1] > y0:
                            top = min(top, a[0])
                        if a[0] < y1:
                            bot = max(bot, a[1])
                    nl, nu = max(0.0, top - y0), max(0.0, y1 - bot)
                    if sided and len(c) == 1 and top >= free_top - 0.01:
                        nu = 0.0                      # it reached the far skin: no upper half
                    for p in starts[i]:               # a layer that starts on a rib rides along it and skips a part of the wing
                        if abs(p.x - x) < 1.5 * lw:
                            nl, nu = (0.0, nu) if p.y < mid else (nl, 0.0)
                    rows[i] = x, (y0, y1), (nl, nu), on
        at = {i: opened(zs[i]) for i in rows}
        for e in (0, 1):
            cut = {i: hole_cut(at[i], rows[i][2][e] - stub) for i in rows}
            if shape != "straight" or rib_rate < back_rate:   # the upper edge of an opening is an overhang: keep it to rib_overhang_limit
                for i in range(i_to - 2, i_from - 1, -1):
                    if i in cut and i + 1 in cut:
                        cut[i] = min(cut[i], cut[i + 1] + dz[i + 1] * rib_rate)
            ahead, reach = {}, None                  # height left until the rib meets a hole, so that it has grown to full length there
            for i in range(i_to - 1, i_from - 1, -1):
                if i in rows and rows[i][3][e]:
                    reach = zs[i]
                ahead[i] = 1e9 if reach is None else reach - zs[i]
            last = 0.0
            for i in range(i_from, i_to):
                d = 0.0
                if i in rows:
                    x, skin, full, on = rows[i]
                    d = min(full[e], max(stub, full[e] - min(cut[i], ahead[i] * rib_rate)))
                    if depth is not None:             # a stringer that would meet the other skin's, or a hole, is left out there
                        d, on = (depth if full[e] >= depth else 0.0), (False, False)
                    # a short rib that ends on a hole is held at both ends, so it may start at once.
                    # Any other grows no faster than rib_overhang_limit, and so does every rib where rib_start_z begins them
                    if (i > i_from or i_from > 0) and not (on[e] and d <= SHORT_BRIDGE and (i_from == 0 or zs[i] - zs[i_from] >= d / rib_rate)):
                        d = min(d, last + dz[i] * rib_rate)
                    if d > 0.25:
                        ribs[i].append((ids_[0] if e == 0 else -ids_[0], x, skin[e], d))
                        kept = True
                last = d
        return kept

    span = zs[-1]
    for s, (lean, p) in enumerate(sets):
        other = sets[1 - s] if len(sets) == 2 else None
        if other and abs(other[0] - lean) < 0.05:
            other = None                              # parallel sets never cross

        def make(c):
            line = lambda z: c + lean * z

            def opened(z):                            # height to the nearest crossing, and half the height between crossings
                if not other or not cfg["lightening_holes"]:
                    return None
                d = (line(z) - other[0] * z + other[1] / 2) % other[1] - other[1] / 2
                rel = abs(lean - other[0])
                return abs(d) / rel, other[1] / 2 / rel
            rib(line, opened, rib_from, rib_to)

        reach = [0.0, lean * span]
        for k in range(math.floor((x_min - max(reach)) / p), math.ceil((x_max - min(reach)) / p) + 1):
            make(k * p)
    # stringers along the span ("span"): each from the rib below to the rib above. A diamond between two ribs of each set
    # has crossings at its middle and at both sides. "bay" divides each half of it evenly, so stringers sit between
    # neighbouring crossings. "intersection" divides the whole diamond, so one stringer lines up with the crossings above and
    # below. Stringers in line from one diamond to the next (equal spacings give this) are joined into one where they meet
    stringer_ids = set()
    if stringers:
        zw = stringer_zw if stringer_zig else 0.0
        # the zigzag leans like the seams, 42 degrees, but no further than rib_overhang_limit leaves after the stringer's own lean
        own = max(abs(t) for t, _ in sets) if along_ribs else 0.0
        zig_slope = min(0.9, rib_rate - own)
        if zw and zig_slope < 0.1:
            raise Refuse(f"stringer_zigzag has no room to lean: ribs at {math.degrees(math.atan(own)):.0f} degrees already use the "
                         f"rib_overhang_limit of {overhang:g} degrees. Raise rib_overhang_limit, use smaller rib angles, or turn off stringer_zigzag.")
        half = zw / zig_slope if zw else 1.0          # mm of height per sweep

        def wave(z):                                  # in step on every stringer, so neighbours never close up
            return zw * (abs((z / half) % 2 - 1) - 0.5) if zw else 0.0
        zig_note = (f", weaving {zw:g} mm side to side" + (f" and leaning at most {math.degrees(math.atan(zig_slope)):.0f} degrees more than the stringer, "
                    "to keep within rib_overhang_limit" if zig_slope < 0.9 else "")) if zw else ""

    if stringers and along_ribs:
        # parallel to each set of ribs, evenly spaced between neighbouring ribs of that set. With one per gap, the stringers of
        # one set cross the other set's ribs halfway between crossings, and the two sets of stringers cross in each diamond's middle
        apart_ = [p / (stringers + 1) for _, p in sets]
        every = min(apart_)
        if every < MIN_STRINGER_GAP:
            raise Refuse(f"With {stringers} stringers per bay, they would be {every:.1f} mm apart along the chord. "
                         f"Use fewer stringers_per_bay, or a larger rib spacing, to keep them at least {MIN_STRINGER_GAP:g} mm apart.")
        if stringer_zig and stringer_zw > every:
            raise Refuse(f"stringer_zigzag_width ({stringer_zw:g} mm) must be no more than the gap between stringers, {every:.1f} mm here.")
        for (lean, p), step in zip(sets, apart_):
            reach = [0.0, lean * zs[-1]]
            for k in range(math.floor((x_min - max(reach)) / p) - 1, math.ceil((x_max - min(reach)) / p) + 1):
                for j in range(stringers):
                    c = k * p + (j + 1) * step
                    if rib(lambda z, c=c, lean=lean: c + lean * z + wave(z), lambda z: None, rib_from, rib_to, stringer_h):
                        stringer_ids.add(ids_[0])
        if on_crossings:
            note.append("stringer_position applies only to stringers along the span, so it was not used.")
        note.append(f"{len(stringer_ids)} stringers parallel to the ribs, {stringer_h:g} mm high on each skin, {stringers} between neighbouring "
                    f"ribs of each set, " + " and ".join(dict.fromkeys(f"{q:.1f}" for q in apart_)) + f" mm apart along the chord{zig_note}. "
                    "Where one meets a rib or another stringer, the skin has a short opening like the one at each rib crossing.")
    elif stringers:
        crossing = len(sets) == 2 and abs(sets[0][0] - sets[1][0]) > 0.05
        width = min(p for _, p in sets) if crossing else sets[0][1]       # across a diamond at its widest, or between parallel ribs
        gap_ = width / 2 if crossing and not on_crossings else width      # what the stringers divide evenly
        every = gap_ / (stringers + 1)
        if every < MIN_STRINGER_GAP:
            raise Refuse(f"With {stringers} stringers per bay, they would be {every:.1f} mm apart along the chord. "
                         f"Use fewer stringers_per_bay, or a larger rib spacing, to keep them at least {MIN_STRINGER_GAP:g} mm apart.")
        if stringer_zig and stringer_zw > every:
            raise Refuse(f"stringer_zigzag_width ({stringer_zw:g} mm) must be no more than the gap between stringers, {every:.1f} mm here.")
        z_lo, z_hi = zs[rib_from], zs[rib_to - 1]
        offsets = [(j + 1) * every - gap_ / 2 for j in range(stringers)]             # about the middle of each gap
        if crossing and not on_crossings:             # both halves of the diamond, never its middle
            offsets = [side * gap_ / 2 + u for side in (-1, 1) for u in offsets]
        runs = []                                     # (x, first layer, layer after the last)
        if crossing:
            (t1, p1), (t2, p2) = sets
            slope = max(min(abs(t1), abs(t2)), 0.1)

            def inside(x, t, p, a):                   # heights where x lies between ribs a and a + 1 of a set
                if abs(t) < 1e-9:
                    return (-1e9, 1e9) if a * p <= x <= (a + 1) * p else (1, 0)
                lo, hi = (x - (a + 1) * p) / t, (x - a * p) / t
                return (lo, hi) if lo < hi else (hi, lo)
            reach1 = [0.0, t1 * zs[-1]]
            for a in range(math.floor((x_min - max(reach1)) / p1) - 1, math.ceil((x_max - min(reach1)) / p1) + 2):
                # centre of bay (a, b): x - t1 z = (a + 0.5) p1 and x - t2 z = (b + 0.5) p2
                bs = [((a + 0.5) * p1 + (t1 - t2) * z) / p2 - 0.5 for z in (z_lo - width, z_hi + width)]
                for b in range(math.floor(min(bs)), math.ceil(max(bs)) + 1):
                    zc = ((b + 0.5) * p2 - (a + 0.5) * p1) / (t1 - t2)
                    xc = (a + 0.5) * p1 + t1 * zc
                    if not x_min - width < xc < x_max + width:
                        continue
                    for u in offsets:
                        x = round(xc + u, 6)
                        (l1, h1), (l2, h2) = inside(x, t1, p1, a), inside(x, t2, p2, b)
                        z0, z1 = max(l1, l2, z_lo) - zw / slope, min(h1, h2, z_hi) + zw / slope
                        best, cur = None, None        # the longest stretch of layers where the weaving line stays in the bay
                        for i in range(int(np.searchsorted(zs, z0)), int(np.searchsorted(zs, z1, side="right"))):
                            if not rib_from <= i < rib_to:
                                continue
                            w = x + wave(zs[i])
                            if 0 <= (w - t1 * zs[i]) / p1 - a <= 1 and 0 <= (w - t2 * zs[i]) / p2 - b <= 1:
                                cur = [cur[0], i + 1] if cur and cur[1] == i else [i, i + 1]
                                if best is None or cur[1] - cur[0] > best[1] - best[0]:
                                    best = list(cur)
                        if best and zs[best[1] - 1] - zs[best[0]] > 1.0:
                            runs.append((x, best[0], best[1]))
        else:                                         # no bays, only strips between parallel ribs: straight along the span
            for k in range(math.floor(x_min / width) - 1, math.ceil(x_max / width) + 1):
                runs += [(round(k * width + width / 2 + u, 6), rib_from, rib_to) for u in offsets]
        runs.sort()
        joined_ = []
        for x, i0, i1 in runs:
            if joined_ and joined_[-1][0] == x and zs[i0] - zs[joined_[-1][2] - 1] <= zw + 1.5 * float(dz.max()):
                joined_[-1][2] = max(joined_[-1][2], i1)
            else:
                joined_.append([x, i0, i1])
        for x, i0, i1 in joined_:
            if i1 - i0 > 1 and rib(lambda z, x=x: x + wave(z), lambda z: None, i0, i1, stringer_h):
                stringer_ids.add(ids_[0])
        note.append(f"{len(stringer_ids)} stringer lengths, {stringer_h:g} mm high on each skin, " + ("in line with the rib crossings, " if crossing and on_crossings else "between the rib crossings, " if crossing else "")
                    + (("centred on each diamond between ribs" if crossing and on_crossings else "centred in each bay") if stringers == 1 else
                       f"{stringers} {'across each diamond between ribs' if crossing and on_crossings else 'in each bay'}, {every:.1f} mm apart") + f"{zig_note}. Where one meets a rib, the skin has a short opening like the one at each rib crossing.")

    if split:                                         # carry the walls and floor where the wing splits
        i_from = int(np.searchsorted(zs, zs[split] - 11))
        for g0, g1 in gaps:
            for x in [g0 - lw / 2, g1 + lw / 2] + list(np.arange(g0 + 6, g1 - 4, 6)):
                rib(lambda z: x, lambda z: None, i_from, split)

    # close the top: many slits side by side, so the line itself fills the last layers under each upward face.
    # The first layer runs straight from skin to skin, the shortest bridge. The rest turn 90 degrees each time.
    caps, count = {}, int(float(cfg["top_layers"]))
    pitch, before = 2 * lw - 0.04 + slit, []

    def rib_box(r):
        return box(r[1] - hs, r[2] - (r[3] if r[0] < 0 else 0), r[1] + hs, r[2] + (r[3] if r[0] > 0 else 0))

    def comb(i, face, block, lean_, half):
        """Parallel slits across a face. Each opens through the skin at one end and stops short of everything else."""
        f_, r_, b_, o_ = [affinity.rotate(g, lean_, origin=(0, 0)) for g in (face, room[i], block, F[i])]
        for g in (f_, r_, b_, o_):
            shapely.prepare(g)
        found, (x0, _, x1, _) = [], f_.bounds
        for j in range(math.ceil((x0 + 0.1) / pitch - half), int((x1 - 0.1) / pitch - half) + 1):
            x = (j + half) * pitch
            spans = column(o_, x)
            edge = [q for c in spans for q in c]
            for y0, y1 in column(f_, x):
                free0, free1 = min(abs(y0 - q) for q in edge) < 0.05, min(abs(y1 - q) for q in edge) < 0.05
                ins = [[q for q in column(r_, w) if q[1] > y0 and q[0] < y1] for w in (x - hs, x + hs)]
                if not all(ins):
                    continue
                lo_, hi_ = max([y0] + [q[0][0] for q in ins]), min([y1] + [q[-1][1] for q in ins])
                every = column(b_, x)
                walls = [a for a in every if a[1] > y0 and a[0] < y1]
                # A part of the face with no skin of its own, such as behind a tube: come in from the skin beyond it
                skin0, skin1 = next(((a, c) for a, c in spans if a - 0.05 <= y0 and y1 <= c + 0.05), (y0, y1))
                reach0 = not free0 and y0 - skin0 <= MAX_BRIDGE and not any(a[1] > skin0 and a[0] < y0 for a in every)
                reach1 = not free1 and skin1 - y1 <= MAX_BRIDGE and not any(a[1] > y1 and a[0] < skin1 for a in every)
                if walls or not (free0 or free1):
                    if reach0 and (walls or not reach1 or y0 - skin0 <= skin1 - y1):
                        y0, free0 = skin0, True
                    if reach1 and (walls or not free0):
                        y1, free1 = skin1, True
                ends = []
                if walls:                             # up to the hole from one side, and down to it from the other
                    ends = [(y0 - 1, min(walls[0][0], hi_))] * free0 + [(max(walls[-1][1], lo_), y1 + 1)] * free1
                elif free0 and (j % 2 or not free1):  # skin to skin, from alternate sides
                    ends = [(y0 - 1, hi_)]
                elif free1:
                    ends = [(lo_, y1 + 1)]
                for a, c in ends:
                    if c - a > 1.25:
                        ids_[0] += 1
                        found.append((ids_[0], affinity.rotate(box(x - hs, a, x + hs, c), -lean_, origin=(0, 0))))
        return found

    def bare(face, block, new):
        """The part of a face that these slits leave open."""
        g = face.difference(unary_union([block] + [q.buffer(pitch / 2 + 0.05, join_style=2) for _, q in new]))
        return g.buffer(-0.4, join_style=2).buffer(0.4, join_style=2)

    def comb_all(i, face, block, turned, half, least):
        """Diagonal slits. Strips that no diagonal reaches, such as beside a pocket, get straight ones first."""
        new = comb(i, face, block, turned, half)
        missed = parts(bare(face, block, new), least)
        if missed:
            zone = unary_union([box(q.bounds[0] - 0.3, -1e4, q.bounds[2] + 0.3, 1e4) for q in missed])
            new = comb(i, face.intersection(zone), block, 0, half)
            rest = unary_union(parts(face.difference(zone), 2.0))
            if not rest.is_empty:
                new += comb(i, rest, unary_union([block] + [q.buffer(gap) for _, q in new]), turned, half)
        return new

    for i in range(n if count > 0 else 0):
        over = [F[j] if j < n else Polygon() for j in range(i + 1, i + 1 + count)]
        faces = []
        if not all(o.covers(F[i]) for o in over):
            up_ = unary_union([F[i].difference(o) for o in over]).buffer(-1, join_style=2).buffer(1.01, join_style=2)
            faces = parts(up_.intersection(F[i]), 40.0)   # smaller ones are the ends of slots
        if split and i >= split:                      # but a separate piece, such as a small tab, is closed at any size
            for p in parts(untied[i], 1.0):
                ends_ = any(j >= n or p.intersection(untied[j]).area < p.area / 2 for j in range(i + 1, i + 1 + count))
                if ends_ and not any(p.intersection(f).area > p.area / 2 for f in faces):
                    faces.append(p)
        if not faces:
            before = []
            continue
        whole_ = F[i].buffer(-gap).buffer(gap + 0.01, join_style=2)
        now, combs, keep_ = [], [], list(ribs[i])
        for face in faces:
            run = max((r + 1 for g, r in before if g.intersection(face).area > 5), default=0)
            now.append((face, run))
            # reach 1 mm further, so walls that go on above the edge of the fill stand on it
            face = unary_union([face, face.buffer(1.0, join_style=2).intersection(whole_)]).intersection(F[i])
            keep_ = [r for r in keep_ if not face.intersects(rib_box(r))]
            block = unary_union([near_up[i]] + [rib_box(r).buffer(gap) for r in keep_] + [q.buffer(gap) for _, q in combs] + [p.buffer(gap) for p in starts[i]])
            turned, half = 45 if run % 2 else -45, 0.5 * (run % 2)
            if run == 0:
                new = comb(i, face, block, 0, half)
            else:
                new = comb_all(i, face, block, turned, half, 8.0)
                if bare(face, block, new).area > 5:   # around tubes and pockets another pattern may leave less open
                    new = min([new, comb_all(i, face, block, -turned, half, 8.0), comb(i, face, block, 0, half)],
                              key=lambda c: bare(face, block, c).area)
            combs += new
        before = now
        if combs:
            caps[i], ribs[i] = combs, keep_

    if caps:
        note.append(f"Closed the top in {len(caps)} layers, from {zs[min(caps)]:.1f} mm to {zs[max(caps)]:.1f} mm. The first of them bridges from skin to skin, so check it in the preview.")
    # The slicer starts each layer at the point nearest to where the last one ended. A start caught on a rib rides along
    # with it, and hops half way round the loop where two ribs meet, which prints as a gap one layer high. So fill the last
    # solid layer with the line itself, all but a patch at one edge: the slicer's own fill, and so the start, ends there.
    island = None
    if 0 < last_solid < n - 1 and last_solid not in caps:
        i = last_solid
        if patch is not None:
            face = unary_union(parts(F[i].difference(patch), 2.0))
            keep_ = [r for r in ribs[i] if not face.intersects(rib_box(r))]
            cut = box(at - hs, patch.bounds[1] - 1, at + hs, patch.bounds[3] + 1)
            block = unary_union([near_up[i], cut.buffer(gap)] + [rib_box(r).buffer(gap) for r in keep_])
            solid = base[i]

            def spots(cut):                           # what the slicer would still fill, outside the patch
                g = solid.difference(unary_union([q for _, q in cut])).buffer(-lw, join_style=2).difference(patch.buffer(0.6))
                return parts(g.buffer(-0.03).buffer(0.03), 0.02)

            def left(cut):
                return sum(q.area for q in spots(cut))
            combs = min((comb_all(i, face, block, a, h, m) for a in (45, -45, 30, -30, 0) for h in (0, 0.5) for m in (8.0, 1.0)), key=left)
            if combs:
                ids_[0] += 1                          # cut the patch loose, so the slicer finishes the rest before it
                island = (ids_[0], cut)
                caps[i], ribs[i] = combs + [island], keep_
    comb_ids = {k for c in caps.values() for k, _ in c}

    # cut, then check that the nozzle can really follow each layer in one line
    out, dropped, bad, specks = [], [], [], []

    def one_line(g):
        e = [p for p in parts(g.buffer(-lw / 2 - 0.005, join_style=2), 1e-3)]
        return len(e) == 1 and not e[0].interiors

    limit = {}
    for i in range(n):
        todo = []
        for k, x, y, d in ribs[i]:
            if k in limit:
                limit[k] += dz[i]
                if limit[k] >= d:
                    del limit[k]
                else:
                    d = limit[k]
            todo.append((k, box(x - hs, y - 1, x + hs, y + d) if k > 0 else box(x - hs, y - d, x + hs, y + 1)))
        todo += [t for t in caps.get(i, []) if t is not island]
        whole = base[i]
        e = sorted(parts(whole.buffer(-lw / 2 - 0.005, join_style=2)), key=lambda p: -p.area)
        if len(e) > 1 and sum(p.area for p in e[1:]) < 1.5:       # specks too small to print
            whole = whole.intersection(e[0].buffer(lw / 2 + 0.01, join_style=2))
            specks.append(i)
        g = whole.difference(unary_union([q for _, q in todo])) if todo else whole
        used = todo
        if not one_line(g):
            g, used = whole, []                        # keep what fits: add ribs back one at a time
            for k, q in todo:
                h = g.difference(q)
                if one_line(h):
                    g = h
                    used.append((k, q))
                else:
                    dropped.append(k)
                    limit[k] = 0.0
            if not one_line(g):
                bad.append(i)
        if i in caps:
            own = {k for k, _ in caps[i]}
            caps[i] = [q for k, q in used if k in own]
            used = [t for t in used if t[0] not in own]
        for k, q in used:
            slits.setdefault(("stringer" if abs(k) in stringer_ids else "rib", k), []).append((i, (q.bounds[0] + q.bounds[2]) / 2, q.bounds[1], q.bounds[3]))
        if island and i == last_solid:                 # an ordinary solid layer to the slicer, so two pieces are fine
            caps[i].append(island[1])
            out.append(unary_union(parts(g.difference(island[1]), 0.5)))
            continue
        out.append(max(parts(g), key=lambda p: p.area) if parts(g) else g)
    if bad:
        zb = zs[bad]
        err = NoLine(f"{len(bad)} layers cannot be drawn as one line, from {zb.min():.1f} mm to {zb.max():.1f} mm. "
                     "A wall there is probably thinner than two printed lines.")
        err.turn = ang
        raise err
    if island:                                        # follow the start again, now on the finished layers
        caught = {i for i, points in follow(out, seeds) if any(min((p.distance(q) for q in starts[i]), default=9) > 0.5 for p in points)}
        if caught:
            note.append(f"The start of the layer moves onto a rib or a closing layer in {len(caught)} layers, first at {zs[min(caught)]:.1f} mm. Look for a one-layer gap around the wing there.")
        else:
            note.append(f"Every layer starts at the wing's edge, clear of the ribs, if the slicer prints {last_solid + 1} bottom layers.")
    if specks:
        note.append(f"Specks too small to print were trimmed in {len(specks)} layers, near " + ", ".join(sorted({f"{zs[i]:.0f}" for i in specks}, key=float)[:8]) + " mm.")
    dropped = [k for k in dropped if k not in comb_ids]
    if dropped:
        note.append(f"{len(set(dropped))} ribs have a small gap where they would have broken the line.")
    air, prev = [], None
    for i, g in enumerate(out):
        line = g.buffer(-lw / 2, join_style=2).boundary
        if prev is not None and i not in caps:       # closing layers bridge on purpose
            loose = line.difference(prev.buffer(lw))
            m = max((q.length for q in getattr(loose, "geoms", [loose])), default=0)
            if m > 3:
                air.append((round(m, 1), round(float(zs[i]), 1)))
        prev = line
    if air:
        note.append("Walls that start over air (length mm, height mm): " + ", ".join(f"{m} at {z}" for m, z in sorted(air, reverse=True)[:8]))
    if rec is not None:
        rec.clear()
        rec.update(turn=ang, dz=dz, slits=slits, layers=out, split=split, section=S,
                   fills=[t if t.is_empty else affinity.rotate(t, -ang, origin=(0, 0)) for t in thin], combs=caps, seats=[u.difference(v) for u, v in zip(U, U0)], sides=[q + [affinity.rotate(t, -ang, origin=(0, 0))] if not t.is_empty else q for q, t in zip(side, slot)],
                   loose=last_solid if island else None, ties=[a.difference(b) if a is not b else Polygon() for a, b in zip(S, untied)])
    note.append("Settings used: " + ", ".join(f"{k} {cfg[k]:g}" if isinstance(cfg[k], (int, float)) and not isinstance(cfg[k], bool) else f"{k} {cfg[k]}"
                                              for k in DEFAULTS if k != "enabled") + ".")
    note.insert(0, f"{n} layers, {len([t for t in tracks if len(t['at']) > 15])} holes or pockets followed, one line per layer.")
    return [affinity.rotate(g, ang, origin=(0, 0)) for g in out], note


# ------------------------------------------------------------------ OrcaSlicer
try:
    import orca
except ImportError:
    orca = None

if orca is not None:
    def _on(v):
        return str(v).strip().lower() in ("1", "true", "yes", "on")

    def _num(v, default):
        try:
            return float(v)
        except (TypeError, ValueError):
            return default

    def _mesh(po):
        M0 = np.asarray(po.trafo(), float)
        VV, TT, n = [], [], 0
        for vol in po.model_object().volumes():
            if not vol.is_model_part():
                continue
            m = vol.mesh()
            v, t = np.asarray(m.vertices(), float), np.asarray(m.triangles(), np.int64)
            M = M0 @ np.asarray(vol.matrix(), float)
            VV.append(v @ M[:3, :3].T + M[:3, 3])
            TT.append(t + n)
            n += len(v)
        if len(VV) != 1:
            raise Refuse(f"Expected one solid wing, found {len(VV)} parts. Merge them first.")
        V = np.concatenate(VV)
        V[:, 2] -= V[:, 2].min()
        return V, np.concatenate(TT)

    class VaseWing(orca.slicing.SlicingPipelineCapabilityBase):
        notes = []

        def get_name(self):
            return "Vase Wing"

        def get_default_config(self):
            return dict(DEFAULTS)

        def execute(self, ctx):
            if ctx.step == orca.slicing.Step.psGCodePostProcess and self.notes:
                with open(ctx.gcode_path, "a", encoding="utf-8") as g:
                    g.write("".join(f"; Vase Wing: {m}\n" for m in self.notes))
                return orca.ExecutionResult.success()
            if ctx.step != orca.slicing.Step.posSlice or ctx.object is None:
                return orca.ExecutionResult.success()
            self.notes = []
            try:
                cfg = {**DEFAULTS, **json.loads(self.get_config() or "{}")}
            except (TypeError, ValueError):
                cfg = dict(DEFAULTS)
            if not _on(cfg["enabled"]):
                return orca.ExecutionResult.success("Vase Wing: disabled")
            for k in ("bridge_islands", "lightening_holes", "stagger_crossings", "one_sided_ribs", "stringer_zigzag"):
                cfg[k] = _on(cfg[k])
            try:
                if not _on(ctx.config_value("spiral_mode")):
                    raise Refuse("Turn on spiral vase, or remove Vase Wing from this process.")
                msg = self.run(ctx, cfg)
            except Refuse as e:
                return orca.ExecutionResult.failure(orca.PluginResult.FatalError, f"Vase Wing: {e}")
            self.notes = msg
            return orca.ExecutionResult.success("Vase Wing: " + " | ".join(msg))

        def run(self, ctx, cfg):
            po = ctx.object
            V, T = _mesh(po)
            layers = list(po.layers())
            zs = [float(l.slice_z) for l in layers]
            nozzle = _num(str(ctx.config_value("nozzle_diameter")).strip("[]").split(",")[0], 0.4)
            raw = str(po.config_value("outer_wall_line_width") or ctx.config_value("outer_wall_line_width") or "")
            lw = nozzle * _num(raw[:-1], 0) / 100 if raw.endswith("%") else _num(raw, 0)
            lw = lw or nozzle * 1.125
            S = slice_mesh(V, T, zs)
            foot = _num(po.config_value("elefant_foot_compensation"), 0.0)
            if foot > 0 and S:
                S[0] = S[0].buffer(-foot, join_style=2)
            if _num(cfg["bottom_layers"], 3) > 0:       # follow the slicer's own setting
                cfg["bottom_layers"] = _num(po.config_value("bottom_shell_layers") or ctx.config_value("bottom_shell_layers"),
                                            _num(cfg["bottom_layers"], 3))
            shapes, msg = plan(S, zs, lw, cfg)
            # Orca slices in its own centred frame: match the footprints
            x0, y0, x1, y1 = po.bounding_box()
            lo, hi = V[:, :2].min(0), V[:, :2].max(0)
            k = np.array([(x1 - x0) / (hi[0] - lo[0]), (y1 - y0) / (hi[1] - lo[1])])
            if np.any(np.abs(k * orca.slicing.unscale(1) - 1) > 0.05):
                raise Refuse("Could not match the wing's position to the slicer's.")
            off = np.array([x0, y0]) - lo * k

            def ring(r):
                return np.rint(np.asarray(r.coords)[:-1, :2] * k + off).astype(np.int64)

            for layer, g in zip(layers, shapes):
                regions = [r for r in layer.regions() if len(r.slices.surfaces)]
                if not regions:
                    continue
                kind = regions[0].slices.surfaces[0].surface_type
                regions[0].slices.set([orca.host.ExPolygon(ring(shapely.geometry.polygon.orient(p).exterior), []) for p in parts(g)], kind)
                layer.make_slices()
            return msg

    @orca.plugin
    class VaseWingPlugin(orca.base):
        def register_capabilities(self):
            orca.register_capability(VaseWing)
