// Every setting the page offers, with the wording of AGENTS.md and docs/settings.md, and the presets of docs/presets.md.

export const GROUPS = [
  {
    title: "Ribs",
    open: true,
    items: [
      { key: "pattern", label: "Rib pattern", type: "select", options: [["x", "Two sets, crossing (X)"], ["single", "One set (/)"]], def: "x",
        help: "One set has no crossings, so its ribs are solid." },
      { key: "rib_spacing_1", label: "Rib spacing", unit: "mm", type: "range", min: 5, max: 120, step: 1, def: 50,
        help: "Distance between ribs along the chord. The gap square to the ribs is this times cos(angle): 35.4 mm at 50 mm and 45°. Larger is lighter." },
      { key: "rib_spacing_2", label: "Second set spacing", unit: "mm", type: "range", min: 5, max: 120, step: 1, def: 50, when: (s) => s.pattern === "x",
        help: "Spacing of the second set. With Stagger crossings on and both equal, it is widened by up to 15% so the ribs do not all cross on one layer." },
      { key: "rib_angle_1", label: "Rib angle", unit: "°", type: "range", min: -89, max: 89, step: 1, def: 45,
        help: "Angle from the span, up to 89°. Steep ribs shift far from one layer to the next: check the slicer preview." },
      { key: "rib_angle_2", label: "Second set angle", unit: "°", type: "range", min: -89, max: 89, step: 1, def: -45, when: (s) => s.pattern === "x",
        help: "Angle of the second set from the span." },
      { key: "stagger_crossings", label: "Stagger crossings", type: "bool", def: false, when: (s) => s.pattern === "x",
        help: "Widens the second of two equal spacings by up to 15% to keep rib crossings off a shared layer, which once printed as a weak line." },
      { key: "rib_start_z", label: "Ribs start at", unit: "mm", type: "number", min: 0, step: 1, def: 0,
        help: "Print height where the ribs begin. 0 is the bed. Ribs that begin above the bed grow out of the skin at the overhang limit." },
      { key: "rib_end_z", label: "Ribs end at", unit: "mm", type: "number", min: 0, step: 1, def: 0,
        help: "Print height where the ribs stop. 0 runs them to the top. Tube joins and the closed top are not affected." },
      { key: "rib_overhang_limit", label: "Overhang limit", unit: "°", type: "range", min: 5, max: 90, step: 1, def: 65,
        help: "Degrees from vertical that a rib may lean out as it grows: the upper side of each hole, and ribs growing out of the skin. 90 is no limit." },
      { key: "one_sided_ribs", label: "One-sided ribs", type: "bool", def: false,
        help: "Each rib grows from the skin the spar holes open through, and reaches across to touch the other." },
    ],
  },
  {
    title: "Lightening holes",
    items: [
      { key: "lightening_holes", label: "Lightening holes", type: "bool", def: true, help: "Leave the ribs open between crossings. Off gives solid ribs." },
      { key: "hole_shape", label: "Hole shape", type: "select", options: [["straight", "Straight (45°)"], ["arc", "Arc"], ["parabola", "Parabola"]], def: "straight", when: (s) => s.lightening_holes,
        help: "Edge of the lightening holes. A curve runs from the full-depth zone at each crossing down to the strip halfway between them." },
      { key: "rib_strip", label: "Rib strip", unit: "mm", type: "range", min: 0.5, max: 6, step: 0.1, def: 2, when: (s) => s.lightening_holes,
        help: "Rib kept along the skin beside the lightening holes." },
      { key: "contact_length", label: "Contact length", unit: "mm", type: "range", min: 0, max: 50, step: 0.5, def: 3, when: (s) => s.lightening_holes,
        help: "Height around each crossing where the ribs stay full depth. Larger is stiffer and heavier." },
      { key: "rib_return_coefficient", label: "Return coefficient", type: "range", min: 0, max: 1, step: 0.05, def: 0.5, when: (s) => s.lightening_holes,
        help: "How quickly a rib returns to the skin after a crossing. Straight holes lean at C × 90°: 0.5 is 45°, 1 is at once, 0 gives solid ribs. Not sliced or printed." },
    ],
  },
  {
    title: "Stringers",
    items: [
      { key: "stringers_per_bay", label: "Stringers per bay", type: "range", min: 0, max: 10, step: 1, def: 1,
        help: "Stiffeners along the span on both skins, spaced evenly in each bay between rib crossings. 0 is none. They must stay at least 3 mm apart. Not sliced or printed." },
      { key: "stringer_direction", label: "Direction", type: "select", options: [["span", "Along the span"], ["ribs", "Parallel to the ribs"]], def: "span", when: (s) => s.stringers_per_bay > 0,
        help: "Parallel to the ribs, the two sets of stringers cross in the middle of each diamond." },
      { key: "stringer_position", label: "Position", type: "select", options: [["bay", "Between crossings"], ["intersection", "In line with crossings"]], def: "intersection",
        when: (s) => s.stringers_per_bay > 0 && s.stringer_direction === "span", help: "Stringers along the span only." },
      { key: "stringer_height", label: "Stringer height", unit: "mm", type: "range", min: 0.5, max: 20, step: 0.5, def: 1.5, when: (s) => s.stringers_per_bay > 0,
        help: "How far each stringer reaches in from the skin." },
      { key: "stringer_zigzag", label: "Zigzag stringers", type: "bool", def: false, when: (s) => s.stringers_per_bay > 0,
        help: "Stringers weave from side to side like the spar seams, all in step." },
      { key: "stringer_zigzag_width", label: "Zigzag width", unit: "mm", type: "range", min: 0.6, max: 20, step: 0.1, def: 2, when: (s) => s.stringers_per_bay > 0 && s.stringer_zigzag,
        help: "Side-to-side width of the zigzag, 0.6 mm up to the gap between stringers." },
    ],
  },
  {
    title: "Spar tubes and seams",
    items: [
      { key: "seam_zigzag", label: "Seam zigzag", type: "range", min: 0, max: 0.5, step: 0.05, def: 0.25,
        help: "Tube seams weave side to side by this part of the hole width, so they cannot unzip. 0 keeps them straight." },
      { key: "seam_side", label: "Seam side", type: "select", options: [["nearest", "Nearest skin"], ["bottom", "Bottom"], ["top", "Top"]], def: "nearest",
        help: "Skin the spar holes and pockets open through. Top is the side the camber bulges toward. Symmetric sections are refused with bottom or top." },
    ],
  },
  {
    title: "Top and bottom",
    items: [
      { key: "top_layers", label: "Closing layers", type: "range", min: 0, max: 6, step: 1, def: 3,
        help: "Close upward-facing ends with this many layers of the same single line. 0 leaves the ends open." },
      { key: "bottom_layers", label: "Bottom layers", type: "range", min: 0, max: 6, step: 1, def: 3,
        help: "Solid bottom layers the slicer will print. The last is filled by the line itself, so every later layer starts at the wing's edge. Set the same number in the slicer." },
    ],
  },
  {
    title: "Printer",
    open: true,
    items: [
      { key: "layer_height", label: "Layer height", unit: "mm", type: "number", min: 0.05, max: 0.6, step: 0.02, def: 0.2, help: "Match the slicer profile." },
      { key: "line_width", label: "Line width", unit: "mm", type: "number", min: 0.2, max: 2, step: 0.01, def: 0.45, help: "Match the slicer profile." },
      { key: "slit_width", label: "Slit", unit: "mm", type: "number", min: 0.02, max: 0.3, step: 0.01, def: 0.11,
        help: "Gap between the two lines of a rib. 0.02 is recommended but needs a slice gap closing radius of 0.004: the 3MF stores it, used when opened as a project in Bambu Studio or OrcaSlicer." },
    ],
  },
  {
    title: "Part",
    items: [
      { key: "up", label: "Up direction", type: "select", options: [["auto", "Automatic"], ["x", "+X"], ["-x", "−X"], ["y", "+Y"], ["-y", "−Y"], ["z", "+Z"], ["-z", "−Z"]], def: "auto",
        help: "CAD direction that points up in the print. Automatic keeps a part that already stands on end; one lying down is stood up, larger end on the bed." },
      { key: "bridge_islands", label: "Tie separate pieces", type: "bool", def: true,
        help: "Tie a panel that splits into pieces together with a strip you cut off after printing." },
      { key: "original_coords", label: "Keep CAD position", type: "bool", def: false, help: "Export in the original position, for checking fit in an assembly." },
      { key: "density", label: "Filament density", unit: "g/cm³", type: "number", min: 0.5, max: 3, step: 0.01, def: 1.24, help: "For the weight estimate (PLA 1.24)." },
      { key: "format", label: "Export as", type: "select", options: [["3mf", "3MF (stores slicer settings)"], ["stl", "STL"]], def: "3mf", help: "" },
    ],
  },
];

export const DEFAULTS = Object.fromEntries(GROUPS.flatMap((g) => g.items.map((i) => [i.key, i.def])));

// docs/presets.md. Each changes only what differs from the defaults, and uses the 0.02 mm slit.
const P = (o) => ({ slit_width: 0.02, ...o });
export const PRESETS = {
  Defaults: {},
  Featherweight: P({ rib_spacing_1: 60, rib_spacing_2: 60, stagger_crossings: true, hole_shape: "arc", rib_strip: 1.5, contact_length: 2, rib_overhang_limit: 45, stringers_per_bay: 0 }),
  "Light with stringers": P({ rib_spacing_1: 60, rib_spacing_2: 60, stagger_crossings: true, hole_shape: "arc", contact_length: 2, rib_overhang_limit: 45, stringer_position: "bay" }),
  "Skin grid": P({ stagger_crossings: true, rib_overhang_limit: 45, stringer_direction: "ribs", stringer_height: 2 }),
  Columns: P({ stagger_crossings: true, rib_return_coefficient: 0.8, stringers_per_bay: 2, stringer_height: 2 }),
  "Stringers on and between crossings": P({ rib_overhang_limit: 45, stringers_per_bay: 5, stringer_height: 2 }),
  Reinforced: P({ rib_spacing_1: 28, rib_spacing_2: 28, stagger_crossings: true, contact_length: 8, rib_strip: 3, rib_overhang_limit: 45, rib_return_coefficient: 0.35, stringer_height: 2, stringer_position: "bay", stringer_zigzag: true, seam_zigzag: 0.5 }),
  Maximum: P({ rib_spacing_1: 30, rib_spacing_2: 30, stagger_crossings: true, lightening_holes: false, rib_overhang_limit: 45, stringer_direction: "ribs", stringer_height: 3, seam_zigzag: 0.5, top_layers: 4 }),
};

const CFG_KEYS = [
  "rib_start_z", "rib_end_z", "lightening_holes", "slit_width", "rib_strip", "hole_shape", "rib_return_coefficient", "contact_length",
  "one_sided_ribs", "stringers_per_bay", "stringer_height", "stringer_direction", "stringer_position", "stringer_zigzag",
  "stringer_zigzag_width", "rib_overhang_limit", "seam_zigzag", "seam_side", "stagger_crossings", "top_layers", "bottom_layers", "bridge_islands",
];

/** The engine's options from the page's settings, as vase_convert.py builds the planner's config. */
export function toOptions(s) {
  const cfg = Object.fromEntries(CFG_KEYS.map((k) => [k, s[k]]));
  cfg.rib_angle_1 = s.rib_angle_1;
  cfg.rib_spacing_1 = s.rib_spacing_1;
  if (s.pattern === "single") {
    cfg.rib_angle_2 = s.rib_angle_1;
    cfg.rib_spacing_2 = 0; // one angle means one set of ribs
  } else {
    cfg.rib_angle_2 = s.rib_angle_2;
    cfg.rib_spacing_2 = s.rib_spacing_2;
  }
  return { cfg, up: s.up, layer_height: s.layer_height, line_width: s.line_width, density: s.density, original_coords: s.original_coords, format: s.format };
}

/** The matching converter command, for people who want to repeat a conversion locally. */
export function toCommand(s, name) {
  const d = DEFAULTS;
  const a = [`uv run vase_convert.py convert "${name}"`];
  const sp = s.pattern === "single" ? [s.rib_spacing_1] : s.rib_spacing_1 === s.rib_spacing_2 ? [s.rib_spacing_1] : [s.rib_spacing_1, s.rib_spacing_2];
  if (sp.length > 1 || sp[0] !== d.rib_spacing_1) a.push(`--rib-spacing ${sp.join(" ")}`);
  if (s.pattern === "single") a.push(`--rib-angle ${s.rib_angle_1}`);
  else if (s.rib_angle_1 !== 45 || s.rib_angle_2 !== -45) a.push(`--rib-angle ${s.rib_angle_1} ${s.rib_angle_2}`);
  const flag = (k, f) => { if (s[k] !== d[k]) a.push(`${f}${typeof d[k] === "boolean" ? "" : (typeof s[k] === "number" && s[k] < 0 ? "=" : " ") + s[k]}`); };
  flag("rib_start_z", "--rib-start-z"); flag("rib_end_z", "--rib-end-z"); flag("rib_strip", "--rib-strip");
  if (!s.lightening_holes) a.push("--solid-ribs");
  flag("hole_shape", "--hole-shape"); flag("rib_overhang_limit", "--rib-overhang-limit"); flag("rib_return_coefficient", "--rib-return-coefficient");
  flag("contact_length", "--contact-length"); if (s.one_sided_ribs) a.push("--one-sided-ribs");
  flag("stringers_per_bay", "--stringers-per-bay"); flag("stringer_direction", "--stringer-direction"); flag("stringer_position", "--stringer-position");
  flag("stringer_height", "--stringer-height"); if (s.stringer_zigzag) a.push("--stringer-zigzag"); flag("stringer_zigzag_width", "--stringer-zigzag-width");
  flag("seam_zigzag", "--seam-zigzag"); flag("seam_side", "--seam-side"); flag("top_layers", "--top-layers"); flag("bottom_layers", "--bottom-layers");
  if (s.stagger_crossings && s.pattern === "x") a.push("--stagger");
  if (s.up !== "auto") a.push(`--up=${s.up}`);
  flag("layer_height", "--layer-height"); flag("line_width", "--line-width"); flag("slit_width", "--slit");
  if (!s.bridge_islands) a.push("--no-tie");
  if (s.original_coords) a.push("--original-coords");
  return a.join(" ");
}

// ------------------------------------------------------------------ sharing with OrcaSlicer and vase_convert.py
const PLUGIN_KEYS = [
  "bottom_layers", "bridge_islands", "contact_length", "enabled", "hole_shape", "lightening_holes", "one_sided_ribs", "rib_angle_1", "rib_angle_2",
  "rib_end_z", "rib_overhang_limit", "rib_return_coefficient", "rib_spacing_1", "rib_spacing_2", "rib_start_z", "rib_strip", "seam_side",
  "seam_zigzag", "slit_width", "stagger_crossings", "stringer_direction", "stringer_height", "stringer_position", "stringer_zigzag",
  "stringer_zigzag_width", "stringers_per_bay", "top_layers",
];

/** The OrcaSlicer plugin's configuration, as docs/presets.md prints it: paste it into the plugin's Configure box. */
export function toPluginJson(s) {
  const c = { ...toOptions(s).cfg, enabled: true };
  return JSON.stringify(Object.fromEntries(PLUGIN_KEYS.map((k) => [k, c[k]])), null, 2);
}

function fromCfg(c) {
  const out = {};
  for (const [k, v] of Object.entries(c)) if (k in DEFAULTS) out[k] = v;
  const sp1 = Number(c.rib_spacing_1 ?? DEFAULTS.rib_spacing_1), sp2 = Number(c.rib_spacing_2 ?? DEFAULTS.rib_spacing_2);
  if (sp1 === 0 && sp2 > 0) { // only the second set is on: show it as the first
    out.rib_spacing_1 = sp2;
    out.rib_angle_1 = c.rib_angle_2 ?? DEFAULTS.rib_angle_2;
    out.pattern = "single";
  } else {
    out.pattern = sp2 === 0 ? "single" : "x";
  }
  for (const k of Object.keys(out)) {
    if (typeof DEFAULTS[k] === "number") out[k] = Number(out[k]);
    if (typeof DEFAULTS[k] === "boolean" && typeof out[k] !== "boolean") out[k] = ["1", "true", "yes", "on"].includes(String(out[k]).toLowerCase());
  }
  return out;
}

function words(text) {
  const out = [];
  const re = /"([^"]*)"|'([^']*)'|(\S+)/g;
  let m;
  while ((m = re.exec(text))) out.push(m[1] ?? m[2] ?? m[3]);
  return out;
}

const FLAGS = {
  "--rib-start-z": "rib_start_z", "--rib-end-z": "rib_end_z", "--rib-strip": "rib_strip", "--hole-shape": "hole_shape",
  "--rib-return-coefficient": "rib_return_coefficient", "--rib-overhang-limit": "rib_overhang_limit", "--contact-length": "contact_length",
  "--stringers-per-bay": "stringers_per_bay", "--stringer-height": "stringer_height", "--stringer-direction": "stringer_direction",
  "--stringer-position": "stringer_position", "--stringer-zigzag-width": "stringer_zigzag_width", "--seam-zigzag": "seam_zigzag",
  "--seam-side": "seam_side", "--top-layers": "top_layers", "--bottom-layers": "bottom_layers", "--layer-height": "layer_height",
  "--line-width": "line_width", "--slit": "slit_width", "--up": "up", "--density": "density",
};
const SWITCHES = {
  "--solid-ribs": ["lightening_holes", false], "--one-sided-ribs": ["one_sided_ribs", true], "--stringer-zigzag": ["stringer_zigzag", true],
  "--stagger": ["stagger_crossings", true], "--no-stagger": ["stagger_crossings", false], "--no-tie": ["bridge_islands", false], "--original-coords": ["original_coords", true],
};

/** A converter command's options as page settings. Flags it does not name keep their converter defaults. */
export function fromCommand(text) {
  const w = words(text.replace(/\\\r?\n/g, " "));
  const out = { ...DEFAULTS };
  const unknown = [];
  let spacing = null, angle = null;
  for (let i = 0; i < w.length; i++) {
    let [flag, val] = w[i].includes("=") && w[i].startsWith("--") ? w[i].split(/=(.*)/s) : [w[i], undefined];
    const num = () => (val !== undefined ? val : w[++i]);
    const nums = () => {
      const list = val !== undefined ? [val] : [];
      while (val === undefined && i + 1 < w.length && /^-?\d*\.?\d+$/.test(w[i + 1])) list.push(w[++i]);
      return list.map(Number);
    };
    if (flag === "--rib-spacing") spacing = nums();
    else if (flag === "--rib-angle") angle = nums();
    else if (flag in FLAGS) {
      const k = FLAGS[flag], v = num();
      out[k] = typeof DEFAULTS[k] === "number" ? Number(v) : v;
    } else if (flag in SWITCHES) out[SWITCHES[flag][0]] = SWITCHES[flag][1];
    else if (flag === "-o" || flag === "--output") { const o = num(); if (/\.stl$/i.test(o)) out.format = "stl"; }
    else if (flag.startsWith("-") && !["--preview", "--force"].includes(flag)) unknown.push(flag);
  }
  if (spacing?.length) { out.rib_spacing_1 = spacing[0]; out.rib_spacing_2 = spacing[1] ?? spacing[0]; }
  if (angle?.length === 1) { out.pattern = "single"; out.rib_angle_1 = angle[0]; }
  else if (angle?.length >= 2) { out.pattern = "x"; out.rib_angle_1 = angle[0]; out.rib_angle_2 = angle[1]; }
  return { settings: out, unknown };
}

/** Settings from pasted text: an OrcaSlicer plugin configuration (JSON) or a vase_convert.py command. */
export function fromText(text) {
  const t = text.trim();
  if (t.startsWith("{")) {
    let obj;
    try { obj = JSON.parse(t); } catch (e) { throw new Error(`That looks like JSON but does not parse: ${e.message}`); }
    return { settings: { ...DEFAULTS, ...fromCfg(obj) }, kind: "OrcaSlicer configuration", unknown: Object.keys(obj).filter((k) => !PLUGIN_KEYS.includes(k)) };
  }
  if (/--|vase_convert|convert\s/.test(t)) return { ...fromCommand(t), kind: "converter command" };
  throw new Error("Paste an OrcaSlicer plugin configuration (the JSON from its Configure box) or a vase_convert.py convert command.");
}
