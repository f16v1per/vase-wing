import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/addons/lines/LineSegmentsGeometry.js";
import { LineMaterial } from "three/addons/lines/LineMaterial.js";
import { createRelief } from "./relief.js";
import { GROUPS, DEFAULTS, PRESETS, toOptions, toCommand, toPluginJson, fromText } from "./settings.js";

const $ = (id) => document.getElementById(id);
const STORE = "vase-wing-settings";

// ------------------------------------------------------------------ state
let settings = { ...DEFAULTS, ...JSON.parse(localStorage.getItem(STORE) || "{}") };
let fileName = null;
let loaded = false;
let planned = null; // last plan reply
let view = "3d";

// ------------------------------------------------------------------ worker
// one worker plans and exports; a second, with its own copy of the wing, only sketches, so a sketch never waits
// behind a plan
let nextId = 1;
const waiting = new Map();
function makeWorker(quiet) {
  const w = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  w.onmessage = (e) => {
    const m = e.data;
    const done = waiting.get(m.id);
    if (!done) return;
    if (m.type === "progress") return quiet || status(m.text, "busy");
    waiting.delete(m.id);
    done(m);
  };
  return w;
}
const worker = makeWorker(false);
const sketcher = makeWorker(true);
function call(msg, transfer = [], to = worker) {
  return new Promise((resolve) => {
    const id = nextId++;
    waiting.set(id, resolve);
    to.postMessage({ ...msg, id }, transfer);
  });
}

// Sketches are quick, but still run one at a time, and only the latest change is sketched next.
let sketching = false;
let sketchAgain = false;
let sketchReady = false;
async function sketch() {
  if (!sketchReady) return;
  if (sketching) { sketchAgain = true; return; }
  sketching = true;
  sketchAgain = false;
  const reply = await call({ type: "sketch", options: toOptions(settings), every: Number($("every").value) || 1 }, [], sketcher);
  sketching = false;
  if (sketchAgain) return sketch();
  setSketch(reply.seg);
  reliefDirty = true;
  if (view === "relief") fetchRelief();
}

// The Relief tab's grid comes from the sketching worker too, but only while that tab is open.
let reliefDirty = true;
let reliefBusy = false;
async function fetchRelief() {
  if (!sketchReady || reliefBusy || !reliefDirty) return;
  reliefBusy = true;
  reliefDirty = false;
  const reply = await call({ type: "relief", options: toOptions(settings), cell: 0.5 }, [], sketcher);
  reliefBusy = false;
  const info = relief.setGrid(reply.grid);
  if (info) $("relieftop").textContent = `${info.thickest.toFixed(0)} mm`;
  if (reliefDirty && view === "relief") fetchRelief();
}

// Plans run one at a time. A change while one runs waits, and only the latest waiting change is planned.
let planning = false;
let planAgain = false;
let exporting = false;
async function plan() {
  if (!loaded) return;
  if (planning || exporting) {
    planAgain = true;
    return;
  }
  planning = true;
  planAgain = false;
  $("export").disabled = true;
  status("Planning and checking every layer…", "busy");
  const reply = await call({ type: "plan", options: toOptions(settings) });
  planning = false;
  if (planAgain) return plan();
  stale = false;
  showPlan(reply);
}

// ------------------------------------------------------------------ settings form
function renderSettings() {
  const form = $("settings");
  form.innerHTML = "";
  for (const g of GROUPS) {
    const d = document.createElement("details");
    d.className = "group";
    d.open = !!g.open;
    d.innerHTML = `<summary>${g.title}</summary>`;
    for (const it of g.items) d.appendChild(settingRow(it));
    form.appendChild(d);
  }
  refreshVisibility();
}

function settingRow(it) {
  const row = document.createElement("div");
  row.className = "setting";
  row.dataset.key = it.key;
  const id = "s_" + it.key;
  const unit = it.unit ? `<span>${it.unit}</span>` : "";
  let control = "";
  if (it.type === "bool") {
    control = `<label class="switch"><input id="${id}" type="checkbox"><span></span></label>`;
  } else if (it.type === "select") {
    control = `<select id="${id}">${it.options.map(([v, l]) => `<option value="${v}">${l}</option>`).join("")}</select>`;
  } else {
    control = `<span class="val"><input id="${id}" type="number" min="${it.min ?? ""}" max="${it.max ?? ""}" step="${it.step}">${unit}</span>`;
  }
  row.innerHTML = `<div class="top"><label for="${id}">${it.label}</label>${control}</div>` +
    (it.type === "range" ? `<input type="range" min="${it.min}" max="${it.max}" step="${it.step}" aria-label="${it.label}">` : "") +
    (it.help ? `<p class="help">${it.help}</p>` : "");
  const input = row.querySelector("#" + id);
  const slider = row.querySelector('input[type="range"]');
  const set = (v) => {
    if (it.type === "bool") input.checked = !!v;
    else input.value = v;
    if (slider) slider.value = v;
    row.classList.toggle("changed", v !== it.def);
  };
  set(settings[it.key]);
  const commit = (v) => {
    if (it.type === "range" || it.type === "number") {
      v = Number(v);
      if (!Number.isFinite(v)) return set(settings[it.key]);
    }
    settings[it.key] = v;
    set(v);
    $("preset").value = "";
    changed();
  };
  if (it.type === "bool") input.addEventListener("change", () => commit(input.checked));
  else if (it.type === "select") input.addEventListener("change", () => commit(input.value));
  else input.addEventListener("change", () => commit(input.value));
  if (slider) {
    slider.addEventListener("input", () => { input.value = slider.value; });
    slider.addEventListener("change", () => commit(slider.value));
  }
  row._set = set;
  return row;
}

function refreshVisibility() {
  for (const g of GROUPS) for (const it of g.items) {
    const row = document.querySelector(`.setting[data-key="${it.key}"]`);
    if (row) row.hidden = it.when ? !it.when(settings) : false;
  }
}

function applySettings(s) {
  settings = { ...DEFAULTS, ...s };
  for (const row of document.querySelectorAll(".setting")) row._set(settings[row.dataset.key]);
  changed();
}

let debounce = null;
function changed() {
  localStorage.setItem(STORE, JSON.stringify(settings));
  stale = true;
  sketch();
  $("export").disabled = true;
  showWhich();
  refreshVisibility();
  updateCommand();
  clearTimeout(debounce);
  debounce = setTimeout(plan, 250);
}

function renderPresets() {
  const sel = $("preset");
  sel.innerHTML = `<option value="">Custom</option>` + Object.keys(PRESETS).map((k) => `<option>${k}</option>`).join("");
  sel.addEventListener("change", () => {
    if (!sel.value) return;
    const keep = { layer_height: settings.layer_height, line_width: settings.line_width, up: settings.up, density: settings.density, format: settings.format };
    const name = sel.value;
    applySettings({ ...keep, ...PRESETS[name] });
    sel.value = name;
  });
}

function updateCommand() {}

// ------------------------------------------------------------------ copying and pasting configurations
async function copy(text, button) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const t = document.createElement("textarea"); // clipboard API blocked: fall back to a selection
    t.value = text;
    document.body.appendChild(t);
    t.select();
    document.execCommand("copy");
    t.remove();
  }
  const was = button.textContent;
  button.textContent = "Copied";
  button.classList.add("done");
  setTimeout(() => { button.textContent = was; button.classList.remove("done"); }, 1400);
}
$("copyorca").addEventListener("click", (e) => copy(toPluginJson(settings), e.currentTarget));
$("copycmd").addEventListener("click", (e) => {
  const out = (fileName || "wing.stl").replace(/\.[^.]+$/, "") + "_vase." + settings.format;
  copy(`${toCommand(settings, fileName || "wing.stl")} -o "${out}"`, e.currentTarget);
});
$("pastebtn").addEventListener("click", async () => {
  $("pastebox").hidden = false;
  $("pastemsg").textContent = "";
  try {
    const t = await navigator.clipboard.readText();
    if (t && /^\s*\{|--|vase_convert/.test(t)) $("pastetext").value = t;
  } catch { /* reading the clipboard needs permission: paste by hand */ }
  $("pastetext").focus();
});
$("pastecancel").addEventListener("click", () => { $("pastebox").hidden = true; });
$("pasteapply").addEventListener("click", () => {
  const msg = $("pastemsg");
  try {
    const r = fromText($("pastetext").value);
    // a plugin configuration has no printer or part settings: keep the page's own
    const keep = r.kind.startsWith("Orca")
      ? { layer_height: settings.layer_height, line_width: settings.line_width, up: settings.up, density: settings.density, format: settings.format, original_coords: settings.original_coords }
      : { density: settings.density };
    applySettings({ ...r.settings, ...keep });
    $("preset").value = "";
    $("pastebox").hidden = true;
    status(`Applied the ${r.kind}.` + (r.unknown.length ? ` Ignored: ${r.unknown.join(", ")}.` : ""));
  } catch (e) {
    msg.textContent = e.message;
    msg.className = "bad";
  }
});

// ------------------------------------------------------------------ opening a file
async function open(file) {
  if (!/\.(stl|3mf)$/i.test(file.name)) return status("Open an STL or 3MF file.", "bad");
  fileName = file.name;
  loaded = false;
  planned = null;
  clearScene();
  relief.clear();
  reliefDirty = true;
  $("empty").hidden = true;
  $("export").disabled = true;
  $("notes").innerHTML = "";
  $("summary").textContent = "";
  status(`Reading ${file.name}…`, "busy");
  const data = await file.arrayBuffer();
  const copy = data.slice(0);
  sketchReady = false;
  setSketch(null);
  call({ type: "load", data: copy, name: file.name }, [copy], sketcher).then((m) => { sketchReady = !!m.res?.ok; sketch(); });
  const reply = await call({ type: "load", data, name: file.name }, [data]);
  const r = reply.res;
  if (!r.ok) {
    $("part").hidden = true;
    $("empty").hidden = false;
    showNotes([], r);
    return status(r.reason, "bad");
  }
  $("part").hidden = false;
  $("part").innerHTML = `<b>${escapeHtml(file.name)}</b><br>${r.size_mm.join(" × ")} mm, ${r.solid_volume_cm3} cm³ solid.` +
    ` Mid-span chord ${r.mid_span.chord_mm} mm, thickness ${r.mid_span.thickness_mm} mm` +
    (r.mid_span.hole_areas_mm2.length ? `, ${r.mid_span.hole_areas_mm2.length} hole${r.mid_span.hole_areas_mm2.length > 1 ? "s" : ""}` : ", no holes") + "." +
    (r.looks_like_wing ? "" : ` <span style="color:var(--bad)">This does not look like a wing panel.</span>`) +
    (r.splits_into_pieces_mm ? ` Splits into pieces from ${r.splits_into_pieces_mm[0]} to ${r.splits_into_pieces_mm[1]} mm.` : "");
  loaded = true;
  updateCommand();
  plan();
}

$("file").addEventListener("change", (e) => e.target.files[0] && open(e.target.files[0]));
const drop = $("drop");
drop.addEventListener("keydown", (e) => (e.key === "Enter" || e.key === " ") && $("file").click());
for (const ev of ["dragenter", "dragover"]) drop.addEventListener(ev, (e) => { e.preventDefault(); drop.classList.add("over"); });
for (const ev of ["dragleave", "drop"]) drop.addEventListener(ev, () => drop.classList.remove("over"));
drop.addEventListener("drop", (e) => { e.preventDefault(); e.dataTransfer.files[0] && open(e.dataTransfer.files[0]); });
document.body.addEventListener("dragover", (e) => e.preventDefault());
document.body.addEventListener("drop", (e) => { e.preventDefault(); e.dataTransfer.files[0] && open(e.dataTransfer.files[0]); });

// ------------------------------------------------------------------ results
function showPlan(reply) {
  planned = reply;
  const r = reply.res;
  if (reply.mesh?.length) setMesh(reply.mesh);
  if (!r.ok) {
    setPaths(null, null);
    drawSide();
    drawLayer();
    showNotes([], r);
    $("summary").textContent = "";
    return status(r.reason, "bad");
  }
  setPaths(reply.paths, reply.loops);
  drawSide();
  drawLayer();
  showNotes(r.notes, null, r);
  $("summary").textContent = `${r.layers} layers, ${r.print_height_mm} mm tall, up: ${r.up}.`;
  $("export").disabled = false;
  status(`Planned in ${r.seconds.toFixed(1)} s. Every layer is one line.`);
}

function noteClass(n) {
  if (/^CUT OFF AFTER PRINTING|OPENED AS A PROJECT|SET THE SLICE GAP/.test(n)) return "bad";
  if (/over air|small gap|moves onto a rib|has not been printed/.test(n)) return "warn";
  if (/^Every layer starts|one line per layer/.test(n)) return "good";
  return "";
}

function showNotes(notes, fail, ok) {
  const ul = $("notes");
  ul.innerHTML = "";
  const add = (text, cls) => {
    const li = document.createElement("li");
    li.textContent = text;
    if (cls) li.className = cls;
    ul.appendChild(li);
  };
  if (fail) {
    add(fail.reason, "bad");
    if (fail.try) add("Try: " + fail.try, "warn");
  }
  if (ok?.summary) add(ok.summary, "good");
  for (const n of notes) if (!n.startsWith("Settings used")) add(n, noteClass(n));
}

function status(text, kind = "") {
  const s = $("status");
  s.textContent = text;
  s.className = "status " + kind;
}

function escapeHtml(s) {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
}

// ------------------------------------------------------------------ export
$("export").addEventListener("click", async () => {
  if (!planned?.res?.ok || exporting) return;
  exporting = true;
  $("export").disabled = true;
  const stem = fileName.replace(/\.[^.]+$/, "") + "_vase";
  const reply = await call({ type: "export", format: settings.format, name: stem, original_coords: settings.original_coords, density: settings.density });
  exporting = false;
  const r = reply.res;
  if (!r.ok) {
    showNotes(r.notes || [], r);
    status(r.reason, "bad");
  } else {
    const blob = new Blob([reply.file], { type: settings.format === "stl" ? "model/stl" : "model/3mf" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = `${stem}.${settings.format}`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    showNotes(r.notes, null, { summary: `Converted: ${r.layers} layers, about ${r.estimated_weight_g} g of walls (bottom layers, brim and purge are extra), ${r.triangles.toLocaleString()} triangles. ${r.pose}.` });
    const sl = r.slicer;
    const li = document.createElement("li");
    li.className = "good";
    li.textContent = `Slicer: spiral vase on, ${sl.bottom_layers} bottom layers, no supports, layer height ${sl.layer_height} mm, line width ${sl.line_width} mm` +
      (sl.slice_gap_closing_radius ? `, slice gap closing radius ${sl.slice_gap_closing_radius} mm` : "") + ". Print it the way it stands: turning it over puts the filled bottom layer near the top.";
    $("notes").appendChild(li);
    if (reply.paths?.length) setPaths(reply.paths, reply.loops, true);
    status(`Converted and checked in ${r.seconds.toFixed(0)} s. Saved ${a.download}.`);
  }
  $("export").disabled = false;
  if (planAgain) plan();
});

// ------------------------------------------------------------------ theme
// colours come from the stylesheet, so the 3D view and the canvases follow the page
const css = (name) => getComputedStyle(document.documentElement).getPropertyValue("--" + name).trim();
const col = (name) => new THREE.Color(css(name));

// ------------------------------------------------------------------ 3D view
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
$("view3d").appendChild(renderer.domElement);
const relief = createRelief($("viewrelief"), css);
$("reliefskin").addEventListener("change", () => relief.setSkin($("reliefskin").value));
$("relieflift").addEventListener("change", () => relief.setLift(Number($("relieflift").value)));
const scene = new THREE.Scene();
scene.background = col("stage");
const camera = new THREE.PerspectiveCamera(40, 1, 0.5, 5000);
camera.up.set(0, 0, 1);
const controls = new OrbitControls(camera, renderer.domElement);
controls.enableDamping = true;
scene.add(new THREE.HemisphereLight(0xffffff, 0x8899aa, 2.2));
const sun = new THREE.DirectionalLight(0xffffff, 1.5);
sun.position.set(1, -1.5, 2);
scene.add(sun);
let bed = null;
function makeBed() {
  if (bed) { scene.remove(bed); bed.geometry.dispose(); bed.material.dispose(); }
  bed = new THREE.GridHelper(256, 16, col("grid-major"), col("grid-minor"));
  bed.rotation.x = Math.PI / 2;
  scene.add(bed);
}
makeBed();
let meshObj = null; // the skin: a faint surface and its sharp edges
let pathObj = null; // nozzle paths of every kept layer
let topObj = null; // the layer at the slider, drawn bright
let sketchObj = null; // quick sketch of the ribs, shown while the exact paths are off or out of date
let sketchSeg = null;
let sketchStarts = null; // per layer vertex offsets of the sketch's skin and inside lines
let stale = false; // settings changed since the exact paths were planned
let layerStarts = []; // index offset into the path index buffer where each layer starts
let loopsByLayer = [];
let pathData = null;
let fitted = false;
// cut-away: a plane through the middle of the wing's thickness removes the half nearer the camera
renderer.localClippingEnabled = true;
const cutPlane = new THREE.Plane();
const cut = { centre: new THREE.Vector3(), across: new THREE.Vector3(1, 0, 0) };

function unshow(o) {
  if (!o) return;
  scene.remove(o);
  o.traverse((c) => { c.geometry?.dispose(); c.material?.dispose(); });
}

function clearScene() {
  for (const o of [meshObj, pathObj, topObj, sketchObj]) unshow(o);
  meshObj = pathObj = topObj = sketchObj = null;
  sketchSeg = null;
  pathData = null;
  fitted = false;
  $("slider").hidden = true;
}

function setMesh(pos) {
  unshow(meshObj);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.computeVertexNormals();
  meshObj = new THREE.Group();
  meshObj.add(new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color: col("mesh"), transparent: true, opacity: 0.07, depthWrite: false, side: THREE.DoubleSide })));
  meshObj.add(new THREE.LineSegments(new THREE.EdgesGeometry(g, 25), new THREE.LineBasicMaterial({ color: col("mesh"), transparent: true, opacity: 0.45 })));
  meshObj.visible = $("showmesh").checked;
  scene.add(meshObj);
  g.computeBoundingBox();
  if (!fitted) fit(g.boundingBox);
}

function skinColours() {
  if (!meshObj) return;
  for (const c of meshObj.children) c.material.color = col("mesh");
}

function fit(box) {
  fitted = true;
  const c = box.getCenter(new THREE.Vector3());
  const r = box.getSize(new THREE.Vector3()).length() / 2;
  controls.target.copy(c);
  camera.position.set(c.x + r * 1.4, c.y - r * 2.2, c.z + r * 1.0);
  camera.near = r / 100;
  camera.far = r * 50;
  camera.updateProjectionMatrix();
}

/** The thickness direction: the short axis of the paths seen from above. */
function findAcross(pos) {
  let n = 0, mx = 0, my = 0;
  for (let i = 0; i < pos.length; i += 3) { mx += pos[i]; my += pos[i + 1]; n++; }
  mx /= n; my /= n;
  let sxx = 0, syy = 0, sxy = 0, mz = 0;
  for (let i = 0; i < pos.length; i += 3) { const x = pos[i] - mx, y = pos[i + 1] - my; sxx += x * x; syy += y * y; sxy += x * y; mz += pos[i + 2]; }
  const a = 0.5 * Math.atan2(2 * sxy, sxx - syy) + Math.PI / 2; // the long axis, turned a quarter
  cut.centre.set(mx, my, mz / n);
  cut.across.set(Math.cos(a), Math.sin(a), 0);
}

function placeCut() {
  const side = Math.sign(cut.across.dot(new THREE.Vector3().subVectors(camera.position, cut.centre))) || 1;
  cutPlane.setFromNormalAndCoplanarPoint(cut.across.clone().multiplyScalar(-side), cut.centre);
}

/** Exact paths when asked for and up to date, else the sketch. */
function exactShown() {
  return !!pathObj && $("exact").checked && !stale;
}
function showWhich() {
  const exact = exactShown();
  if (pathObj) pathObj.visible = exact;
  if (sketchObj) sketchObj.visible = !exact;
  applyHeight();
}

function heightColours(pos, finished) {
  const colors = new Float32Array(pos.length);
  let zmin = Infinity, zmax = -Infinity;
  for (let i = 2; i < pos.length; i += 3) { zmin = Math.min(zmin, pos[i]); zmax = Math.max(zmax, pos[i]); }
  const c0 = col(finished ? "done-lo" : "path-lo"), c1 = col(finished ? "done-hi" : "path-hi"), tmp = new THREE.Color();
  for (let p = 0; p < pos.length; p += 3) {
    tmp.copy(c0).lerp(c1, (pos[p + 2] - zmin) / Math.max(zmax - zmin, 1e-6));
    colors[p] = tmp.r; colors[p + 1] = tmp.g; colors[p + 2] = tmp.b;
  }
  return colors;
}

/** Vertex offset where each layer starts, for flat xyz segment pairs in layer order. */
function layerStartsOf(pos, n) {
  const lh = settings.layer_height;
  const starts = new Array(n + 1).fill(pos.length / 3);
  for (let v = pos.length / 3 - 1; v >= 0; v--) starts[Math.min(n, Math.max(0, Math.round(pos[3 * v + 2] / lh - 0.5)))] = v;
  for (let i = n - 1; i >= 0; i--) starts[i] = Math.min(starts[i], starts[i + 1]);
  return starts;
}

// seg: [count of outer-skin values, outer skin segments..., rib and hole segments...], from the engine's sketch
function setSketch(seg) {
  unshow(sketchObj);
  sketchObj = null;
  sketchSeg = seg?.length > 1 ? seg : null;
  if (!sketchSeg) return showWhich();
  const k = seg[0];
  const skin = seg.subarray(1, 1 + k), inside = seg.subarray(1 + k);
  const lh = settings.layer_height;
  const n = Math.round(Math.max(skin[skin.length - 1] || 0, inside[inside.length - 1] || 0) / lh - 0.5) + 1;
  sketchStarts = { skin: layerStartsOf(skin, n), inside: layerStartsOf(inside, n), pos: { skin, inside } };
  if (!pathObj) findAcross(skin);
  sketchObj = new THREE.Group();
  // the outer skin in plain lines
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(skin, 3));
  g.setAttribute("color", new THREE.BufferAttribute(heightColours(skin, false), 3));
  sketchObj.add(new THREE.LineSegments(g, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: 0.55 })));
  // ribs, spar holes and pockets thicker, so they stand out from the skin
  if (inside.length) {
    const fg = new LineSegmentsGeometry();
    fg.setPositions(inside);
    fg.setColors(heightColours(inside, false));
    const fat = new LineSegments2(fg, new LineMaterial({ vertexColors: true, linewidth: 2.5, transparent: true, opacity: 0.95 }));
    fat.material.resolution.set(renderer.domElement.width, renderer.domElement.height);
    sketchObj.add(fat);
  }
  scene.add(sketchObj);
  applyCut();
  const h = $("height");
  if ($("slider").hidden || !pathObj) {
    const top = Number(h.value) >= Number(h.max);
    h.max = n - 1;
    if (top || Number(h.value) > n - 1) h.value = n - 1;
    $("slider").hidden = false;
  }
  showWhich();
}

function setPaths(pos, loops, finished = false) {
  unshow(pathObj); unshow(topObj);
  pathObj = topObj = null;
  pathData = pos ? { pos, loops, finished } : null;
  loopsByLayer = [];
  if (!pos || !pos.length) { $("slider").hidden = true; return; }
  // loops: [first point, layer] pairs, in layer order
  const nLoops = loops.length / 2;
  for (let k = 0; k < nLoops; k++) {
    const a = loops[2 * k], layer = loops[2 * k + 1];
    const b = k + 1 < nLoops ? loops[2 * k + 2] : pos.length / 3;
    (loopsByLayer[layer] ||= []).push([a, b]);
  }
  const layers = loopsByLayer.length;
  const every = Number($("every").value) || 1;
  const colors = new Float32Array(pos.length);
  let zmin = Infinity, zmax = -Infinity;
  for (let i = 2; i < pos.length; i += 3) { zmin = Math.min(zmin, pos[i]); zmax = Math.max(zmax, pos[i]); }
  const c0 = col(finished ? "done-lo" : "path-lo"), c1 = col(finished ? "done-hi" : "path-hi"), tmp = new THREE.Color();
  const idx = [];
  layerStarts = [];
  for (let layer = 0; layer < layers; layer++) {
    layerStarts.push(idx.length);
    if (layer % every) continue;
    for (const [a, b] of loopsByLayer[layer] || []) for (let p = a; p < b; p++) {
      idx.push(p, p + 1 < b ? p + 1 : a);
      tmp.copy(c0).lerp(c1, (pos[3 * p + 2] - zmin) / Math.max(zmax - zmin, 1e-6));
      colors.set([tmp.r, tmp.g, tmp.b], 3 * p);
    }
  }
  layerStarts.push(idx.length);
  findAcross(pos);
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
  g.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  g.setIndex(pos.length / 3 > 65535 ? new THREE.Uint32BufferAttribute(idx, 1) : new THREE.Uint16BufferAttribute(idx, 1));
  pathObj = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, opacity: every > 1 ? 0.9 : 0.6 }));
  scene.add(pathObj);
  pathObj.visible = exactShown();
  const h = $("height");
  const was = h.max > 1 && Number(h.value) < Number(h.max) ? Number(h.value) : null;
  h.max = layers - 1;
  h.value = was !== null ? Math.min(was, layers - 1) : layers - 1;
  $("slider").hidden = false;
  applyCut();
  showWhich();
}

function applyCut() {
  for (const root of [pathObj, sketchObj]) root?.traverse((o) => {
    if (!o.material) return;
    o.material.clippingPlanes = $("cutaway").checked ? [cutPlane] : null;
    o.material.needsUpdate = true;
  });
}

function applyHeight() {
  const i = Number($("height").value);
  if (pathObj) pathObj.geometry.setDrawRange(0, layerStarts[Math.min(i + 1, layerStarts.length - 1)]);
  if (sketchObj) {
    const [skinLines, fat] = sketchObj.children;
    const upTo = (st) => st[Math.min(i + 1, st.length - 1)];
    skinLines.geometry.setDrawRange(0, upTo(sketchStarts.skin));
    if (fat) fat.geometry.instanceCount = upTo(sketchStarts.inside) / 2;
  }
  unshow(topObj);
  topObj = null;
  if (!exactShown() && sketchSeg) {
    // the highest sketched layer at or below the slider
    const st = sketchStarts.skin;
    let j = Math.min(i, st.length - 2);
    while (j > 0 && st[j] === st[j + 1]) j--;
    const part = (name) => sketchStarts.pos[name].slice(3 * sketchStarts[name][j], 3 * sketchStarts[name][j + 1]);
    const a = part("skin"), b = part("inside");
    if (a.length + b.length) {
      const both = new Float32Array(a.length + b.length);
      both.set(a); both.set(b, a.length);
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.BufferAttribute(both, 3));
      topObj = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: col("ink") }));
      scene.add(topObj);
    }
  } else if (pathData && loopsByLayer[i]) {
    const pos = pathData.pos, pts = [];
    for (const [a, b] of loopsByLayer[i]) for (let p = a; p < b; p++) {
      const q = p + 1 < b ? p + 1 : a;
      pts.push(pos[3 * p], pos[3 * p + 1], pos[3 * p + 2], pos[3 * q], pos[3 * q + 1], pos[3 * q + 2]);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(pts, 3));
    topObj = new THREE.LineSegments(g, new THREE.LineBasicMaterial({ color: col("ink") }));
    scene.add(topObj);
  }
  const z = pathData && loopsByLayer[i] ? layerZ(i) : (i + 0.5) * settings.layer_height;
  $("heightout").textContent = `${z.toFixed(1)} mm`;
  drawLayer();
}

function layerZ(i) {
  const l = loopsByLayer[i];
  return l ? pathData.pos[3 * l[0][0] + 2] : 0;
}

$("height").addEventListener("input", applyHeight);
$("showmesh").addEventListener("change", () => { if (meshObj) meshObj.visible = $("showmesh").checked; });
$("cutaway").addEventListener("change", applyCut);
$("exact").addEventListener("change", showWhich);
$("every").addEventListener("change", () => { sketch(); if (pathData) setPaths(pathData.pos, pathData.loops, pathData.finished); });

function resize() {
  const el = $("stage");
  const w = el.clientWidth, h = el.clientHeight;
  renderer.setSize(w, h);
  relief.resize(w, h);
  sketchObj?.children[1]?.material.resolution.set(renderer.domElement.width, renderer.domElement.height);
  camera.aspect = w / Math.max(h, 1);
  camera.updateProjectionMatrix();
  drawLayer();
  drawSide();
}
new ResizeObserver(resize).observe($("stage"));
renderer.setAnimationLoop(() => {
  if (view === "relief") return relief.render();
  if (view !== "3d") return;
  controls.update();
  placeCut();
  renderer.render(scene, camera);
});

// ------------------------------------------------------------------ layer view
let layerZoom = 1, layerPan = [0, 0];
function drawLayer() {
  if (view !== "layer") return;
  const cv = $("layercanvas");
  const dpr = devicePixelRatio || 1;
  cv.width = cv.clientWidth * dpr;
  cv.height = cv.clientHeight * dpr;
  const ctx = cv.getContext("2d");
  ctx.clearRect(0, 0, cv.width, cv.height);
  if (!pathData) return;
  const i = Number($("height").value);
  const loops = loopsByLayer[i] || [];
  const pos = pathData.pos;
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (let p = 0; p < pos.length; p += 3) { x0 = Math.min(x0, pos[p]); x1 = Math.max(x1, pos[p]); y0 = Math.min(y0, pos[p + 1]); y1 = Math.max(y1, pos[p + 1]); }
  const s = Math.min(cv.width / (x1 - x0 || 1), cv.height / (y1 - y0 || 1)) * 0.9 * layerZoom;
  const cx = cv.width / 2 + layerPan[0] * dpr, cy = cv.height / 2 + layerPan[1] * dpr;
  const mx = (x0 + x1) / 2, my = (y0 + y1) / 2;
  ctx.lineWidth = Math.max(1, Math.min(0.45 * s, 3 * dpr));
  ctx.strokeStyle = css(pathData.finished ? "done-lo" : "path-lo");
  ctx.lineJoin = "round";
  for (const [a, b] of loops) {
    ctx.beginPath();
    for (let p = a; p < b; p++) {
      const X = cx + (pos[3 * p] - mx) * s, Y = cy - (pos[3 * p + 1] - my) * s;
      p === a ? ctx.moveTo(X, Y) : ctx.lineTo(X, Y);
    }
    ctx.closePath();
    ctx.stroke();
  }
  ctx.fillStyle = css("muted");
  ctx.font = `${12 * dpr}px system-ui`;
  ctx.fillText(`Layer ${i + 1} at ${layerZ(i).toFixed(2)} mm: nozzle path${loops.length > 1 ? ` (${loops.length} loops)` : ""}. Scroll to zoom, drag to pan.`, 12 * dpr, 20 * dpr);
}
{
  const cv = $("layercanvas");
  cv.addEventListener("wheel", (e) => {
    e.preventDefault();
    const k = Math.exp(-e.deltaY * 0.0015);
    const r = cv.getBoundingClientRect();
    const px = e.clientX - r.left - r.width / 2, py = e.clientY - r.top - r.height / 2;
    layerPan = [px - (px - layerPan[0]) * k, py - (py - layerPan[1]) * k];
    layerZoom *= k;
    drawLayer();
  }, { passive: false });
  let drag = null;
  cv.addEventListener("pointerdown", (e) => { drag = [e.clientX - layerPan[0], e.clientY - layerPan[1]]; cv.setPointerCapture(e.pointerId); });
  cv.addEventListener("pointermove", (e) => { if (drag) { layerPan = [e.clientX - drag[0], e.clientY - drag[1]]; drawLayer(); } });
  cv.addEventListener("pointerup", () => { drag = null; });
  cv.addEventListener("dblclick", () => { layerZoom = 1; layerPan = [0, 0]; drawLayer(); });
}

// ------------------------------------------------------------------ side view
function drawSide() {
  if (view !== "side") return;
  const cv = $("sidecanvas");
  const dpr = devicePixelRatio || 1;
  cv.width = cv.clientWidth * dpr;
  cv.height = cv.clientHeight * dpr;
  const ctx = cv.getContext("2d");
  ctx.clearRect(0, 0, cv.width, cv.height);
  const info = planned?.side, vals = planned?.sideValues;
  if (!planned?.res?.ok || !info?.cols) return;
  const img = new ImageData(info.cols, info.rows);
  const vmax = Math.max(info.slit, 0.02); // a slit through the whole thickness shows black
  for (let r = 0; r < info.rows; r++) for (let c = 0; c < info.cols; c++) {
    const v = vals[r * info.cols + c];
    const o = ((info.rows - 1 - r) * info.cols + c) * 4;
    if (Number.isNaN(v)) { img.data[o + 3] = 0; continue; }
    const g = Math.round(255 * (1 - Math.min(1, Math.max(0, v / vmax))) * 0.92 + 10);
    img.data.set([g, g, g, 255], o);
  }
  const off = new OffscreenCanvas(info.cols, info.rows);
  off.getContext("2d").putImageData(img, 0, 0);
  const wmm = info.x1 - info.x0, hmm = info.z1 - info.z0;
  const s = Math.min((cv.width - 40 * dpr) / wmm, (cv.height - 50 * dpr) / hmm);
  const W = wmm * s, H = hmm * s;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(off, (cv.width - W) / 2, (cv.height - H) / 2 - 10 * dpr, W, H);
}

// ------------------------------------------------------------------ tabs
for (const b of document.querySelectorAll("#tabs button")) {
  b.addEventListener("click", () => {
    view = b.dataset.view;
    for (const o of document.querySelectorAll("#tabs button")) o.classList.toggle("on", o === b);
    for (const v of document.querySelectorAll(".view")) v.classList.toggle("on", v.id === "view" + view);
    document.querySelector("main").dataset.view = view;
    resize();
    if (view === "relief") fetchRelief();
  });
}

// ------------------------------------------------------------------ theme switch
function showThemeButton() {
  const light = document.documentElement.dataset.theme === "light";
  const label = light ? "Switch to the dark theme" : "Switch to the light theme";
  Object.assign($("theme"), { textContent: light ? "☾" : "☀", title: label });
  $("theme").setAttribute("aria-label", label);
}
$("theme").addEventListener("click", () => {
  const next = document.documentElement.dataset.theme === "light" ? "dark" : "light";
  document.documentElement.dataset.theme = next;
  localStorage.setItem("vase-wing-theme", next);
  showThemeButton();
  scene.background = col("stage");
  relief.theme();
  makeBed();
  skinColours();
  if (pathData) {
    const h = $("height").value;
    setPaths(pathData.pos, pathData.loops, pathData.finished);
    $("height").value = h;
    $("height").dispatchEvent(new Event("input"));
  }
  if (sketchSeg) setSketch(sketchSeg);
  drawLayer();
  drawSide();
});
showThemeButton();

renderSettings();
renderPresets();
