// The Relief tab: the inside of one skin laid flat and drawn like terrain, as MCS draws its 3D ground. A grid with a
// vertex per cell is raised by how deep the structure reaches in from that skin; normals come from the neighbouring
// heights; the colour runs through MCS's relief ramp by height, with a contour line every millimetre.
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";

// MCS's Terrain overlay colours, low to high (relief.wgsl)
const RAMP = [[0.353, 0.176, 0.549], [0.227, 0.310, 0.769], [0.169, 0.604, 0.839], [0.200, 0.725, 0.486],
  [0.749, 0.824, 0.290], [0.941, 0.631, 0.200], [0.843, 0.188, 0.122]];

const vertexShader = /* glsl */ `
  attribute float depth;
  varying float vDepth;
  varying vec3 vNormal;
  void main() {
    vDepth = depth;
    vNormal = normalize(normalMatrix * normal);
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }`;

const fragmentShader = /* glsl */ `
  uniform vec3 ramp[7];
  uniform float high;
  uniform float interval;
  uniform vec3 light;
  varying float vDepth;
  varying vec3 vNormal;
  vec3 relief(float t) {
    float at = clamp(t, 0.0, 1.0) * 6.0;
    int i = int(min(floor(at), 5.0));
    vec3 a = ramp[0], b = ramp[1];
    for (int k = 0; k < 6; k++) if (k == i) { a = ramp[k]; b = ramp[k + 1]; }
    return mix(a, b, at - float(i));
  }
  void main() {
    // a square root spreads the low ribs and stringers over more of the ramp than the tall crossings
    vec3 c = relief(sqrt(max(vDepth, 0.0) / high));
    float lit = 0.45 + 0.55 * max(dot(normalize(vNormal), light), 0.0);
    c *= lit;
    float q = vDepth / interval;
    float f = abs(fract(q - 0.5) - 0.5) / max(fwidth(q), 1e-4);
    float line = 1.0 - smoothstep(0.5, 1.5, f);
    c = mix(c, c * 0.35, line * step(0.02, vDepth));
    gl_FragColor = vec4(c, 1.0);
  }`;

export function createRelief(container, css) {
  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  container.prepend(renderer.domElement);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(35, 1, 1, 5000);
  camera.up.set(0, 0, 1);
  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  const material = new THREE.ShaderMaterial({
    vertexShader, fragmentShader,
    uniforms: {
      ramp: { value: RAMP.map((c) => new THREE.Vector3(...c)) },
      high: { value: 10 },
      interval: { value: 1 },
      light: { value: new THREE.Vector3(-0.4, 0.5, 0.75).normalize() },
    },
    side: THREE.DoubleSide,
  });
  let mesh = null;
  let grid = null;
  let fitted = false;
  let skin = "top";
  let lift = 1;

  function theme() {
    scene.background = new THREE.Color(css("stage"));
  }
  theme();

  function build() {
    if (mesh) { scene.remove(mesh); mesh.geometry.dispose(); mesh = null; }
    if (!grid || grid.length < 8) return;
    const [cols, rows, x0, dx, z0, dz, bTop, thickest] = grid;
    const n = cols * rows;
    const useB = (skin === "top") === (bTop === 1);
    const h = grid.subarray(8 + (useB ? n : 0), 8 + (useB ? 2 * n : n));
    const pos = new Float32Array(n * 3), depth = new Float32Array(n);
    for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
      const k = r * cols + c, v = Number.isFinite(h[k]) ? h[k] : 0;
      // chord across, span up the screen; the bottom skin is seen from inside too, so mirror it to keep the
      // leading edge on the same side
      const x = x0 + (c + 0.5) * dx;
      pos.set([useB ? x : -x, z0 + r * dz, v * lift], 3 * k);
      depth[k] = v;
    }
    const idx = [];
    for (let r = 0; r + 1 < rows; r++) for (let c = 0; c + 1 < cols; c++) {
      const a = r * cols + c, b = a + 1, d = a + cols, e = d + 1;
      if (![a, b, d, e].every((k) => Number.isFinite(h[k]))) continue;
      if (useB) idx.push(a, b, e, a, e, d); else idx.push(a, e, b, a, d, e);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("depth", new THREE.BufferAttribute(depth, 1));
    g.setIndex(n > 65535 ? new THREE.Uint32BufferAttribute(idx, 1) : new THREE.Uint16BufferAttribute(idx, 1));
    g.computeVertexNormals();
    material.uniforms.high.value = Math.max(thickest, 1);
    mesh = new THREE.Mesh(g, material);
    scene.add(mesh);
    if (!fitted) {
      fitted = true;
      g.computeBoundingBox();
      const box = g.boundingBox, c = box.getCenter(new THREE.Vector3()), s = box.getSize(new THREE.Vector3());
      const r = Math.max(s.x, s.y) * 0.75;
      controls.target.copy(c);
      camera.position.set(c.x, c.y - r * 1.3, c.z + r * 1.1);
      camera.near = r / 200;
      camera.far = r * 40;
      camera.updateProjectionMatrix();
    }
  }

  return {
    /** grid: the engine's relief (Session.relief). */
    setGrid(g) { grid = g; build(); return grid?.length >= 8 ? { bTop: grid[6] === 1, thickest: grid[7] } : null; },
    setSkin(s) { skin = s; build(); },
    setLift(v) { lift = v; build(); },
    clear() { grid = null; fitted = false; build(); },
    theme,
    resize(w, h) {
      renderer.setSize(w, h);
      camera.aspect = w / Math.max(h, 1);
      camera.updateProjectionMatrix();
    },
    render() {
      controls.update();
      renderer.render(scene, camera);
    },
  };
}
