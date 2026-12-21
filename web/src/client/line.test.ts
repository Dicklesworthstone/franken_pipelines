import { expect, test } from "bun:test";
import { CELLS, Line } from "./line";

test("the line settles, and holds a steady flow", () => {
  const line = new Line();
  const before = line.psig(CELLS - 1);
  line.advance(24);
  expect(Math.abs(line.psig(CELLS - 1) - before)).toBeLessThan(0.5);
  expect(before).toBeGreaterThan(740);
  expect(before).toBeLessThan(840);
  expect(line.pack).toBeGreaterThan(550);
  expect(line.pack).toBeLessThan(800);
});

test("losing a station lowers delivery pressure over hours", () => {
  const line = new Line();
  const before = line.psig(CELLS - 1);
  line.tripped.add(2);
  line.advance(1);
  const early = line.psig(CELLS - 1);
  line.advance(48);
  const late = line.psig(CELLS - 1);
  expect(before - early).toBeLessThan(20);
  expect(before - late).toBeGreaterThan(200);
  expect(late).toBeGreaterThan(275);
  expect(line.delivered).toBeGreaterThan(890);
});

test("a steady segment follows the square law for friction", () => {
  const line = new Line();
  const [a, b] = [line.p[12]!, line.p[23]!]; // station 1's discharge to the cell before station 2
  const flow = (900 * 20_928) / 86_400; // kg/s
  const area = (Math.PI * 0.857 ** 2) / 4;
  const length = 11 * 5 * 1609.344;
  const drop = (0.009 * 123_900 * length * flow ** 2) / (0.857 * area ** 2);
  expect((a * a - b * b) / drop).toBeGreaterThan(0.95);
  expect((a * a - b * b) / drop).toBeLessThan(1.1);
});

test("asking for more than the line can carry cuts the delivery", () => {
  const line = new Line();
  line.demand = 1150;
  line.advance(200);
  expect(line.delivered).toBeLessThan(1150);
  expect(line.psig(CELLS - 1)).toBeGreaterThan(280);
  expect([...line.p].every(Number.isFinite)).toBe(true);
});

test("a frame with no time in it leaves the line as it was", () => {
  const line = new Line();
  const before = [...line.p];
  line.advance(0);
  expect([...line.p]).toEqual(before);
  line.advance(1);
  expect([...line.p].every(Number.isFinite)).toBe(true);
});
