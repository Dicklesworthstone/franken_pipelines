/** Rubber hoses that hang, bend and follow whatever they are screwed to. */
import * as THREE from "three";
import { material } from "./material";

const TAU = Math.PI * 2;

/** One end of a hose: where it is, and the way the hose leaves it. */
export interface End {
  at: THREE.Vector3;
  way: THREE.Vector3;
}
/** What a hose may come to lie against: level ground or a deck, a round boss across its way, and plates to its two sides. */
export interface Rest {
  ground?: number;
  /** The boss's middle in x and y, and its radius. */
  over?: readonly [number, number, number];
  /** The plates' faces, in z. */
  between?: readonly [number, number];
}
/**
 * A rubber hose, hung between two fittings: a chain of links that keep their length, pulled down by their weight and kept
 * from kinking by the hose's own stiffness, stepped at 240 Hz.
 */
export class Hose {
  private static readonly ROUND = 12;
  /** Rings of skin drawn for each link, on a curve through the joints. */
  private static readonly FINE = 3;
  private readonly now: Float64Array;
  private readonly was: Float64Array;
  private readonly link: number;
  private readonly line: Float64Array;
  readonly mesh: THREE.Mesh;
  private left = 0;
  private quiet = 0;
  constructor(
    into: THREE.Object3D,
    long: number,
    private readonly thick: number,
    private readonly on: Rest = {},
    private readonly links = 26,
  ) {
    const n = links + 1;
    this.link = long / links;
    this.now = new Float64Array(n * 3);
    this.was = new Float64Array(n * 3);
    const g = new THREE.BufferGeometry();
    const k = Hose.ROUND + 1;
    const rings = links * Hose.FINE + 1;
    this.line = new Float64Array(rings * 3);
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(rings * k * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("normal", new THREE.BufferAttribute(new Float32Array(rings * k * 3), 3).setUsage(THREE.DynamicDrawUsage));
    g.setAttribute("wear", new THREE.BufferAttribute(new Uint8Array(rings * k * 4), 4, true));
    const index: number[] = [];
    for (let i = 0; i + 1 < rings; i++) for (let j = 0; j + 1 < k; j++) index.push(i * k + j, (i + 1) * k + j, i * k + j + 1, i * k + j + 1, (i + 1) * k + j, (i + 1) * k + j + 1);
    g.setIndex(index);
    this.mesh = new THREE.Mesh(g, material("rubber"));
    this.mesh.castShadow = this.mesh.receiveShadow = true;
    this.mesh.frustumCulled = false;
    into.add(this.mesh);
  }
  /** Lays the hose on a straight line between its ends, from which it falls into place. */
  lay(from: End, to: End) {
    const n = this.links;
    // Bowed the way its ends point, so that it falls to the side it is meant to.
    const bow = from.way.clone().add(to.way).normalize().multiplyScalar(0.3);
    for (let i = 0; i <= n; i++) {
      const t = i / n;
      for (let a = 0; a < 3; a++) this.now[i * 3 + a] = this.was[i * 3 + a] = from.at.getComponent(a) * (1 - t) + to.at.getComponent(a) * t + Math.sin(Math.PI * t) * bow.getComponent(a);
    }
    this.quiet = 0;
    this.step(3, from, to);
  }
  /** Moves the hose on by `dt` with its ends where they are now. */
  step(dt: number, { at: from, way: head }: End, { at: to, way: tail }: End) {
    const n = this.links;
    const { now, was, link } = this;
    const h = 1 / 240;
    const pin = () => {
      for (let i = 0; i < 2; i++) {
        for (let a = 0; a < 3; a++) {
          now[i * 3 + a] = from.getComponent(a) + head.getComponent(a) * i * link;
          now[(n - i) * 3 + a] = to.getComponent(a) + tail.getComponent(a) * i * link;
        }
      }
    };
    // A hose at rest with its ends still needs no work.
    const moved = Math.hypot(now[n * 3]! - to.x, now[n * 3 + 1]! - to.y, now[n * 3 + 2]! - to.z) + Math.hypot(now[0]! - from.x, now[1]! - from.y, now[2]! - from.z);
    if (moved > 1e-5) this.quiet = 0;
    if (this.quiet > 3) return;
    this.left = Math.min(this.left + dt, 4);
    while (this.left >= h) {
      this.left -= h;
      this.quiet += h;
      for (let i = 2; i < n - 1; i++)
        for (let a = 0; a < 3; a++) {
          const k = i * 3 + a;
          const go = (now[k]! - was[k]!) * 0.992;
          was[k] = now[k]!;
          now[k] = now[k]! + go - (a === 1 ? 9.81 * h * h : 0);
        }
      pin();
      for (let turn = 0; turn < 14; turn++) {
        // Bending: each joint gives way until its pull matches the hose's stiffness (4 in rubber, bend radius 0.35 m).
        for (let i = 1; i < n; i++)
          for (let a = 0; a < 3; a++) {
            const k = i * 3 + a;
            const off = (now[k - 3]! + now[k + 3]!) / 2 - now[k]!;
            now[k] = now[k]! + off * 0.16;
            now[k - 3] = now[k - 3]! - off * 0.08;
            now[k + 3] = now[k + 3]! - off * 0.08;
          }
        for (let i = 0; i < n; i++) {
          const [p, q] = [i * 3, i * 3 + 3];
          const [x, y, z] = [now[q]! - now[p]!, now[q + 1]! - now[p + 1]!, now[q + 2]! - now[p + 2]!];
          const d = Math.hypot(x, y, z) || 1e-9;
          const by = (0.5 * (d - link)) / d;
          now[p] = now[p]! + x * by;
          now[p + 1] = now[p + 1]! + y * by;
          now[p + 2] = now[p + 2]! + z * by;
          now[q] = now[q]! - x * by;
          now[q + 1] = now[q + 1]! - y * by;
          now[q + 2] = now[q + 2]! - z * by;
        }
        pin();
      }
      const { ground, over, between } = this.on;
      if (over) {
        const [x, y, r] = over;
        for (let i = 2; i < n - 1; i++) {
          const [dx, dy] = [now[i * 3]! - x, now[i * 3 + 1]! - y];
          const d = Math.hypot(dx, dy) || 1e-9;
          const out = r + this.thick - d;
          if (out > 0) {
            now[i * 3] = now[i * 3]! + (dx / d) * out;
            now[i * 3 + 1] = now[i * 3 + 1]! + (dy / d) * out;
          }
        }
      }
      if (ground !== undefined) for (let i = 2; i < n - 1; i++) now[i * 3 + 1] = Math.max(now[i * 3 + 1]!, ground + this.thick);
      if (between) for (let i = 2; i < n - 1; i++) now[i * 3 + 2] = Math.min(between[1] - this.thick, Math.max(between[0] + this.thick, now[i * 3 + 2]!));
    }
    this.skin();
  }
  private skin() {
    const { now, thick, line } = this;
    const [n, k] = [this.links * Hose.FINE, Hose.ROUND];
    // A Catmull-Rom curve through the joints.
    for (let i = 0; i <= n; i++) {
      const at = Math.min(this.links - 1, Math.floor(i / Hose.FINE));
      const u = i / Hose.FINE - at;
      const [p, q, r, s] = [Math.max(0, at - 1) * 3, at * 3, (at + 1) * 3, Math.min(this.links, at + 2) * 3];
      for (let a = 0; a < 3; a++) {
        const [b, c, d, e] = [now[p + a]!, now[q + a]!, now[r + a]!, now[s + a]!];
        line[i * 3 + a] = 0.5 * (2 * c + (d - b) * u + (2 * b - 5 * c + 4 * d - e) * u * u + (3 * c - b - 3 * d + e) * u * u * u);
      }
    }
    const place = this.mesh.geometry.attributes.position as THREE.BufferAttribute;
    const normal = this.mesh.geometry.attributes.normal as THREE.BufferAttribute;
    const [t, u, w, p] = [new THREE.Vector3(), new THREE.Vector3(1, 0, 0), new THREE.Vector3(), new THREE.Vector3()];
    if (Math.abs(now[3]! - now[0]!) > 0.8 * this.link) u.set(0, 0, 1);
    for (let i = 0; i <= n; i++) {
      const [a, b] = [Math.max(0, i - 1) * 3, Math.min(n, i + 1) * 3];
      t.set(line[b]! - line[a]!, line[b + 1]! - line[a + 1]!, line[b + 2]! - line[a + 2]!).normalize();
      // Carried along the hose, so that its skin does not twist.
      u.addScaledVector(t, -u.dot(t)).normalize();
      w.crossVectors(t, u);
      p.fromArray(line, i * 3);
      for (let j = 0; j <= k; j++) {
        const [c, s] = [Math.cos((j * TAU) / k), Math.sin((j * TAU) / k)];
        const o = i * (k + 1) + j;
        const [x, y, z] = [u.x * c + w.x * s, u.y * c + w.y * s, u.z * c + w.z * s];
        place.setXYZ(o, p.x + x * thick, p.y + y * thick, p.z + z * thick);
        normal.setXYZ(o, x, y, z);
      }
    }
    place.needsUpdate = normal.needsUpdate = true;
  }
}
