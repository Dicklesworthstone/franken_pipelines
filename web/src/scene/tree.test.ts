import { describe, expect, test } from "bun:test";
import { envelope, leafArea, NAMES, SPECIES } from "./species";
import { grow, SPRAY } from "./tree";

describe("trees", () => {
  for (const name of NAMES) {
    const s = SPECIES[name];
    test(`${s.name} grows to its species' size`, () => {
      const t = grow(name, 3);
      const { height, crown, trunk } = t.stand;
      let [top, wide, breast] = [0, 0, 0];
      for (const c of t.strands) for (let i = 0; i < c.length; i += 4) top = Math.max(top, c[i + 1]!);
      // The crown's width: the mean of its spread over sixteen compass lines, as foresters measure it.
      for (let a = 0; a < 8; a++) {
        let [low, high] = [0, 0];
        for (let i = 0; i < t.sprays.length; i += SPRAY) {
          const d = t.sprays[i]! * Math.cos((a * Math.PI) / 8) + t.sprays[i + 2]! * Math.sin((a * Math.PI) / 8);
          [low, high] = [Math.min(low, d), Math.max(high, d)];
        }
        wide += (high - low) / 8;
      }
      const stem = t.strands[0]!;
      for (let i = 0; i < stem.length; i += 4) if (stem[i + 1]! <= 1.5) breast = stem[i + 3]! * 2;
      expect(Math.abs(top / height - 1)).toBeLessThan(0.08);
      expect(Math.abs((wide + s.leaf.spray.long) / crown - 1)).toBeLessThan(0.2);
      expect(Math.abs(breast / trunk - 1)).toBeLessThan(0.08);
    });
    test(`${s.name} carries its leaf area`, () => {
      const t = grow(name, 3);
      const area = (t.leaves * leafArea(s.leaf)) / ((Math.PI / 4) * t.stand.crown ** 2);
      expect(Math.abs(area - s.cover)).toBeLessThan(0.02 * s.cover);
      // The crown's skin is in the light and its heart is not.
      const [skin, heart]: [number[], number[]] = [[], []];
      for (let i = 0; i < t.sprays.length; i += SPRAY) {
        const up = (t.sprays[i + 1]! - t.stand.base) / (t.stand.height - t.stand.base);
        const out = Math.hypot(t.sprays[i]!, t.sprays[i + 2]!) / ((envelope(s, Math.min(0.95, Math.max(0.05, up))) * t.stand.crown) / 2);
        if (up > 0.9 || (up > 0.5 && out > 0.85)) skin.push(t.sprays[i + 8]!);
        // A redcedar carries nothing nearer its stem than this.
        else if (up > 0.15 && up < 0.6 && out < 0.6) heart.push(t.sprays[i + 8]!);
      }
      const mean = (part: number[]) => part.reduce((a, l) => a + l, 0) / part.length;
      expect(heart.length).toBeGreaterThan(20);
      expect(mean(skin)).toBeGreaterThan(1.4 * mean(heart));
    });
  }
  test("a branch is never thicker than the wood it grows from", () => {
    for (const name of NAMES) for (const c of grow(name, 5).strands) for (let i = 7; i < c.length; i += 4) expect(c[i]!).toBeLessThanOrEqual(c[i - 4]! * 1.02);
  });
  test("the same seed grows the same tree", () => {
    expect(grow("redOak", 9).sprays).toEqual(grow("redOak", 9).sprays);
    expect(grow("redOak", 9).sprays).not.toEqual(grow("redOak", 10).sprays);
  });
});
