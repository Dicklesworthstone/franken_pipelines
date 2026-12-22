/**
 * Bark, as heights. Eight patterns, one for each habit in the species table, each on a tile that wraps: half a metre
 * round the trunk by a metre up it. Red is height from the bottom of a furrow to the face of a ridge, green tells one
 * plate from the next, blue is fine grain.
 */
import * as THREE from "three";
import { rng, tiled } from "./material";

export const BARK = { wide: 0.5, tall: 1 };
const SIZE = 256;

/** Distances to the nearest and second nearest of scattered points on a wrapping sheet, and which is nearest. */
function cells(across: number, up: number, seed: number, loose = 0.85) {
  const next = rng(seed);
  const pts = Array.from({ length: across * up }, () => [0.5 + (next() - 0.5) * loose, 0.5 + (next() - 0.5) * loose, next()] as const);
  return (u: number, v: number): [first: number, second: number, id: number, dx: number, dy: number] => {
    const [x, y] = [u * across, v * up];
    const [ix, iy] = [Math.floor(x), Math.floor(y)];
    let [a, b, id, ax, ay] = [9, 9, 0, 0, 0];
    for (let j = -1; j <= 1; j++)
      for (let i = -1; i <= 1; i++) {
        const p = pts[((((iy + j) % up) + up) % up) * across + ((((ix + i) % across) + across) % across)]!;
        const [dx, dy] = [x - (ix + i + p[0]), y - (iy + j + p[1])];
        const d = Math.hypot(dx, dy);
        if (d < a) [b, a, id, ax, ay] = [a, d, p[2], dx, dy];
        else if (d < b) b = d;
      }
    return [a, b, id, ax, ay];
  };
}
const step = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** All the patterns, as layers of one texture. */
export function bark(): THREE.DataArrayTexture {
  const wander = tiled(SIZE, 4, 4, 71);
  const other = tiled(SIZE, 5, 4, 83);
  const grain = tiled(SIZE, 24, 3, 97);
  const at = (f: Float32Array, u: number, v: number) => f[(Math.floor((((v % 1) + 1) % 1) * SIZE) % SIZE) * SIZE + (Math.floor((((u % 1) + 1) % 1) * SIZE) % SIZE)]!;
  const oak = cells(13, 4, 5);
  const maple = cells(11, 6, 7);
  const flakes = cells(18, 36, 11);
  const chips = cells(9, 15, 13);
  const hemlock = cells(12, 12, 17);
  const scales = cells(18, 34, 19);
  const pine = cells(11, 9, 23, 0.75);
  type Made = [height: number, plate: number];
  const kinds: ((u: number, v: number) => Made)[] = [
    // Red oak: long flat-topped ridges, smooth enough to shine, between dark furrows.
    (u, v) => {
      const [a, b, id] = oak(u + (at(wander, u, v) - 0.5) * 0.16 + (at(grain, u, v * 0.5) - 0.5) * 0.02, v + (at(other, u, v) - 0.5) * 0.3);
      return [step(0.02, 0.34, b - a) * (0.86 + 0.14 * at(grain, u, v * 0.25)), id];
    },
    // Maples: long plates that lift along one side.
    (u, v) => {
      const [a, b, id, dx] = maple(u + (at(wander, u, v) - 0.5) * 0.14 + (at(grain, u, v * 0.5) - 0.5) * 0.02, v + (at(other, u, v) - 0.5) * 0.25);
      return [step(0.0, 0.16, b - a) * (0.62 + 0.42 * step(-0.6, 0.6, dx)), id];
    },
    // Black cherry: small dark flakes with their edges turned up, like burnt potato chips.
    (u, v) => {
      const [a, b, id] = flakes(u + (at(wander, u, v) - 0.5) * 0.05, v + (at(other, u, v) - 0.5) * 0.04);
      return [step(0, 0.1, b - a) * (0.45 + 0.35 * id + 0.35 * step(0.15, 0.62, a)), id];
    },
    // Sweet birch: smooth, ruled across with short raised pores, breaking into plates with age.
    (u, v) => {
      const [a, b, id] = chips(u + (at(wander, u, v) - 0.5) * 0.06, v + (at(other, u, v) - 0.5) * 0.05);
      const pore = step(0.66, 0.8, at(grain, u * 0.35, v * 3)) * step(0.45, 0.6, at(other, u * 2, v * 7));
      return [step(0, 0.07, b - a) * (0.72 + 0.18 * id) + 0.12 * pore, id];
    },
    // Tulip tree: ridges that part and meet again round long diamonds.
    (u, v) => {
      const w = (at(wander, u, v) - 0.5) * 1.5;
      const [p, q] = [Math.abs(Math.sin(Math.PI * (5 * u + 3 * v + w))), Math.abs(Math.sin(Math.PI * (5 * u - 3 * v + w * 0.7)))];
      return [step(0.18, 0.72, Math.min(p, q) + 0.12 * at(grain, u, v * 0.3)), at(other, u, v)];
    },
    // Hemlock: broad ridges covered in scales.
    (u, v) => {
      const [a, b, id] = hemlock(u + (at(wander, u, v) - 0.5) * 0.08, v + (at(other, u, v) - 0.5) * 0.08);
      const [c, d, small] = scales(u, v);
      return [step(0, 0.22, b - a) * (0.6 + 0.25 * small) * (0.8 + 0.2 * step(0, 0.15, d - c)), id];
    },
    // White pine: long blocks, broken across, with deep furrows between.
    (u, v) => {
      const [a, b, id] = pine(u + (at(wander, u, v) - 0.5) * 0.12 + (at(grain, u, v) - 0.5) * 0.02, v + (at(other, u, v) - 0.5) * 0.12);
      return [step(0.03, 0.3, b - a) * (0.75 + 0.25 * at(grain, u * 0.5, v * 0.5)), id];
    },
    // Redcedar: long fibrous strips that peel.
    (u, v) => {
      const s = at(grain, u * 1.5 + (at(wander, u, v) - 0.5) * 0.06, v * 0.09);
      return [step(0.2, 0.8, s) * 0.8 + 0.2 * at(grain, u * 3, v * 0.2), at(other, u * 2, v * 0.25)];
    },
  ];
  const data = new Uint8Array(SIZE * SIZE * 4 * kinds.length);
  kinds.forEach((kind, layer) => {
    for (let j = 0; j < SIZE; j++)
      for (let i = 0; i < SIZE; i++) {
        const [h, plate] = kind(i / SIZE, j / SIZE);
        const o = ((layer * SIZE + j) * SIZE + i) * 4;
        data[o] = Math.round(255 * Math.min(1, Math.max(0, h)));
        data[o + 1] = Math.round(255 * plate);
        data[o + 2] = Math.round(255 * grain[j * SIZE + i]!);
        data[o + 3] = 255;
      }
  });
  const t = new THREE.DataArrayTexture(data, SIZE, SIZE, kinds.length);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  t.needsUpdate = true;
  return t;
}
