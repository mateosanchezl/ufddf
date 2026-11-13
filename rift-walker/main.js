// Rift Walker — an original three-lane fantasy battleground you can explore on foot.
import * as THREE from 'three';

// ---------------------------------------------------------------- utilities
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const smoothstep = (e0, e1, x) => { const t = clamp((x - e0) / (e1 - e0), 0, 1); return t * t * (3 - 2 * t); };
function hash2(i, j) {
  let h = Math.imul(i | 0, 374761393) ^ Math.imul(j | 0, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}
function vnoise(x, z) {
  const i = Math.floor(x), j = Math.floor(z);
  const fx = x - i, fz = z - j;
  const ux = fx * fx * (3 - 2 * fx), uz = fz * fz * (3 - 2 * fz);
  const a = hash2(i, j), b = hash2(i + 1, j), c = hash2(i, j + 1), d = hash2(i + 1, j + 1);
  return a + (b - a) * ux + (c - a) * uz + (a - b - c + d) * ux * uz;
}
const fbm = (x, z) => 0.65 * vnoise(x, z) + 0.35 * vnoise(x * 2.1 + 17.3, z * 2.1 - 9.1);
function mulberry32(a) {
  return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
}
const rand = mulberry32(20261113);
const rr = (a, b) => a + (b - a) * rand();

function distSeg(px, pz, ax, az, bx, bz) {
  const dx = bx - ax, dz = bz - az, l2 = dx * dx + dz * dz;
  const t = l2 ? clamp(((px - ax) * dx + (pz - az) * dz) / l2, 0, 1) : 0;
  return Math.hypot(ax + t * dx - px, az + t * dz - pz);
}
function distPoly(px, pz, poly) {
  let m = Infinity;
  for (let k = 0; k < poly.length - 1; k++) m = Math.min(m, distSeg(px, pz, poly[k][0], poly[k][1], poly[k + 1][0], poly[k + 1][1]));
  return m;
}
function polyLen(poly) { let L = 0; for (let k = 0; k < poly.length - 1; k++) L += Math.hypot(poly[k + 1][0] - poly[k][0], poly[k + 1][1] - poly[k][1]); return L; }
function pointAlong(poly, s) {
  for (let k = 0; k < poly.length - 1; k++) {
    const [ax, az] = poly[k], [bx, bz] = poly[k + 1];
    const len = Math.hypot(bx - ax, bz - az);
    if (s <= len || k === poly.length - 2) {
      const t = clamp(s / len, 0, 1);
      return { x: ax + (bx - ax) * t, z: az + (bz - az) * t, dx: (bx - ax) / len, dz: (bz - az) / len };
    }
    s -= len;
  }
}

// ---------------------------------------------------------------- map layout
// World is a 200x200 square. +z is "south" on the minimap. Dawn base sits bottom-left,
// Dusk base top-right, the river runs diagonally between them.
const HALF = 100, CELL = 2, GRID = (HALF * 2) / CELL, RIM = 94;
const DAWN = [-82, 82], DUSK = [82, -82];
const BASES = [DAWN, DUSK];
const DAWN_COL = 0x47b8ff, DUSK_COL = 0xff4a5a;
const TOP = [[-80, 72], [-87, 40], [-87, -75], [-75, -87], [40, -87], [72, -80]];
const MID = [[-72, 72], [72, -72]];
const BOT = TOP.map(([x, z]) => [-z, -x]);
const LANES = { top: TOP, mid: MID, bot: BOT };
const LANE_LEN = { top: polyLen(TOP), mid: polyLen(MID), bot: polyLen(BOT) };
const PITS = [
  { name: 'Echo Pit', p: [-38, -38], color: 0x9a6bff },
  { name: 'Ember Pit', p: [38, 38], color: 0xff8a3a },
];
const FOUNTAINS = [[-89, 89], [89, -89]];

// Four symmetries: identity and mirror across mid keep a point on its team's side,
// the other two move it to the opposing side.
const SYM = [(x, z) => [x, z], (x, z) => [-z, -x], (x, z) => [-x, -z], (x, z) => [z, x]];
const sym4 = pts => SYM.flatMap(f => pts.map(([x, z]) => f(x, z)));
const CAMPS = sym4([[-62, 6], [-48, 28], [-34, -4], [-72, -30]]);
const PATH_SEGS = SYM.flatMap(f => [
  [[-87, 6], [-62, 6]], [[-62, 6], [-48, 28]], [[-48, 28], [-36, 36]], [[-62, 6], [-34, -4]],
  [[-34, -4], [-20, -20]], [[-62, 6], [-72, -30]], [[-72, -30], [-87, -35]], [[-72, -30], [-50, -50]],
  [[-34, -4], [-48, 28]],
].map(([a, b]) => [f(...a), f(...b)]));
const BRUSH = sym4([[-79, -15], [-79, 22], [-30, -21], [-40, 31], [-58, -52]]);

const laneDist = (x, z) => Math.min(distPoly(x, z, TOP), distPoly(x, z, MID), distPoly(x, z, BOT));
const riverDist = (x, z) => Math.abs(x - z) / Math.SQRT2;

function heightAt(x, z) {
  let h = (fbm(x * 0.04, z * 0.04) - 0.5) * 0.7;
  const dr = riverDist(x, z);
  h = h * smoothstep(4, 12, dr) - 1.8 * (1 - smoothstep(4, 10, dr));
  for (const pt of PITS) {
    const t = 1 - smoothstep(8, 11.5, Math.hypot(x - pt.p[0], z - pt.p[1]));
    h = h * (1 - t) - 0.35 * t;
  }
  for (const b of BASES) h += 0.9 * (1 - smoothstep(22, 28, Math.hypot(x - b[0], z - b[1])));
  h += smoothstep(92, 100, Math.max(Math.abs(x), Math.abs(z))) * 3;
  return h;
}

function computeOpen(x, z) {
  if (Math.max(Math.abs(x), Math.abs(z)) > RIM) return false;
  for (const b of BASES) if (Math.hypot(x - b[0], z - b[1]) < 28) return true;
  if (laneDist(x, z) < 10) return true;
  if (riverDist(x, z) < 9) return true;
  for (const pt of PITS) if (Math.hypot(x - pt.p[0], z - pt.p[1]) < 12) return true;
  for (const c of CAMPS) if (Math.hypot(x - c[0], z - c[1]) < 7) return true;
  for (const b of BRUSH) if (Math.hypot(x - b[0], z - b[1]) < 3.8) return true;
  for (const [a, b] of PATH_SEGS) if (distSeg(x, z, a[0], a[1], b[0], b[1]) < 3.5) return true;
  // Point-symmetric noise so both halves of the jungle mirror each other.
  const [cx, cz] = z >= x ? [x, z] : [-x, -z];
  return fbm(cx * 0.09 + 3.1, cz * 0.09 + 7.7) < 0.33;
}

const open = new Uint8Array(GRID * GRID);
const cellCenter = i => -HALF + (i + 0.5) * CELL;
for (let j = 0; j < GRID; j++) for (let i = 0; i < GRID; i++) open[j * GRID + i] = computeOpen(cellCenter(i), cellCenter(j)) ? 1 : 0;
function cellOpenAt(x, z) {
  const i = Math.floor((x + HALF) / CELL), j = Math.floor((z + HALF) / CELL);
  if (i < 0 || j < 0 || i >= GRID || j >= GRID) return false;
  return open[j * GRID + i] === 1;
}

const colliders = [];
function blocked(x, z, r = 0.55) {
  if (!cellOpenAt(x, z) || !cellOpenAt(x + r, z) || !cellOpenAt(x - r, z) || !cellOpenAt(x, z + r) || !cellOpenAt(x, z - r)) return true;
  for (const c of colliders) { const dx = x - c.x, dz = z - c.z, rr2 = c.r + r; if (dx * dx + dz * dz < rr2 * rr2) return true; }
  return false;
}
function groundAt(x, z) {
  let h = heightAt(x, z);
  for (const f of FOUNTAINS) if (Math.hypot(x - f[0], z - f[1]) < 7.2) h += 0.25;
  return h;
}

function areaName(x, z) {
  if (Math.hypot(x - DAWN[0], z - DAWN[1]) < 28) return 'Dawn Sanctum';
  if (Math.hypot(x - DUSK[0], z - DUSK[1]) < 28) return 'Dusk Sanctum';
  for (const pt of PITS) if (Math.hypot(x - pt.p[0], z - pt.p[1]) < 12) return pt.name;
  const dt = distPoly(x, z, TOP), dm = distPoly(x, z, MID), db = distPoly(x, z, BOT);
  const m = Math.min(dt, dm, db);
  if (m < 10) return m === dt ? 'Highroad (top lane)' : m === dm ? 'Heartpath (mid lane)' : 'Lowroad (bot lane)';
  if (riverDist(x, z) < 9) return 'The Silverrun (river)';
  return z > x ? 'Dawn Wilds (jungle)' : 'Dusk Wilds (jungle)';
}

// ---------------------------------------------------------------- renderer / scene
const canvas = document.getElementById('c');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
renderer.setSize(innerWidth, innerHeight);
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFSoftShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
renderer.toneMappingExposure = 1.05;

const scene = new THREE.Scene();
const SKY = 0xa9cfe8;
scene.background = new THREE.Color(SKY);
scene.fog = new THREE.Fog(SKY, 80, 260);
const camera = new THREE.PerspectiveCamera(55, innerWidth / innerHeight, 0.1, 700);

scene.add(new THREE.HemisphereLight(0xd4ebff, 0x3a5a2a, 1.15));
const sun = new THREE.DirectionalLight(0xfff0d8, 2.5);
sun.castShadow = true;
sun.shadow.mapSize.set(2048, 2048);
Object.assign(sun.shadow.camera, { left: -55, right: 55, top: 55, bottom: -55, near: 1, far: 220 });
sun.shadow.bias = -0.0004;
sun.shadow.normalBias = 0.04;
scene.add(sun, sun.target);
const SUN_OFF = new THREE.Vector3(45, 80, 30);

const animated = []; // functions (t, dt) => void

// ---------------------------------------------------------------- terrain
const C = {
  grass1: new THREE.Color(0x4a7f35), grass2: new THREE.Color(0x78ab4b), moss: new THREE.Color(0x2c4a25),
  dirt: new THREE.Color(0xa88a58), dirt2: new THREE.Color(0x8a6f45), sand: new THREE.Color(0xbfae7e),
  bed: new THREE.Color(0x4f6b62), pit: new THREE.Color(0x8e928a), pit2: new THREE.Color(0x777b74),
  dawn: new THREE.Color(0x6f8399), dusk: new THREE.Color(0x997373), tile: new THREE.Color(0xb4b0a6),
};
const tmpC = new THREE.Color();
function groundColor(x, z, out) {
  const n = fbm(x * 0.12, z * 0.12);
  out.copy(C.grass1).lerp(C.grass2, n);
  if (!cellOpenAt(x, z)) out.lerp(C.moss, 0.65);
  const tl = 1 - smoothstep(4.5, 6.8, laneDist(x, z) + (n - 0.5) * 2.5);
  if (tl > 0) { tmpC.copy(C.dirt).lerp(C.dirt2, vnoise(x * 0.5, z * 0.5)); out.lerp(tmpC, tl); }
  const dr = riverDist(x, z);
  const ts = 1 - smoothstep(8, 10.5, dr); if (ts > 0) out.lerp(C.sand, ts * 0.8);
  const tb = 1 - smoothstep(5, 8, dr); if (tb > 0) out.lerp(C.bed, tb);
  for (const pt of PITS) {
    const d = Math.hypot(x - pt.p[0], z - pt.p[1]);
    const t = 1 - smoothstep(8.5, 10.5, d);
    if (t > 0) { tmpC.copy(C.pit).lerp(C.pit2, 0.5 + 0.5 * Math.cos(d * 1.4)); out.lerp(tmpC, t); }
  }
  BASES.forEach((b, k) => {
    const t = 1 - smoothstep(20, 25, Math.hypot(x - b[0], z - b[1]));
    if (t > 0) {
      const chk = (Math.floor(x / 3) + Math.floor(z / 3)) & 1;
      tmpC.copy(C.tile).lerp(k ? C.dusk : C.dawn, chk ? 0.35 : 0.55);
      out.lerp(tmpC, t * 0.9);
    }
  });
  return out;
}

{
  const SEG = 200;
  const g = new THREE.PlaneGeometry(HALF * 2, HALF * 2, SEG, SEG);
  g.rotateX(-Math.PI / 2);
  const pos = g.attributes.position;
  const cols = new Float32Array(pos.count * 3);
  const c = new THREE.Color();
  for (let k = 0; k < pos.count; k++) {
    const x = pos.getX(k), z = pos.getZ(k);
    pos.setY(k, heightAt(x, z));
    groundColor(x, z, c);
    cols[k * 3] = c.r; cols[k * 3 + 1] = c.g; cols[k * 3 + 2] = c.b;
  }
  g.setAttribute('color', new THREE.BufferAttribute(cols, 3));
  g.computeVertexNormals();
  var terrain = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 }));
  terrain.receiveShadow = true;
  scene.add(terrain);
}

// Ground beyond the playable square.
{
  const s = new THREE.Shape([new THREE.Vector2(-500, -500), new THREE.Vector2(500, -500), new THREE.Vector2(500, 500), new THREE.Vector2(-500, 500)]);
  s.holes.push(new THREE.Path([new THREE.Vector2(-99, -99), new THREE.Vector2(-99, 99), new THREE.Vector2(99, 99), new THREE.Vector2(99, -99)]));
  const g = new THREE.ShapeGeometry(s); g.rotateX(-Math.PI / 2);
  const m = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ color: 0x2f4f2a, roughness: 1 }));
  m.position.y = 2.7; scene.add(m);
}

// River water
const WATER_Y = -0.75;
{
  const g = new THREE.PlaneGeometry(18, 252, 1, 1);
  g.rotateX(-Math.PI / 2); g.rotateY(Math.PI / 4);
  const mat = new THREE.MeshStandardMaterial({ color: 0x3d90b8, transparent: true, opacity: 0.72, roughness: 0.12, metalness: 0.15 });
  const water = new THREE.Mesh(g, mat);
  water.position.y = WATER_Y;
  water.receiveShadow = true;
  scene.add(water);
  animated.push(t => { mat.color.setHSL(0.55, 0.5, 0.45 + Math.sin(t * 0.8) * 0.02); water.position.y = WATER_Y + Math.sin(t * 0.9) * 0.04; });
}

// ---------------------------------------------------------------- walls: rocks + trees
{
  const cells = [];
  for (let j = 0; j < GRID; j++) for (let i = 0; i < GRID; i++) {
    if (open[j * GRID + i]) continue;
    const x = cellCenter(i), z = cellCenter(j);
    cells.push({ x, z, rim: Math.max(Math.abs(x), Math.abs(z)) > RIM });
  }
  const rockGeo = new THREE.DodecahedronGeometry(1.25, 0);
  const rocks = new THREE.InstancedMesh(rockGeo, new THREE.MeshStandardMaterial({ roughness: 0.95, flatShading: true }), cells.length);
  const trees = cells.filter(c => rand() < (c.rim ? 0.55 : 0.42));
  const trunks = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.22, 0.34, 3, 6), new THREE.MeshStandardMaterial({ color: 0x5a3f28, roughness: 1 }), trees.length);
  const crowns = new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1.7, 0), new THREE.MeshStandardMaterial({ roughness: 0.9, flatShading: true }), trees.length);
  const m4 = new THREE.Matrix4(), q = new THREE.Quaternion(), e = new THREE.Euler(), p = new THREE.Vector3(), s = new THREE.Vector3(), c = new THREE.Color();
  const greens = [0x3d6b31, 0x4d7a38, 0x56803f, 0x355e2e];
  cells.forEach((cell, k) => {
    const h = heightAt(cell.x, cell.z);
    const sy = cell.rim ? rr(2.0, 3.4) : rr(1.25, 2.1);
    s.set(rr(0.95, 1.2), sy, rr(0.95, 1.2));
    e.set(rr(-0.15, 0.15), rr(0, Math.PI * 2), rr(-0.15, 0.15)); q.setFromEuler(e);
    p.set(cell.x + rr(-0.3, 0.3), h + sy * 0.55, cell.z + rr(-0.3, 0.3));
    rocks.setMatrixAt(k, m4.compose(p, q, s));
    c.set(rand() < 0.25 ? 0x6f7466 : greens[(rand() * greens.length) | 0]).offsetHSL(0, 0, rr(-0.04, 0.04));
    rocks.setColorAt(k, c);
  });
  const crownCols = [0x2f6b2c, 0x3c7d33, 0x2a5e30, 0x4a8a3a, 0x2d6a4a];
  trees.forEach((cell, k) => {
    const h = heightAt(cell.x, cell.z);
    const x = cell.x + rr(-0.5, 0.5), z = cell.z + rr(-0.5, 0.5);
    const sc = rr(0.85, 1.35);
    q.identity(); s.set(sc, sc, sc); p.set(x, h + 2.4 * sc, z);
    trunks.setMatrixAt(k, m4.compose(p, q, s));
    e.set(0, rr(0, 6.28), 0); q.setFromEuler(e); s.set(sc, sc * rr(1.1, 1.6), sc); p.set(x, h + 4.6 * sc, z);
    crowns.setMatrixAt(k, m4.compose(p, q, s));
    const accent = rand() < 0.06 ? (rand() < 0.5 ? 0xc77a2e : 0x8a5bb0) : crownCols[(rand() * crownCols.length) | 0];
    crowns.setColorAt(k, c.set(accent).offsetHSL(0, 0, rr(-0.03, 0.03)));
  });
  for (const im of [rocks, trunks, crowns]) { im.castShadow = true; im.receiveShadow = true; scene.add(im); }
}

// ---------------------------------------------------------------- brush (tall grass, sways in the wind)
const windUniform = { value: 0 };
{
  const geo = new THREE.ConeGeometry(0.13, 1, 4); geo.translate(0, 0.5, 0);
  const mat = new THREE.MeshStandardMaterial({ roughness: 0.8, flatShading: true });
  mat.onBeforeCompile = sh => {
    sh.uniforms.uTime = windUniform;
    sh.vertexShader = 'uniform float uTime;\n' + sh.vertexShader.replace('#include <begin_vertex>',
      `#include <begin_vertex>
      #ifdef USE_INSTANCING
        float ph = instanceMatrix[3].x * 0.7 + instanceMatrix[3].z * 0.5;
        transformed.x += sin(uTime * 2.0 + ph) * transformed.y * 0.18;
        transformed.z += cos(uTime * 1.7 + ph) * transformed.y * 0.10;
      #endif`);
  };
  const PER = 80;
  const im = new THREE.InstancedMesh(geo, mat, BRUSH.length * PER);
  const m4 = new THREE.Matrix4(), q = new THREE.Quaternion(), e = new THREE.Euler(), p = new THREE.Vector3(), s = new THREE.Vector3(), c = new THREE.Color();
  let k = 0;
  for (const [bx, bz] of BRUSH) for (let n = 0; n < PER; n++) {
    const a = rand() * Math.PI * 2, r = Math.sqrt(rand()) * 3.2;
    const x = bx + Math.cos(a) * r, z = bz + Math.sin(a) * r;
    e.set(rr(-0.25, 0.25), rr(0, 6.28), rr(-0.25, 0.25)); q.setFromEuler(e);
    s.set(1, rr(1.4, 2.4), 1); p.set(x, heightAt(x, z) - 0.05, z);
    im.setMatrixAt(k, m4.compose(p, q, s));
    im.setColorAt(k, c.set(0x2f7a4a).lerp(new THREE.Color(0x5fa35a), rand()));
    k++;
  }
  im.castShadow = true; im.receiveShadow = true;
  scene.add(im);
}

// ---------------------------------------------------------------- structures
const stone = new THREE.MeshStandardMaterial({ color: 0xbab4a6, roughness: 0.85, flatShading: true });
const stoneDark = new THREE.MeshStandardMaterial({ color: 0x7d786e, roughness: 0.9, flatShading: true });
const glowMat = col => new THREE.MeshStandardMaterial({ color: col, emissive: col, emissiveIntensity: 1.8, roughness: 0.3 });
const TEAM_MAT = [glowMat(DAWN_COL), glowMat(DUSK_COL)];
const TEAM_COL = [DAWN_COL, DUSK_COL];

function mk(geo, mat, parent, x = 0, y = 0, z = 0) {
  const m = new THREE.Mesh(geo, mat);
  m.position.set(x, y, z); m.castShadow = true; m.receiveShadow = true;
  parent.add(m); return m;
}
function placeGroup(x, z) { const g = new THREE.Group(); g.position.set(x, heightAt(x, z), z); scene.add(g); return g; }
function spin(obj, speed, bob = 0) {
  const y0 = obj.position.y, ph = rand() * 6.28;
  animated.push(t => { obj.rotation.y = t * speed + ph; if (bob) obj.position.y = y0 + Math.sin(t * 1.6 + ph) * bob; });
}

const mapStructures = []; // for the minimap: {x, z, team, kind}

function makeTower(x, z, team) {
  const g = placeGroup(x, z);
  mk(new THREE.CylinderGeometry(2, 2.3, 1.2, 8), stoneDark, g, 0, 0.6);
  mk(new THREE.CylinderGeometry(1.1, 1.5, 5.5, 8), stone, g, 0, 3.95);
  mk(new THREE.TorusGeometry(1.28, 0.14, 6, 16), TEAM_MAT[team], g, 0, 5.6).rotation.x = Math.PI / 2;
  mk(new THREE.CylinderGeometry(1.75, 1.2, 0.8, 8), stoneDark, g, 0, 7.1);
  for (let k = 0; k < 4; k++) {
    const a = k * Math.PI / 2 + Math.PI / 4;
    mk(new THREE.ConeGeometry(0.22, 1.2, 5), stone, g, Math.cos(a) * 1.4, 8.0, Math.sin(a) * 1.4);
  }
  spin(mk(new THREE.OctahedronGeometry(0.8), TEAM_MAT[team], g, 0, 9.0), 1.2, 0.25);
  colliders.push({ x, z, r: 2.2 });
  mapStructures.push({ x, z, team, kind: 'tower' });
}
function makeInhibitor(x, z, team) {
  const g = placeGroup(x, z);
  mk(new THREE.CylinderGeometry(2, 2.3, 0.6, 10), stoneDark, g, 0, 0.3);
  for (let k = 0; k < 3; k++) {
    const a = k * Math.PI * 2 / 3;
    mk(new THREE.BoxGeometry(0.45, 2.4, 0.45), stone, g, Math.cos(a) * 1.4, 1.5, Math.sin(a) * 1.4).rotation.y = -a;
  }
  spin(mk(new THREE.IcosahedronGeometry(0.85, 0), TEAM_MAT[team], g, 0, 2.6), 0.8, 0.2);
  colliders.push({ x, z, r: 2.3 });
  mapStructures.push({ x, z, team, kind: 'inhib' });
}
function makeCore(x, z, team) {
  const g = placeGroup(x, z);
  mk(new THREE.CylinderGeometry(4, 5, 1.6, 10), stoneDark, g, 0, 0.8);
  mk(new THREE.CylinderGeometry(3, 3.6, 1, 10), stone, g, 0, 2.1);
  const cr = mk(new THREE.OctahedronGeometry(2.2), TEAM_MAT[team], g, 0, 6);
  cr.scale.set(1, 1.7, 1); spin(cr, 0.4, 0.35);
  const orbit = new THREE.Group(); orbit.position.y = 5.5; g.add(orbit);
  for (let k = 0; k < 3; k++) { const a = k * Math.PI * 2 / 3; mk(new THREE.OctahedronGeometry(0.5), TEAM_MAT[team], orbit, Math.cos(a) * 3.6, 0, Math.sin(a) * 3.6); }
  spin(orbit, -0.9);
  const light = new THREE.PointLight(TEAM_COL[team], 80, 34, 2); light.position.y = 6; g.add(light);
  colliders.push({ x, z, r: 5 });
  mapStructures.push({ x, z, team, kind: 'core' });
}
function makeFountain(x, z, team) {
  const g = placeGroup(x, z);
  mk(new THREE.CylinderGeometry(7, 7.4, 0.25, 32), stone, g, 0, 0.12);
  mk(new THREE.TorusGeometry(6.4, 0.18, 8, 48), TEAM_MAT[team], g, 0, 0.3).rotation.x = Math.PI / 2;
  mk(new THREE.TorusGeometry(2.2, 0.12, 8, 32), TEAM_MAT[team], g, 0, 0.3).rotation.x = Math.PI / 2;
  const beamMat = new THREE.MeshBasicMaterial({ color: TEAM_COL[team], transparent: true, opacity: 0.16, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide });
  const beam = new THREE.Mesh(new THREE.CylinderGeometry(1.6, 1.6, 50, 20, 1, true), beamMat);
  beam.position.y = 25; g.add(beam);
  animated.push(t => { beamMat.opacity = 0.13 + Math.sin(t * 2) * 0.04; });
}

for (const [team, sign] of [[0, 1], [1, -1]]) {
  const b = team ? DUSK : DAWN;
  makeFountain(...FOUNTAINS[team], team);
  makeCore(b[0] + 5 * sign, b[1] - 5 * sign, team);
}
for (const key of Object.keys(LANES)) {
  const poly = LANES[key], L = LANE_LEN[key];
  const towerS = key === 'mid' ? [16, 40, 66] : [22, 62, 110];
  for (const team of [0, 1]) {
    const at = s => pointAlong(poly, team ? L - s : s);
    const ip = at(4); makeInhibitor(ip.x, ip.z, team);
    for (const s of towerS) { const tp = at(s); makeTower(tp.x, tp.z, team); }
  }
}

// River arenas
for (const pt of PITS) {
  const [px, pz] = pt.p;
  const g = placeGroup(px, pz);
  const runeMat = glowMat(pt.color);
  const N = 12;
  for (let k = 0; k < N; k++) {
    const a = k / N * Math.PI * 2;
    // Leave gaps on the river axis so you can walk through.
    const along = Math.abs(Math.cos(a - Math.PI / 4));
    if (along > 0.93) continue;
    const r = 10.2, hgt = rr(2.4, 4.2);
    const sx = Math.cos(a) * r, sz = Math.sin(a) * r;
    const st = mk(new THREE.BoxGeometry(0.9, hgt, 0.7), stone, g, sx, hgt / 2 - 0.2, sz);
    st.rotation.y = -a; st.rotation.z = rr(-0.08, 0.08);
    if (k % 2 === 0) spin(mk(new THREE.OctahedronGeometry(0.28), runeMat, g, sx, hgt + 0.5, sz), 1.5, 0.15);
    colliders.push({ x: px + sx, z: pz + sz, r: 0.7 });
  }
  if (pt.name === 'Echo Pit') {
    spin(mk(new THREE.IcosahedronGeometry(1.3, 0), runeMat, g, 0, 3.2), 0.6, 0.5);
    const ring = mk(new THREE.TorusGeometry(2.4, 0.08, 6, 40), runeMat, g, 0, 3.2);
    animated.push(t => { ring.rotation.x = t * 0.7; ring.rotation.y = t * 0.4; });
  } else {
    mk(new THREE.CylinderGeometry(1.0, 1.4, 1.2, 8), stoneDark, g, 0, 0.6);
    const flameMat = new THREE.MeshBasicMaterial({ color: 0xffa040, transparent: true, opacity: 0.9 });
    const flame = new THREE.Mesh(new THREE.ConeGeometry(0.75, 2.2, 8), flameMat); flame.position.y = 2.3; g.add(flame);
    animated.push(t => { const f = 1 + Math.sin(t * 13) * 0.08 + Math.sin(t * 7.3) * 0.06; flame.scale.set(f, f * 1.1, f); flame.rotation.y = t * 2; });
    colliders.push({ x: px, z: pz, r: 1.5 });
  }
  const light = new THREE.PointLight(pt.color, 60, 26, 2); light.position.y = 3.5; g.add(light);
}

// Jungle camps: stone rings, glowing mushrooms and a resting wisp.
{
  const pebble = new THREE.DodecahedronGeometry(0.55, 0);
  const stem = new THREE.CylinderGeometry(0.07, 0.11, 0.5, 6);
  const cap = new THREE.SphereGeometry(0.32, 10, 6, 0, Math.PI * 2, 0, Math.PI / 2);
  const capMats = [glowMat(0x4fe3d0), glowMat(0xff7ad9), glowMat(0xb6ff6a)];
  capMats.forEach(m => (m.emissiveIntensity = 0.9));
  const stemMat = new THREE.MeshStandardMaterial({ color: 0xe8e0cc, roughness: 0.8 });
  const wispMat = new THREE.MeshBasicMaterial({ color: 0xe6fff6 });
  CAMPS.forEach(([cx, cz], idx) => {
    const g = placeGroup(cx, cz);
    for (let k = 0; k < 7; k++) {
      const a = k / 7 * Math.PI * 2 + rr(-0.2, 0.2), r = rr(3.6, 4.2);
      const pb = mk(pebble, stoneDark, g, Math.cos(a) * r, 0.2, Math.sin(a) * r);
      pb.scale.setScalar(rr(0.7, 1.3)); pb.rotation.set(rand() * 3, rand() * 3, 0);
    }
    const cm = capMats[idx % capMats.length];
    for (let k = 0; k < 6; k++) {
      const a = rand() * 6.28, r = rr(1, 3.2), sc = rr(0.7, 1.6);
      const mg = new THREE.Group(); mg.position.set(Math.cos(a) * r, 0, Math.sin(a) * r); mg.scale.setScalar(sc); g.add(mg);
      mk(stem, stemMat, mg, 0, 0.25); mk(cap, cm, mg, 0, 0.48);
    }
    spin(mk(new THREE.SphereGeometry(0.35, 12, 8), wispMat, g, 0, 1.6), 1, 0.4);
  });
}

// Fireflies drifting over open jungle.
function dotTex() {
  const c = document.createElement('canvas'); c.width = c.height = 32;
  const x = c.getContext('2d'), g = x.createRadialGradient(16, 16, 0, 16, 16, 16);
  g.addColorStop(0, 'rgba(255,255,255,1)'); g.addColorStop(0.35, 'rgba(255,255,255,.6)'); g.addColorStop(1, 'rgba(255,255,255,0)');
  x.fillStyle = g; x.fillRect(0, 0, 32, 32);
  return new THREE.CanvasTexture(c);
}
{
  const spots = [];
  for (let j = 0; j < GRID; j++) for (let i = 0; i < GRID; i++) {
    const x = cellCenter(i), z = cellCenter(j);
    if (open[j * GRID + i] && laneDist(x, z) > 10 && riverDist(x, z) > 9 && Math.hypot(x - DAWN[0], z - DAWN[1]) > 30 && Math.hypot(x - DUSK[0], z - DUSK[1]) > 30 && rand() < 0.25) spots.push([x, z]);
  }
  const N = Math.min(600, spots.length);
  const base = new Float32Array(N * 3), pos = new Float32Array(N * 3);
  for (let k = 0; k < N; k++) {
    const [x, z] = spots[(rand() * spots.length) | 0];
    base[k * 3] = x + rr(-1, 1); base[k * 3 + 1] = heightAt(x, z) + rr(0.6, 2.6); base[k * 3 + 2] = z + rr(-1, 1);
  }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  const pts = new THREE.Points(g, new THREE.PointsMaterial({ map: dotTex(), color: 0xfff1a0, size: 0.45, transparent: true, opacity: 0.9, blending: THREE.AdditiveBlending, depthWrite: false }));
  pts.frustumCulled = false;
  scene.add(pts);
  animated.push(t => {
    for (let k = 0; k < N; k++) {
      pos[k * 3] = base[k * 3] + Math.sin(t * 0.7 + k) * 0.6;
      pos[k * 3 + 1] = base[k * 3 + 1] + Math.sin(t * 1.3 + k * 1.7) * 0.3;
      pos[k * 3 + 2] = base[k * 3 + 2] + Math.cos(t * 0.6 + k * 0.5) * 0.6;
    }
    g.attributes.position.needsUpdate = true;
  });
}

// ---------------------------------------------------------------- player: an original lantern-bearing wanderer
function makeWanderer() {
  const g = new THREE.Group();
  const mats = [];
  const M = (c, o = {}) => { const m = new THREE.MeshStandardMaterial({ color: c, roughness: 0.7, transparent: true, ...o }); mats.push(m); return m; };
  const cloak = M(0x2e6f73), skin = M(0xf0c9a0), scarf = M(0xe08a2e), boot = M(0x3b2a1f), wood = M(0x6b4a2b), dark = M(0x1a1a1a);
  const glow = M(0xffe08a, { emissive: 0xffc850, emissiveIntensity: 2.5 });
  const legs = [];
  for (const sx of [-0.15, 0.15]) {
    const pivot = new THREE.Group(); pivot.position.set(sx, 0.62, 0); g.add(pivot);
    mk(new THREE.CylinderGeometry(0.11, 0.12, 0.6, 6), cloak, pivot, 0, -0.3);
    mk(new THREE.BoxGeometry(0.2, 0.12, 0.32), boot, pivot, 0, -0.56, 0.05);
    legs.push(pivot);
  }
  mk(new THREE.CylinderGeometry(0.28, 0.55, 1.0, 10), cloak, g, 0, 1.05);
  mk(new THREE.TorusGeometry(0.24, 0.08, 6, 14), scarf, g, 0, 1.55).rotation.x = Math.PI / 2;
  const tail = mk(new THREE.BoxGeometry(0.14, 0.5, 0.04), scarf, g, 0.1, 1.3, -0.27); tail.rotation.x = 0.3;
  mk(new THREE.SphereGeometry(0.27, 14, 10), skin, g, 0, 1.8);
  mk(new THREE.SphereGeometry(0.32, 14, 10, 0, Math.PI * 2, 0, Math.PI * 0.6), cloak, g, 0, 1.83, -0.04);
  mk(new THREE.ConeGeometry(0.17, 0.5, 8), cloak, g, 0, 2.1, -0.2).rotation.x = -0.9;
  for (const sx of [-0.09, 0.09]) mk(new THREE.SphereGeometry(0.035, 6, 6), dark, g, sx, 1.83, 0.25);
  const staff = new THREE.Group(); staff.position.set(0.45, 0, 0.08); g.add(staff);
  mk(new THREE.CylinderGeometry(0.035, 0.035, 1.9, 6), wood, staff, 0, 0.95);
  mk(new THREE.SphereGeometry(0.15, 10, 8), glow, staff, 0, 1.98);
  const light = new THREE.PointLight(0xffc870, 8, 10, 2); light.position.y = 1.98; staff.add(light);
  scene.add(g);
  return { g, mats, legs, staff, tail };
}
const player = makeWanderer();
const P = { x: -86, z: 86, y: 0, vy: 0, onGround: true, face: Math.PI * 0.75, phase: 0 };

// ---------------------------------------------------------------- minions
const minionGeo = { body: new THREE.CylinderGeometry(0.3, 0.42, 0.75, 8), head: new THREE.SphereGeometry(0.26, 10, 8), visor: new THREE.BoxGeometry(0.32, 0.08, 0.06) };
const minionBody = [new THREE.MeshStandardMaterial({ color: 0x3a6ea8, roughness: 0.6 }), new THREE.MeshStandardMaterial({ color: 0xa83a48, roughness: 0.6 })];
const minionHead = new THREE.MeshStandardMaterial({ color: 0xd8d2c4, roughness: 0.6, flatShading: true });
const minions = [];
function spawnWave() {
  for (const key of Object.keys(LANES)) for (const team of [0, 1]) for (let k = 0; k < 4; k++) {
    const g = new THREE.Group();
    mk(minionGeo.body, minionBody[team], g, 0, 0.45);
    mk(minionGeo.head, minionHead, g, 0, 1.0);
    mk(minionGeo.visor, TEAM_MAT[team], g, 0, 1.02, 0.22);
    g.visible = false; scene.add(g);
    minions.push({ g, key, team, s: -k * 1.8 - 6, off: (k % 2 ? 0.9 : -0.9), speed: rr(4.2, 4.8), ph: rand() * 6 });
  }
}
function updateMinions(dt, t) {
  for (let i = minions.length - 1; i >= 0; i--) {
    const m = minions[i];
    m.s += m.speed * dt;
    const L = LANE_LEN[m.key];
    if (m.s > L) { scene.remove(m.g); minions.splice(i, 1); continue; }
    if (m.s < 0) continue;
    const pa = pointAlong(LANES[m.key], m.team ? L - m.s : m.s);
    const dx = m.team ? -pa.dx : pa.dx, dz = m.team ? -pa.dz : pa.dz;
    const x = pa.x - dz * m.off, z = pa.z + dx * m.off;
    m.g.visible = true;
    m.g.position.set(x, Math.max(heightAt(x, z), WATER_Y - 0.3) + Math.abs(Math.sin(t * 9 + m.ph)) * 0.08, z);
    m.g.rotation.y = Math.atan2(dx, dz);
  }
}
let nextWave = 2;

// ---------------------------------------------------------------- input & camera
const keys = {};
let camYaw = -Math.PI / 4, camPitch = 0.42, camDist = 11;
let mode = 'third'; // or 'top'
let topDist = 34;
let moveTarget = null;
let dragging = false, rightHeld = false, lastX = 0, lastY = 0;
const ray = new THREE.Raycaster(), ndc = new THREE.Vector2();

const marker = new THREE.Mesh(new THREE.RingGeometry(0.5, 0.75, 24), new THREE.MeshBasicMaterial({ color: 0x9fffb0, transparent: true, opacity: 0, depthWrite: false, side: THREE.DoubleSide }));
marker.rotation.x = -Math.PI / 2; scene.add(marker);
let markerT = 0;

function pickGround(ev) {
  ndc.set((ev.clientX / innerWidth) * 2 - 1, -(ev.clientY / innerHeight) * 2 + 1);
  ray.setFromCamera(ndc, camera);
  const hit = ray.intersectObject(terrain, false)[0];
  if (hit) {
    moveTarget = { x: hit.point.x, z: hit.point.z, stuck: 0 };
    marker.position.set(hit.point.x, Math.max(hit.point.y, WATER_Y) + 0.08, hit.point.z);
    markerT = 1;
  }
}

addEventListener('keydown', e => {
  keys[e.code] = true;
  if (['Space', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.code)) e.preventDefault();
  if (e.code === 'KeyC') mode = mode === 'third' ? 'top' : 'third';
  if (e.code === 'KeyH') document.getElementById('help').classList.toggle('hidden');
  if (e.code === 'KeyR') { P.x = -86; P.z = 86; moveTarget = null; }
});
addEventListener('keyup', e => { keys[e.code] = false; });
addEventListener('blur', () => { for (const k in keys) keys[k] = false; });
canvas.addEventListener('contextmenu', e => e.preventDefault());
canvas.addEventListener('pointerdown', e => {
  lastX = e.clientX; lastY = e.clientY;
  if (e.button === 0) dragging = true;
  if (e.button === 2) { rightHeld = true; pickGround(e); }
  canvas.setPointerCapture(e.pointerId);
});
canvas.addEventListener('pointermove', e => {
  const dx = e.clientX - lastX, dy = e.clientY - lastY; lastX = e.clientX; lastY = e.clientY;
  if (dragging && mode === 'third') { camYaw -= dx * 0.006; camPitch = clamp(camPitch + dy * 0.004, 0.08, 1.35); }
  if (rightHeld) pickGround(e);
});
canvas.addEventListener('pointerup', e => { if (e.button === 0) dragging = false; if (e.button === 2) rightHeld = false; });
canvas.addEventListener('wheel', e => {
  e.preventDefault();
  const f = Math.exp(e.deltaY * 0.0012);
  if (mode === 'third') camDist = clamp(camDist * f, 3.5, 45); else topDist = clamp(topDist * f, 14, 90);
}, { passive: false });
addEventListener('resize', () => {
  camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix();
  renderer.setSize(innerWidth, innerHeight);
});

// ---------------------------------------------------------------- minimap
const mm = document.getElementById('mm'), mctx = mm.getContext('2d');
const MS = mm.width / (HALF * 2);
const toMM = (x, z) => [(x + HALF) * MS, (z + HALF) * MS];
const mmBg = document.createElement('canvas'); mmBg.width = mm.width; mmBg.height = mm.height;
{
  const c = mmBg.getContext('2d');
  c.fillStyle = '#3f6b33'; c.fillRect(0, 0, mm.width, mm.height);
  c.strokeStyle = '#3d7fa8'; c.lineWidth = 15 * MS; c.lineCap = 'round';
  c.beginPath(); c.moveTo(...toMM(-96, -96)); c.lineTo(...toMM(96, 96)); c.stroke();
  for (const pt of PITS) { c.fillStyle = '#8b8f86'; c.beginPath(); c.arc(...toMM(...pt.p), 10 * MS, 0, Math.PI * 2); c.fill(); }
  c.strokeStyle = '#a88a58'; c.lineWidth = 9 * MS; c.lineJoin = 'round';
  for (const poly of Object.values(LANES)) { c.beginPath(); c.moveTo(...toMM(...poly[0])); for (const p of poly.slice(1)) c.lineTo(...toMM(...p)); c.stroke(); }
  c.fillStyle = '#1e3a1b';
  for (let j = 0; j < GRID; j++) for (let i = 0; i < GRID; i++) if (!open[j * GRID + i]) c.fillRect(i * CELL * MS, j * CELL * MS, CELL * MS + 0.5, CELL * MS + 0.5);
  BASES.forEach((b, k) => { c.fillStyle = k ? 'rgba(160,90,95,.55)' : 'rgba(90,130,170,.55)'; c.beginPath(); c.arc(...toMM(...b), 24 * MS, 0, Math.PI * 2); c.fill(); });
  c.fillStyle = 'rgba(230,255,240,.7)';
  for (const [x, z] of CAMPS) { c.beginPath(); c.arc(...toMM(x, z), 1.6 * MS, 0, Math.PI * 2); c.fill(); }
}
const css = c => '#' + c.toString(16).padStart(6, '0');
function drawMinimap() {
  mctx.drawImage(mmBg, 0, 0);
  for (const s of mapStructures) {
    const [u, v] = toMM(s.x, s.z), r = s.kind === 'core' ? 5 : s.kind === 'inhib' ? 3.5 : 3;
    mctx.fillStyle = css(TEAM_COL[s.team]); mctx.strokeStyle = '#0b0f16'; mctx.lineWidth = 1.5;
    mctx.beginPath(); mctx.rect(u - r * MS, v - r * MS, r * 2 * MS, r * 2 * MS); mctx.fill(); mctx.stroke();
  }
  for (const m of minions) if (m.g.visible) {
    mctx.fillStyle = m.team ? '#ff8b95' : '#8fd0ff';
    const [u, v] = toMM(m.g.position.x, m.g.position.z); mctx.fillRect(u - 2, v - 2, 4, 4);
  }
  const [u, v] = toMM(P.x, P.z);
  const yaw = mode === 'top' ? 0 : camYaw;
  const fx = -Math.sin(yaw), fz = -Math.cos(yaw);
  mctx.fillStyle = 'rgba(255,255,255,.14)';
  mctx.beginPath(); mctx.moveTo(u, v);
  const spread = 0.6, len = 32 * MS;
  for (const a of [-spread, spread]) {
    const c = Math.cos(a), s = Math.sin(a);
    mctx.lineTo(u + (fx * c - fz * s) * len, v + (fx * s + fz * c) * len);
  }
  mctx.closePath(); mctx.fill();
  mctx.fillStyle = '#fff6c8'; mctx.strokeStyle = '#000'; mctx.lineWidth = 2;
  mctx.beginPath(); mctx.arc(u, v, 6, 0, Math.PI * 2); mctx.fill(); mctx.stroke();
}
mm.addEventListener('pointerdown', e => {
  const r = mm.getBoundingClientRect();
  const x = (e.clientX - r.left) / r.width * HALF * 2 - HALF, z = (e.clientY - r.top) / r.height * HALF * 2 - HALF;
  if (!blocked(x, z)) { P.x = x; P.z = z; moveTarget = null; }
  else setStatus('Can’t blink into a wall', 1.5);
});

// ---------------------------------------------------------------- HUD
const areaEl = document.getElementById('area'), statusEl = document.getElementById('status');
let lastArea = '', statusTimer = 0;
function setStatus(txt, secs = 0) { statusEl.textContent = txt; statusTimer = secs; }

// ---------------------------------------------------------------- main loop
function tryMove(dx, dz) {
  const nx = P.x + dx, nz = P.z + dz;
  if (!blocked(nx, nz)) { P.x = nx; P.z = nz; return true; }
  if (!blocked(nx, P.z)) { P.x = nx; return true; }
  if (!blocked(P.x, nz)) { P.z = nz; return true; }
  return false;
}
function angleLerp(a, b, t) { let d = ((b - a + Math.PI) % (Math.PI * 2)) - Math.PI; if (d < -Math.PI) d += Math.PI * 2; return a + d * t; }

const clock = new THREE.Clock();
const camTarget = new THREE.Vector3(P.x, 0, P.z);
let elapsed = 0;
let camSmooth = camDist;

function frame() {
  const dt = Math.min(clock.getDelta(), 0.05);
  elapsed += dt;
  const t = elapsed;

  // camera rotation keys
  if (mode === 'third') { if (keys.KeyQ) camYaw += dt * 1.8; if (keys.KeyE) camYaw -= dt * 1.8; }
  const yaw = mode === 'top' ? 0 : camYaw;
  const fwdX = -Math.sin(yaw), fwdZ = -Math.cos(yaw), rightX = Math.cos(yaw), rightZ = -Math.sin(yaw);

  // movement intent
  let f = 0, r = 0;
  if (keys.KeyW || keys.ArrowUp) f += 1;
  if (keys.KeyS || keys.ArrowDown) f -= 1;
  if (keys.KeyD || keys.ArrowRight) r += 1;
  if (keys.KeyA || keys.ArrowLeft) r -= 1;
  let mx = fwdX * f + rightX * r, mz = fwdZ * f + rightZ * r;
  if (f || r) moveTarget = null;
  else if (moveTarget) {
    mx = moveTarget.x - P.x; mz = moveTarget.z - P.z;
    if (Math.hypot(mx, mz) < 0.35) { moveTarget = null; mx = mz = 0; }
  }
  const len = Math.hypot(mx, mz);
  const ground = groundAt(P.x, P.z);
  const inWater = ground < WATER_Y - 0.1;
  let speed = 0;
  if (len > 0) {
    mx /= len; mz /= len;
    speed = (keys.ShiftLeft || keys.ShiftRight ? 12 : 7) * (inWater && P.onGround ? 0.8 : 1);
    const moved = tryMove(mx * speed * dt, mz * speed * dt);
    if (!moved && moveTarget && (moveTarget.stuck += dt) > 0.4) moveTarget = null;
    if (!moved) speed = 0;
    P.face = angleLerp(P.face, Math.atan2(mx, mz), Math.min(1, dt * 12));
  }

  // jumping / gravity
  const gNow = groundAt(P.x, P.z);
  if (keys.Space && P.onGround) { P.vy = 7; P.onGround = false; }
  if (!P.onGround) {
    P.vy -= 20 * dt; P.y += P.vy * dt;
    if (P.y <= gNow) { P.y = gNow; P.onGround = true; P.vy = 0; }
  } else P.y = gNow;

  // animate wanderer
  P.phase += speed * dt * 1.5;
  const swing = speed > 0 && P.onGround ? Math.sin(P.phase) * 0.7 : 0;
  player.legs[0].rotation.x = swing; player.legs[1].rotation.x = -swing;
  player.staff.rotation.x = -swing * 0.25;
  player.tail.rotation.x = 0.3 + Math.min(speed, 12) * 0.06 + Math.sin(t * 8) * 0.05;
  player.g.position.set(P.x, P.y + (speed > 0 && P.onGround ? Math.abs(Math.cos(P.phase)) * 0.06 : 0), P.z);
  player.g.rotation.y = P.face;

  // brush hides you
  let inBrush = false;
  for (const [bx, bz] of BRUSH) if (Math.hypot(P.x - bx, P.z - bz) < 3.4) { inBrush = true; break; }
  const op = inBrush ? 0.45 : 1;
  for (const m of player.mats) m.opacity += (op - m.opacity) * Math.min(1, dt * 8);

  // camera
  camTarget.lerp(new THREE.Vector3(P.x, P.y + 1.4, P.z), Math.min(1, dt * 10));
  const pitch = mode === 'top' ? 1.0 : camPitch;
  let dist = mode === 'top' ? topDist : camDist;
  const ox = Math.sin(yaw) * Math.cos(pitch), oy = Math.sin(pitch), oz = Math.cos(yaw) * Math.cos(pitch);
  if (mode === 'third') {
    // Pull the camera in if the jungle canopy (walls + trees ~8 units tall) is in the way.
    for (let d = 1; d < dist; d += 0.4) {
      const x = camTarget.x + ox * d, z = camTarget.z + oz * d, y = camTarget.y + oy * d;
      if (!cellOpenAt(x, z) && y < heightAt(x, z) + 8.5) { dist = Math.max(2.2, d - 0.8); break; }
    }
  }
  camSmooth = dist < camSmooth ? dist : camSmooth + (dist - camSmooth) * Math.min(1, dt * 4);
  camera.position.set(camTarget.x + ox * camSmooth, camTarget.y + oy * camSmooth, camTarget.z + oz * camSmooth);
  camera.position.y = Math.max(camera.position.y, heightAt(camera.position.x, camera.position.z) + 0.6);
  camera.lookAt(camTarget);

  sun.target.position.set(P.x, 0, P.z);
  sun.position.set(P.x + SUN_OFF.x, SUN_OFF.y, P.z + SUN_OFF.z);

  // world animation
  windUniform.value = t;
  for (const fn of animated) fn(t, dt);
  if (t > nextWave) { spawnWave(); nextWave = t + 30; }
  updateMinions(dt, t);
  if (markerT > 0) { markerT -= dt * 1.5; marker.material.opacity = Math.max(0, markerT); marker.scale.setScalar(1 + (1 - markerT) * 0.6); }

  // HUD
  const area = areaName(P.x, P.z);
  if (area !== lastArea) { areaEl.textContent = area; lastArea = area; }
  if (statusTimer > 0) { statusTimer -= dt; if (statusTimer <= 0) statusEl.textContent = ''; }
  else statusEl.textContent = inBrush ? 'Hidden in brush' : inWater ? 'Wading' : '';

  drawMinimap();
  renderer.render(scene, camera);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
window.__rift = { P, keys, minions }; // handy for debugging in the console
