// End-to-end test of the web app's engine in Node: load, plan, cut with manifold, check, write a 3MF.
// npm install (in web/test), then: node web/test/e2e.mjs <wing.stl|3mf> [out.3mf]
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, basename } from "node:path";
import Module from "manifold-3d";
import { initSync, Session } from "../pkg/vase_wing_engine.js";
import { cutWithManifold } from "../cut.js";
import { DEFAULTS, PRESETS, toOptions, toPluginJson, toCommand, fromText } from "../settings.js";

const here = dirname(fileURLToPath(import.meta.url));
initSync({ module: readFileSync(join(here, "../pkg/vase_wing_engine_bg.wasm")) });
const wasm = await Module();
wasm.setup();

let failed = 0;
const check = (ok, what) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}`); if (!ok) failed++; };

// settings round trips: every preset through the OrcaSlicer JSON and the converter command
for (const [name, p] of Object.entries(PRESETS)) {
  const s = { ...DEFAULTS, ...p };
  const viaJson = fromText(toPluginJson(s)).settings;
  const viaCmd = fromText(toCommand(s, "wing.stl")).settings;
  const same = (a) => JSON.stringify(toOptions({ ...a, layer_height: s.layer_height, line_width: s.line_width }).cfg) === JSON.stringify(toOptions(s).cfg);
  check(same(viaJson), `${name}: OrcaSlicer JSON round trip`);
  check(same(viaCmd), `${name}: converter command round trip`);
}
const single = fromText("uv run vase_convert.py convert w.stl --rib-angle 30 --rib-spacing 40 --up=-x --slit 0.02").settings;
check(single.pattern === "single" && single.rib_angle_1 === 30 && single.rib_spacing_1 === 40 && single.up === "-x" && single.slit_width === 0.02, "single-set command parses");

const file = process.argv[2];
if (file) {
  const t0 = Date.now();
  const s = new Session(readFileSync(file), basename(file));
  const res = JSON.parse(s.plan(JSON.stringify(toOptions(DEFAULTS))));
  console.log(`plan: ${((Date.now() - t0) / 1000).toFixed(1)} s`, res.ok ? res.summary : res);
  check(res.ok, "plan");
  if (res.ok) {
    const t1 = Date.now();
    const { positions, triangles } = cutWithManifold(s, wasm, (t) => console.log("  " + t));
    console.log(`cut: ${((Date.now() - t1) / 1000).toFixed(1)} s, ${triangles.length / 3} triangles`);
    const t2 = Date.now();
    const out = JSON.parse(s.finish(positions, triangles, "3mf", "wing_vase", false, 1.24));
    console.log(`check: ${((Date.now() - t2) / 1000).toFixed(1)} s`, JSON.stringify({ ...out, notes: undefined }));
    for (const n of out.notes || []) console.log("  - " + n.slice(0, 160));
    check(out.ok && out.layers_not_one_line === 0, "finished solid: every layer one line");
    const bytes = s.output();
    check(bytes.length > 1000 && bytes[0] === 0x50 && bytes[1] === 0x4b, "3MF written");
    if (process.argv[3]) writeFileSync(process.argv[3], bytes);
  }
}
process.exit(failed ? 1 : 0);
