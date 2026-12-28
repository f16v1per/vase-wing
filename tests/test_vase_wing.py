# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy>=2.0", "shapely>=2.0", "trimesh>=4.0", "manifold3d>=3.0", "scipy", "matplotlib"]
# ///
"""Converts a small generated wing and checks the result. Run: uv run tests/test_vase_wing.py"""
import json
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np
import trimesh
from shapely.geometry import Point, Polygon

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
import vase_convert as vc  # noqa: E402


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


def test_refuses_lying_down(tmp):
    src, out = tmp / "wing.stl", tmp / "flat.3mf"
    wing(100).export(src)
    code, res = run("convert", src, "-o", out, "--up", "x")
    assert code == 2 and not res["ok"] and not out.exists(), res


def test_thin_triangles_keep_mesh_closed(tmp):
    """A closed mesh with an almost flat triangle must load. Such triangles were once dropped, which opened the mesh."""
    m = trimesh.creation.box((50, 50, 50))
    a, b, c = m.faces[0]
    # split the longest edge of the first face, then nudge the new corner by almost nothing
    e = max([(a, b), (b, c), (c, a)], key=lambda q: np.linalg.norm(m.vertices[q[0]] - m.vertices[q[1]]))
    mid, k = (m.vertices[e[0]] + m.vertices[e[1]]) / 2, len(m.vertices)
    rest = next(v for v in (a, b, c) if v not in e)
    faces = m.faces.tolist()[1:] + [[e[0], k, rest], [k, e[1], rest], [e[0], e[1], k]]
    t = trimesh.Trimesh(np.vstack([m.vertices, mid + 1e-4 * (m.vertices[rest] - mid) / 35]), faces, process=False)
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
