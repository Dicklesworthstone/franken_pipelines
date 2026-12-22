/**
 * Light in a closed room, worked out once when its model is baked. Every corner of every surface asks each lamp panel how
 * much of it can be seen, then takes the light that the other surfaces send on, over and over until little is left.
 * Values are radiosity over pi: a white surface shows as this times its colour, in the lamps' own unit.
 */
import type { Rays } from "./finish";

export interface Lit {
  /** Corner places and the way they face, three numbers each. */
  at: Float32Array;
  facing: Float32Array;
  /** How far off its surface each corner's light is looked for, in metres. */
  off: Float32Array;
  /** For each triangle the rays can meet, its three corners in the list above, or -1 where it is only in the way. */
  corners: Int32Array;
  /** For each such triangle, how much light it sends on (0 to 1) and gives of its own. */
  sends: Float32Array;
  glows: Float32Array;
}
const FAN = 128;
const BOUNCES = 6;
/** A corner has something lying against it when most of what it faces is nearer than this, in metres. */
const AGAINST = 0.05;

/** `lamps` are triangles of glowing panel, nine numbers each. */
export function gather(rays: Rays, room: Lit, lamps: Float32Array): Float32Array {
  const count = room.at.length / 3;
  const direct = new Float32Array(count);
  const met = new Int32Array(count * FAN).fill(-1);
  const where = new Float32Array(count * FAN * 2);
  const covered = new Uint8Array(count);
  const spots: { p: [number, number, number]; n: [number, number, number]; share: number }[] = [];
  for (let l = 0; l < lamps.length; l += 9) {
    const [a, b, c] = [0, 3, 6].map((k) => [lamps[l + k]!, lamps[l + k + 1]!, lamps[l + k + 2]!]) as [number[], number[], number[]];
    const [e, f] = [b.map((v, k) => v - a[k]!), c.map((v, k) => v - a[k]!)];
    const n = [e[1]! * f[2]! - e[2]! * f[1]!, e[2]! * f[0]! - e[0]! * f[2]!, e[0]! * f[1]! - e[1]! * f[0]!];
    const twice = Math.hypot(...n);
    for (const [u, v] of [[0.6, 0.2], [0.2, 0.6]] as const) spots.push({ p: [0, 1, 2].map((k) => a[k]! + e[k]! * u + f[k]! * v) as [number, number, number], n: n.map((v) => v / twice) as [number, number, number], share: twice / 2 / 2 });
  }
  const fan = Array.from({ length: FAN }, (_, i) => {
    const [u, a] = [(i + 0.5) / FAN, i * 2.399_963];
    return [Math.sqrt(u) * Math.cos(a), Math.sqrt(1 - u), Math.sqrt(u) * Math.sin(a)] as const;
  });
  const glow = Math.max(...room.glows);
  for (let c = 0; c < count; c++) {
    const [nx, ny, nz] = [room.facing[c * 3]!, room.facing[c * 3 + 1]!, room.facing[c * 3 + 2]!];
    // Something may stand closer than that, and the light behind it is not this corner's.
    let off = room.off[c]!;
    if (off > 2e-3) off = Math.min(off, Math.max(2e-3, rays.first(room.at[c * 3]! + nx * 2e-3, room.at[c * 3 + 1]! + ny * 2e-3, room.at[c * 3 + 2]! + nz * 2e-3, nx, ny, nz, off * 2) * 0.5));
    const [ox, oy, oz] = [room.at[c * 3]! + nx * off, room.at[c * 3 + 1]! + ny * off, room.at[c * 3 + 2]! + nz * off];
    let sum = 0;
    for (const s of spots) {
      const [dx, dy, dz] = [s.p[0] - ox, s.p[1] - oy, s.p[2] - oz];
      const d2 = dx * dx + dy * dy + dz * dz;
      const d = Math.sqrt(d2);
      const here = (dx * nx + dy * ny + dz * nz) / d;
      const there = -(dx * s.n[0] + dy * s.n[1] + dz * s.n[2]) / d;
      if (here <= 0 || there <= 0) continue;
      if (rays.first(ox, oy, oz, dx / d, dy / d, dz / d, d - 4e-3) < d - 4e-3) continue;
      // A lamp very near a wall would otherwise count for more than the whole sky.
      sum += (here * there * s.share) / Math.max(d2, s.share);
    }
    direct[c] = (sum * glow) / Math.PI;
    const s = Math.sign(nz) || 1;
    const a = -1 / (s + nz);
    const b = nx * ny * a;
    const [tx, ty, tz] = [1 + s * nx * nx * a, s * b, -s * nx];
    const [bx, by, bz] = [b, s + ny * ny * a, -ny];
    let against = 0;
    fan.forEach(([u, v, w], i) => {
      const reach = rays.first(ox, oy, oz, tx * u + nx * v + bx * w, ty * u + ny * v + by * w, tz * u + nz * v + bz * w, 40);
      if (reach < AGAINST) against++;
      if (reach >= 40) return;
      const k = c * FAN + i;
      met[k] = rays.met;
      where[k * 2] = rays.u;
      where[k * 2 + 1] = rays.v;
    });
    if (against > FAN * 0.85) covered[c] = 1;
  }
  let light = direct.slice();
  for (let bounce = 0; bounce < BOUNCES; bounce++) {
    const next = direct.slice();
    for (let c = 0; c < count; c++) {
      let sum = 0;
      for (let k = c * FAN; k < (c + 1) * FAN; k++) {
        const t = met[k]!;
        if (t < 0 || room.corners[t * 3]! < 0 || room.glows[t]!) continue;
        const [u, v] = [where[k * 2]!, where[k * 2 + 1]!];
        sum += room.sends[t]! * (light[room.corners[t * 3]!]! * (1 - u - v) + light[room.corners[t * 3 + 1]!]! * u + light[room.corners[t * 3 + 2]!]! * v);
      }
      next[c]! += sum / FAN;
    }
    light = next;
  }
  // Nobody sees a corner that something lies against, but its dark would run out over the open part of its triangles. It
  // takes the light of the corners round it instead, from the open ones inward.
  for (let ring = 0; ring < 60; ring++) {
    const [sum, from] = [new Float32Array(count), new Uint16Array(count)];
    for (let k = 0; k < room.corners.length; k += 3) {
      const three = [room.corners[k]!, room.corners[k + 1]!, room.corners[k + 2]!];
      if (three.some((c) => c < 0)) continue;
      for (const c of three) if (covered[c]) for (const o of three) if (!covered[o]) ((sum[c]! += light[o]!), from[c]!++);
    }
    let left = 0;
    for (let c = 0; c < count; c++)
      if (from[c]) ((light[c] = sum[c]! / from[c]!), (covered[c] = 0));
      else left += covered[c]!;
    if (!left) break;
  }
  return light;
}
