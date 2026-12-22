/**
 * Leaves. Every species' spray is built leaf by leaf, each blade cut to its own outline, folded along its midrib and set
 * on the twig as that species sets them; the sprays are then photographed from above into one sheet, which the trees'
 * foliage is drawn with. The sheet keeps tone, a number for each leaf, wood or leaf, cover and the way each leaf faces;
 * the colour is added per tree, so one sheet serves June and October.
 */
import * as THREE from "three";
import { rng } from "./material";
import { NAMES, SPECIES, type Leaf, type Name } from "./species";

/** Two sprays of each species, side by side. */
export const SHEET = { across: 6, down: 3 };
export const cellOf = (name: Name, which: number) => {
  const i = NAMES.indexOf(name) * 2 + which;
  return { u: (i % SHEET.across) / SHEET.across, v: Math.floor(i / SHEET.across) / SHEET.down };
};
/** A cell shows a square this many metres a side, with the spray's twig running up its middle. */
export const spanOf = ({ spray }: Leaf) => Math.max(spray.long, spray.wide) * 1.06;

type P3 = [number, number, number];
class Build {
  readonly place: number[] = [];
  readonly facing: number[] = [];
  /** Way across and along the blade, a number for the leaf, and 1 for wood. */
  readonly what: number[] = [];
  readonly index: number[] = [];

  /** Sets a flat outline in space: stalk end at `at`, pointing `turn` radians from straight up the spray. */
  leaf(outline: readonly (readonly [number, number])[], faces: number[], long: number, at: P3, turn: number, o: { tip: number; roll: number; fold: number; curl: number; chance: number }) {
    const first = this.place.length / 3;
    const [ct, st, cp, sp, cr, sr] = [Math.cos(turn), Math.sin(turn), Math.cos(o.tip), Math.sin(o.tip), Math.cos(o.roll), Math.sin(o.roll)];
    const spin = ([x, y, z]: P3): P3 => {
      // Roll about the midrib, tip up or down, then turn in the plane.
      const [x1, z1] = [x * cr + z * sr, -x * sr + z * cr];
      const [y2, z2] = [y * cp - z1 * sp, y * sp + z1 * cp];
      return [x1 * ct + y2 * st, -x1 * st + y2 * ct, z2];
    };
    for (const [x, y] of outline) {
      const p = spin([x * long, y * long, (Math.abs(x) * o.fold - y * y * o.curl) * long]);
      const n = spin([-Math.sign(x) * o.fold, 2 * y * o.curl, 1]);
      const l = Math.hypot(...n);
      this.place.push(at[0] + p[0], at[1] + p[1], at[2] + p[2]);
      this.facing.push(n[0] / l, n[1] / l, n[2] / l);
      this.what.push(x, y, o.chance, 0);
    }
    for (const f of faces) this.index.push(first + f);
  }
  /** A twig or stalk, lying in the plane. */
  twig(a: P3, b: P3, r0: number, r1: number) {
    const first = this.place.length / 3;
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const l = Math.hypot(dx, dy) || 1;
    const [nx, ny] = [-dy / l, dx / l];
    for (const [p, r] of [[a, r0], [b, r1]] as const)
      for (const s of [-1, 0, 1]) {
        this.place.push(p[0] + nx * r * s, p[1] + ny * r * s, p[2] + (s ? 0 : r));
        this.facing.push(nx * s * 0.9, ny * s * 0.9, s ? 0.44 : 1);
        this.what.push(s, 0, 0.5, 1);
      }
    this.index.push(first, first + 1, first + 3, first + 1, first + 4, first + 3, first + 1, first + 2, first + 4, first + 2, first + 5, first + 4);
  }
}

function spray(leaf: Leaf, seed: number): Build {
  const b = new Build();
  const next = rng(seed);
  const vary = (a: number, c: number) => a + (c - a) * next();
  const { leaves, long, wide, set } = leaf.spray;
  const outline = leaf.outline;
  const faces = THREE.ShapeUtils.triangulateShape(outline.map(([x, y]) => new THREE.Vector2(x, y)), []).flat();
  const put = (at: P3, turn: number, size: number, o: { tip?: number; roll?: number } = {}) => {
    const reach = leaf.stalk * size;
    const to: P3 = [at[0] + Math.sin(turn) * reach, at[1] + Math.cos(turn) * reach, at[2] + reach * 0.15];
    if (leaf.stalk > 0.01) b.twig(at, to, 0.0011, 0.0009);
    b.leaf(outline, faces, leaf.long * size, to, turn + vary(-0.12, 0.12), { tip: o.tip ?? vary(-0.45, 0.25), roll: o.roll ?? vary(-0.5, 0.5), fold: vary(0.08, 0.3), curl: vary(0.02, 0.2), chance: next() });
  };
  /** Runs a shoot out and says where along it each leaf sits. */
  const shoot = (at: P3, turn: number, length: number, r: number, bow = 0): ((t: number) => { p: P3; turn: number }) => {
    const n = 6;
    const pts: P3[] = [at];
    let a = turn;
    for (let i = 0; i < n; i++) {
      const p = pts[i]!;
      pts.push([p[0] + (Math.sin(a) * length) / n, p[1] + (Math.cos(a) * length) / n, p[2] + 0.002]);
      b.twig(p, pts[i + 1]!, r * (1 - (0.75 * i) / n), r * (1 - (0.75 * (i + 1)) / n));
      a += bow / n + vary(-0.05, 0.05);
    }
    return (t) => {
      const k = Math.min(n - 1, Math.floor(t * n));
      const f = t * n - k;
      const [p, q] = [pts[k]!, pts[k + 1]!];
      return { p: [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f, p[2] + (q[2] - p[2]) * f], turn: Math.atan2(q[0] - p[0], q[1] - p[1]) };
    };
  };

  if (set === "alternate" || set === "opposite") {
    // A leading shoot and its side shoots share the leaves by length.
    const inner = long - leaf.long * 0.75 - leaf.stalk * 0.5;
    const shoots = [{ at: shoot([0, 0, 0], vary(-0.08, 0.08), inner, 0.0032, vary(-0.25, 0.25)), long: inner }];
    const sides = leaves > 20 ? 4 : 2;
    for (let i = 0; i < sides; i++) {
      const { p, turn } = shoots[0]!.at(0.18 + (0.55 * (i + (set === "opposite" ? 0 : vary(0, 0.6)))) / sides);
      const length = Math.max(0.06, wide / 2 - leaf.long * 0.85) * vary(0.75, 1.1) * (1 - 0.12 * i);
      shoots.push({ at: shoot(p, turn + (i % 2 ? 1 : -1) * vary(0.7, 0.95), length, 0.0022, (i % 2 ? -1 : 1) * 0.35), long: length });
    }
    const whole = shoots.reduce((a, s) => a + s.long, 0);
    let left = leaves;
    shoots.forEach((s, k) => {
      const mine = k === shoots.length - 1 ? left : Math.round((leaves * s.long) / whole);
      left -= mine;
      const pairs = set === "opposite" ? Math.ceil(mine / 2) : mine;
      for (let i = 0; i < mine; i++) {
        const node = set === "opposite" ? Math.floor(i / 2) : i;
        // Leaves crowd towards the end of a shoot, and one closes it.
        const t = Math.min(0.999, (k ? 0.25 : 0.12) + (k ? 0.75 : 0.88) * ((node + 1) / pairs) ** 0.75);
        const { p, turn } = s.at(t);
        const end = i >= mine - 1;
        const side = i % 2 ? 1 : -1;
        // Maples set each pair square to the last, so every other pair lies nearer the twig's own line.
        const out = end ? vary(-0.2, 0.2) : side * (set === "opposite" && node % 2 ? vary(0.25, 0.6) : vary(0.75, 1.25));
        put([p[0], p[1], p[2] + 0.004 * node + (set === "opposite" && node % 2 ? 0.015 : 0)], turn + out, vary(0.74, 1.08) * (0.82 + 0.18 * t));
      }
    });
  } else if (set === "tufted") {
    // Bundles of five soft needles, brushed forward round the last year or two of each shoot.
    const shoots = [{ at: shoot([0, 0, 0], 0, long * 0.8, 0.0045), share: 0.4 }];
    for (let i = 0; i < 5; i++) {
      const { p, turn } = shoots[0]!.at(0.12 + 0.16 * i);
      shoots.push({ at: shoot(p, turn + (i % 2 ? 1 : -1) * vary(0.5, 0.8), wide * vary(0.36, 0.5) * (1 - 0.1 * i), 0.003, (i % 2 ? -1 : 1) * 0.45), share: 0.12 });
    }
    for (const s of shoots)
      for (let i = 0; i < Math.round((leaves * s.share) / 5); i++) {
        const { p, turn } = s.at(vary(0.06, 1) ** 0.8);
        const [lean, round] = [vary(0.3, 0.95), next() * Math.PI * 2];
        const chance = next();
        for (let k = 0; k < 5; k++) {
          const [side, up] = [Math.sin(round) * lean + vary(-0.1, 0.1), Math.cos(round) * lean + vary(-0.1, 0.1)];
          b.leaf(outline, faces, leaf.long * vary(0.85, 1.12), [p[0], p[1], p[2] + 0.003], turn + side, { tip: up * 0.8, roll: 0, fold: 0, curl: 0.12, chance });
        }
      }
  } else if (set === "flat") {
    // Needles in two ranks along every twig, the twigs themselves in two ranks: hemlock's flat lace.
    const twigs: { at: ReturnType<typeof shoot>; long: number }[] = [];
    const main = shoot([0, 0, 0], 0, long * 0.96, 0.0028, vary(-0.2, 0.2));
    twigs.push({ at: main, long: long * 0.96 });
    for (let i = 0; i < 17; i++) {
      const t = 0.05 + 0.88 * (i / 17);
      const { p, turn } = main(t);
      const side = i % 2 ? 1 : -1;
      const length = (wide / 2) * 1.18 * Math.sin(Math.PI * Math.min(0.98, t * 0.62 + 0.3)) * vary(0.8, 1.05);
      const arm = shoot(p, turn + side * vary(0.8, 1.0), length, 0.0014, -side * 0.35);
      twigs.push({ at: arm, long: length });
      for (let k = 0; k < Math.floor(length / 0.045); k++) {
        const q = arm(0.12 + (0.8 * k * 0.045) / length);
        const s = k % 2 ? 1 : -1;
        const small = Math.max(0.018, (length * (1 - (k * 0.045) / length) * 0.42) * vary(0.7, 1.1));
        twigs.push({ at: shoot(q.p, q.turn + s * vary(0.75, 0.95), small, 0.0009, -s * 0.2), long: small });
      }
    }
    const whole = twigs.reduce((a, t) => a + t.long, 0);
    for (const t of twigs) {
      const n = Math.round((leaves * t.long) / whole);
      for (let i = 0; i < n; i++) {
        const { p, turn } = t.at((i + 0.5) / n);
        const side = i % 2 ? 1 : -1;
        b.leaf(outline, faces, leaf.long * vary(0.75, 1.15), [p[0], p[1], p[2] + vary(0, 0.002)], turn + side * vary(1.0, 1.35), { tip: vary(-0.2, 0.2), roll: 0, fold: 0, curl: 0, chance: next() });
      }
    }
  } else {
    // Redcedar's twigs are cords of overlapping scales, forking and forking again.
    const cords: { at: ReturnType<typeof shoot>; long: number }[] = [];
    const fork = (p: P3, turn: number, length: number, depth: number) => {
      const at = shoot(p, turn, length, 0.0022 / (depth + 1), vary(-0.25, 0.25));
      cords.push({ at, long: length });
      if (depth > 2) return;
      const n = depth ? 5 : 11;
      for (let i = 0; i < n; i++) {
        const q = at(0.1 + (0.86 * (i + vary(0, 0.5))) / n);
        fork(q.p, q.turn + (i % 2 ? 1 : -1) * vary(0.45, 0.75), length * (depth ? 0.42 : 0.4 - 0.016 * i) * vary(0.8, 1.15), depth + 1);
      }
    };
    fork([0, 0, 0], 0, long * 0.9, 0);
    const whole = cords.reduce((a, t) => a + t.long, 0);
    for (const c of cords) {
      const n = Math.max(2, Math.round((leaves * c.long) / whole));
      for (let i = 0; i < n; i++) {
        const { p, turn } = c.at((i + 0.5) / n);
        b.leaf(outline, faces, leaf.long * 1.5, [p[0], p[1], p[2] + 0.001], turn + (i % 2 ? 1 : -1) * vary(0.2, 0.42), { tip: 0.1, roll: (i % 2 ? 1 : -1) * 0.5, fold: 0, curl: 0, chance: next() });
      }
    }
  }
  return b;
}

const VEINS = { feather: 1, palm: 2, none: 0 } as const;

export interface Sheet {
  tone: THREE.Texture;
  facing: THREE.Texture;
}
/** Photographs every species' sprays. `cell` is the side of one in pixels. */
export function sheet(renderer: THREE.WebGLRenderer, cell = 512): Sheet {
  const target = new THREE.WebGLRenderTarget(cell * SHEET.across, cell * SHEET.down, {
    count: 2,
    samples: 4,
    generateMipmaps: true,
    minFilter: THREE.LinearMipmapLinearFilter,
    magFilter: THREE.LinearFilter,
    anisotropy: 4,
  });
  const scene = new THREE.Scene();
  const material = new THREE.ShaderMaterial({
    glslVersion: THREE.GLSL3,
    side: THREE.DoubleSide,
    uniforms: { veins: { value: 0 } },
    vertexShader: `in vec4 what;
out vec4 vWhat;
out vec3 vFace;
void main() {
  vWhat = what;
  vFace = normal;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`,
    fragmentShader: `layout(location = 0) out vec4 tone;
layout(location = 1) out vec4 facing;
uniform float veins;
in vec4 vWhat;
in vec3 vFace;
float line(float d, float w) { return 1.0 - smoothstep(w, w * 2.2, abs(d)); }
void main() {
  float x = abs(vWhat.x), y = vWhat.y;
  float rib = 0.0;
  if (veins > 1.5) {
    // Palm veins run from the stalk to each lobe.
    vec2 p = vec2(x, y - 0.05);
    rib = line(p.x, 0.009);
    rib = max(rib, line(dot(p, vec2(0.62, -0.785)), 0.008) * step(0.0, p.y));
    rib = max(rib, line(dot(p, vec2(0.1, -0.995)), 0.007));
  } else if (veins > 0.5) {
    rib = max(line(x, 0.010), 0.75 * line(fract((y - x * 0.85) * 8.5) - 0.5, 0.055));
  }
  rib *= 1.0 - vWhat.w;
  // A blade is darker near the midrib and where it cups.
  float shade = mix(0.72 + 0.28 * smoothstep(0.0, 0.3, x) - 0.10 * (1.0 - y), 0.55, vWhat.w);
  tone = vec4(clamp(shade * (0.82 + 0.3 * vWhat.z) + rib * 0.22, 0.0, 1.0), vWhat.z, vWhat.w, 1.0);
  facing = vec4(normalize(vFace) * (vFace.z < 0.0 ? -1.0 : 1.0) * 0.5 + 0.5, 1.0);
}`,
  });
  const meshes = NAMES.flatMap((name) =>
    [0, 1].map((which) => {
      const leaf = SPECIES[name].leaf;
      const b = spray(leaf, NAMES.indexOf(name) * 31 + which * 977 + 5);
      const g = new THREE.BufferGeometry();
      g.setAttribute("position", new THREE.Float32BufferAttribute(b.place, 3));
      g.setAttribute("normal", new THREE.Float32BufferAttribute(b.facing, 3));
      g.setAttribute("what", new THREE.Float32BufferAttribute(b.what, 4));
      g.setIndex(b.index);
      const mesh = new THREE.Mesh(g, material);
      mesh.frustumCulled = false;
      return { mesh, span: spanOf(leaf), veins: VEINS[leaf.veins], cell: cellOf(name, which) };
    }),
  );
  const before = { target: renderer.getRenderTarget(), clear: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(), auto: renderer.autoClear, shadows: renderer.shadowMap.autoUpdate };
  renderer.setRenderTarget(target);
  renderer.setClearColor(new THREE.Color(0.5, 0.5, 0.5), 0);
  renderer.clear();
  renderer.autoClear = false;
  meshes.forEach(({ mesh, span, veins, cell: at }, i) => {
    const eye = new THREE.OrthographicCamera(-span / 2, span / 2, span * 0.985, -span * 0.015, 0.1, 4);
    eye.position.z = 2;
    material.uniforms.veins!.value = veins;
    material.uniformsNeedUpdate = true;
    scene.add(mesh);
    target.viewport.set(Math.round(at.u * target.width), Math.round(at.v * target.height), cell, cell);
    target.scissor.copy(target.viewport);
    target.scissorTest = true;
    renderer.setRenderTarget(target);
    // Mipmaps are made when a render ends; only the last one matters.
    for (const t of target.textures) t.generateMipmaps = i === meshes.length - 1;
    renderer.render(scene, eye);
    scene.remove(mesh);
    mesh.geometry.dispose();
  });
  renderer.setRenderTarget(before.target);
  renderer.setClearColor(before.clear, before.alpha);
  renderer.autoClear = before.auto;
  material.dispose();
  return { tone: target.textures[0]!, facing: target.textures[1]! };
}
