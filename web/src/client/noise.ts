/** Smooth value noise for the ground in both scenes. */
const hashed = (x: number, z: number) => {
  const s = Math.sin(x * 127.1 + z * 311.7) * 43758.5453;
  return s - Math.floor(s);
};
const between = (a: number, b: number, t: number) => a + (b - a) * t;
export const noise = (x: number, z: number) => {
  const [i, j] = [Math.floor(x), Math.floor(z)];
  const [u, v] = [x - i, z - j].map((t) => t * t * t * (t * (t * 6 - 15) + 10)) as [number, number];
  return between(between(hashed(i, j), hashed(i + 1, j), u), between(hashed(i, j + 1), hashed(i + 1, j + 1), u), v);
};
