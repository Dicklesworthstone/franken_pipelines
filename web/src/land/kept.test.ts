import { expect, test } from "bun:test";
import { kept, once } from "./kept";

test("work is shared while it runs and once it is done", async () => {
  const store = new Map<string, Promise<number>>();
  let made = 0;
  const ask = () => kept(store, "a", async () => ++made);
  const [first, second] = await Promise.all([ask(), ask()]);
  expect([first, second, await ask(), made]).toEqual([1, 1, 1, 1]);
  // Another key is other work.
  expect(await kept(store, "b", async () => 7)).toBe(7);
});

test("a failed download is told to all who were waiting, then tried again", async () => {
  let tries = 0;
  const ask = once(async () => {
    if (++tries === 1) throw Error("503");
    return "model";
  });
  const told = await Promise.allSettled([ask(), ask()]);
  expect(told.map((t) => t.status)).toEqual(["rejected", "rejected"]);
  expect(tries).toBe(1);
  expect(await ask()).toBe("model");
  expect(await ask()).toBe("model");
  expect(tries).toBe(2);
});
