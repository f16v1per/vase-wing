// Runs the Rust engine (WebAssembly) and manifold's boolean cut off the page's main thread.
import init, { Session, version } from "./pkg/vase_wing_engine.js";
import { cutWithManifold } from "./cut.js";

const MANIFOLD_URL = "https://cdn.jsdelivr.net/npm/manifold-3d@4.0.0/manifold.js";

let session = null;
let manifold = null;
const ready = init();

async function getManifold() {
  if (!manifold) {
    const { default: Module } = await import(MANIFOLD_URL);
    manifold = await Module();
    manifold.setup();
  }
  return manifold;
}

const progress = (id, text) => postMessage({ id, type: "progress", text });

onmessage = async (e) => {
  const { id, type } = e.data;
  try {
    await ready;
    if (type === "load") {
      session?.free();
      session = null;
      try {
        session = new Session(new Uint8Array(e.data.data), e.data.name);
      } catch (err) {
        postMessage({ id, type: "done", res: JSON.parse(String(err)) });
        return;
      }
      progress(id, "Looking at the part…");
      postMessage({ id, type: "done", res: JSON.parse(session.inspect()), version: version() });
    } else if (type === "sketch") {
      // quick outline of the ribs for the live preview, in milliseconds
      const seg = session ? session.sketch(JSON.stringify(e.data.options), e.data.every) : new Float32Array(0);
      postMessage({ id, type: "done", seg }, [seg.buffer]);
    } else if (type === "relief") {
      // the skins as terrain, for the Relief tab
      const grid = session ? session.relief(JSON.stringify(e.data.options), e.data.cell) : new Float32Array(0);
      postMessage({ id, type: "done", grid }, [grid.buffer]);
    } else if (type === "plan") {
      const t0 = performance.now();
      const res = JSON.parse(session.plan(JSON.stringify(e.data.options)));
      res.seconds = (performance.now() - t0) / 1000;
      const mesh = session.stood_mesh();
      const out = { id, type: "done", res, mesh };
      const transfer = [mesh.buffer];
      if (res.ok) {
        out.paths = session.path_positions();
        out.loops = session.path_loops();
        out.side = JSON.parse(session.side_view_info());
        out.sideValues = session.side_view_values();
        transfer.push(out.paths.buffer, out.loops.buffer, out.sideValues.buffer);
      }
      postMessage(out, transfer);
    } else if (type === "export") {
      const t0 = performance.now();
      progress(id, "Loading the boolean engine…");
      const { positions, triangles } = cutWithManifold(session, await getManifold(), (t) => progress(id, t));
      progress(id, "Checking every layer of the finished solid…");
      const o = e.data;
      const res = JSON.parse(session.finish(positions, triangles, o.format, o.name, o.original_coords, o.density));
      res.seconds = (performance.now() - t0) / 1000;
      const file = res.ok ? session.output() : null;
      const paths = session.result_path_positions();
      const loops = session.result_path_loops();
      const transfer = [paths.buffer, loops.buffer];
      if (file) transfer.push(file.buffer);
      postMessage({ id, type: "done", res, file, paths, loops }, transfer);
    }
  } catch (err) {
    postMessage({ id, type: "done", res: { ok: false, reason: `Internal error: ${err?.message || err}`, try: "Report this. The part was not converted." } });
  }
};
