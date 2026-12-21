import { afterEach, beforeEach, expect, test } from "bun:test";
import { loop } from "./lib";

/** The three browser pieces `loop` stands on, driven by hand. */
let see: (...onScreen: boolean[]) => void;
let queue: Map<number, FrameRequestCallback>;
const frame = () => {
  const due = [...queue.values()];
  queue.clear();
  for (const f of due) f(performance.now());
};
const names = ["IntersectionObserver", "requestAnimationFrame", "cancelAnimationFrame", "document"] as const;
const before = names.map((n) => Object.getOwnPropertyDescriptor(globalThis, n));

beforeEach(() => {
  queue = new Map();
  let id = 0;
  const fakes = {
    IntersectionObserver: class {
      constructor(tell: (entries: { isIntersecting: boolean }[]) => void) {
        see = (...onScreen) => tell(onScreen.map((isIntersecting) => ({ isIntersecting })));
      }
      observe() {}
    },
    requestAnimationFrame: (f: FrameRequestCallback) => (queue.set(++id, f), id),
    cancelAnimationFrame: (n: number) => queue.delete(n),
    document: { hidden: false, addEventListener() {} },
  };
  for (const n of names) Object.defineProperty(globalThis, n, { value: fakes[n], configurable: true, writable: true });
});
afterEach(() => {
  names.forEach((n, i) => (before[i] ? Object.defineProperty(globalThis, n, before[i]) : Reflect.deleteProperty(globalThis, n)));
});

test("a figure draws on screen and rests off it", () => {
  let drawn = 0;
  loop({} as Element, () => drawn++, true);
  frame();
  expect(drawn).toBe(0);
  see(true);
  frame();
  frame();
  expect(drawn).toBe(2);
  see(false);
  frame();
  expect(drawn).toBe(2);
});

test("a figure that leaves and comes back between two frames keeps drawing", () => {
  let drawn = 0;
  loop({} as Element, () => drawn++, true);
  see(true);
  frame();
  see(false, true);
  frame();
  expect(drawn).toBe(2);
  see(true, false);
  frame();
  expect(drawn).toBe(2);
});
