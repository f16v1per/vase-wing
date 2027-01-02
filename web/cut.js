// Subtract the planned cuts from the wing with manifold, as vase_convert.py's build() does with manifold3d.
// Shared by the web worker and the Node test.

/** session: an engine Session that has planned. wasm: an initialised manifold module. */
export function cutWithManifold(session, wasm, progress = () => {}) {
  const { Manifold, CrossSection } = wasm;
  const Mesh64 = wasm.Mesh64;
  const made = [];
  const keep = (m) => (made.push(m), m);
  try {
    progress("Building the cuts…");
    const pos = Array.from(session.base_positions(), (x) => Math.round(x * 1e4) / 1e4);
    const tris = session.base_triangles();
    const list = JSON.parse(session.cut_list());
    // put every corner on a 0.1 micron grid, so corners of different cuts either meet exactly or stay clear of each
    // other: corners a few millionths apart come out as vertices that readers weld together, tearing the mesh
    const snap = (x) => Math.round(x * 1e4) / 1e4;
    for (const s of [...list.add, ...list.slabs]) { s.z0 = snap(s.z0); s.z1 = snap(s.z1); s.polys = s.polys.map((p) => p.map((r) => r.map((q) => q.map(snap)))); }
    for (const r of list.ribbons) r.v = r.v.map(snap);
    const meshOf = (v, t) => {
      const opts = { numProp: 3, vertProperties: Mesh64 ? Float64Array.from(v) : Float32Array.from(v), triVerts: Uint32Array.from(t) };
      const m = Mesh64 ? new Mesh64(opts) : new wasm.Mesh(opts);
      return keep(new Manifold(m.merge ? m.merge() || m : m));
    };
    const slab = (s) => {
      const cs = new CrossSection(s.polys.flat(1));
      const m = keep(cs.extrude(s.z1 - s.z0));
      cs.delete();
      return keep(m.translate([0, 0, s.z0]));
    };
    let solid = meshOf(pos, tris);
    if (list.add.length) {
      progress(`Adding ${list.add.length} ties and fills…`);
      solid = keep(Manifold.union([solid, ...list.add.map(slab)]));
    }
    const cuts = [...list.ribbons.map((r) => meshOf(r.v, r.t)), ...list.slabs.map(slab)];
    progress(`Cutting ${cuts.length} slits, seams and closing layers…`);
    solid = keep(Manifold.difference([solid, ...cuts]));
    // collapse slivers a hundredth of a micron across. Keep the tolerance tiny: moving a vertex even a micron below
    // the bed lifts every layer by that much, and a layer that sits on a flat step in the wing then falls the other
    // side of it. Vertices a micron apart are welded later, in the engine's finish
    solid = keep(solid.simplify(1e-5));
    const m = solid.getMesh64 ? solid.getMesh64() : solid.getMesh();
    const np = m.numProp, nv = m.vertProperties.length / np;
    const positions = new Float64Array(nv * 3);
    for (let i = 0; i < nv; i++) for (let k = 0; k < 3; k++) positions[3 * i + k] = m.vertProperties[np * i + k];
    return { positions, triangles: Uint32Array.from(m.triVerts) };
  } finally {
    for (const o of made) try { o.delete(); } catch { /* already freed */ }
  }
}
