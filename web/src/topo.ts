/** Contour lines for the chapter openers, traced from smooth noise with marching squares. */
const hashed = (x: number, y: number) => {
  const s = Math.sin(x * 269.5 + y * 183.3) * 43758.5453;
  return s - Math.floor(s);
};
const noise = (x: number, y: number) => {
  const [i, j] = [Math.floor(x), Math.floor(y)];
  const ease = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
  const [u, v] = [ease(x - i), ease(y - j)];
  const top = hashed(i, j) + (hashed(i + 1, j) - hashed(i, j)) * u;
  const low = hashed(i, j + 1) + (hashed(i + 1, j + 1) - hashed(i, j + 1)) * u;
  return top + (low - top) * v;
};

/** Bending the coordinates first hides the grid that plain noise is built on. */
const height = (x: number, y: number) => {
  const u = x + 210 * (noise(x / 260 + 31, y / 260 + 7) - 0.5) + y * 0.32;
  const v = y + 190 * (noise(x / 240 + 3, y / 240 + 53) - 0.5) - x * 0.22;
  return noise(u / 330 + 40, v / 270 + 40) + 0.42 * noise(u / 150 + 70, v / 130 + 60);
};

export function topo(w = 1600, h = 760, step = 11) {
  const [nx, ny] = [Math.ceil(w / step) + 1, Math.ceil(h / step) + 1];
  const f = Array.from({ length: ny }, (_, j) => Array.from({ length: nx }, (_, i) => height(i * step, j * step)));
  const LEVELS = 17;
  let lines = "";
  for (let l = 1; l < LEVELS; l++) {
    const level = (l / LEVELS) * 1.42;
    // Each crossed cell edge is a node; cells link pairs of them, and links chain into lines.
    const links = new Map<string, string[]>();
    const spot = new Map<string, [number, number]>();
    const node = (i: number, j: number, across: boolean) => {
      const key = `${i},${j},${across ? 1 : 0}`;
      if (!spot.has(key)) {
        const a = f[j]![i]!;
        const b = across ? f[j]![i + 1]! : f[j + 1]![i]!;
        const t = (level - a) / (b - a);
        spot.set(key, across ? [(i + t) * step, j * step] : [i * step, (j + t) * step]);
      }
      return key;
    };
    const link = (a: string, b: string) => {
      links.set(a, [...(links.get(a) ?? []), b]);
      links.set(b, [...(links.get(b) ?? []), a]);
    };
    for (let j = 0; j < ny - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        const [a, b, c, d] = [f[j]![i]!, f[j]![i + 1]!, f[j + 1]![i + 1]!, f[j + 1]![i]!].map((v) => v > level);
        const cut: string[] = [];
        if (a !== b) cut.push(node(i, j, true));
        if (b !== c) cut.push(node(i + 1, j, false));
        if (c !== d) cut.push(node(i, j + 1, true));
        if (d !== a) cut.push(node(i, j, false));
        for (let k = 0; k + 1 < cut.length; k += 2) link(cut[k]!, cut[k + 1]!);
      }
    let path = "";
    const used = new Set<string>();
    // Open lines start from their ends; whatever is left is a closed loop.
    const starts = [...links.keys()].sort((p, q) => links.get(p)!.length - links.get(q)!.length);
    for (const first of starts) {
      if (used.has(first)) continue;
      const chain = [first];
      used.add(first);
      for (let at: string | undefined = first; at; ) {
        const next: string | undefined = links.get(at)!.find((n) => !used.has(n));
        if (next) {
          used.add(next);
          chain.push(next);
        }
        at = next;
      }
      if (chain.length < 6) continue;
      const pts = chain.map((k) => spot.get(k)!);
      const at = (x: number, y: number) => `${Math.round(x)} ${Math.round(y)}`;
      path += `M${at(...pts[0]!)}`;
      // Curves through midpoints keep the lines smooth at any size.
      for (let k = 1; k < pts.length - 1; k += 2) {
        const [p, q] = [pts[k]!, pts[k + 1]!];
        path += `Q${at(...p)} ${at((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)}`;
      }
      path += links.get(chain.at(-1)!)!.includes(first) ? "Z" : `L${at(...pts.at(-1)!)}`;
    }
    lines += `<path d="${path}" stroke-width="${l % 4 ? 1 : 1.9}" opacity="${l % 4 ? 0.62 : 1}"/>`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" fill="none" stroke="#fff">${lines}</svg>`;
}
