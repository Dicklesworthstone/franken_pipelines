/** The wind that moves the trees, solved in a thread of its own: starting it takes most of a second. */
import { unzipped } from "../land/unzip";
import { Machines, type Machine } from "../scene/machines";

/** First where the solver is and which of its channels the page wants, then how far to go on each time. */
export type WindAsked = { solver: string; names: string[] } | { seconds: number };

const page = self as unknown as { postMessage(now: Float32Array, transfer: Transferable[]): void; onmessage: ((e: MessageEvent<WindAsked>) => void) | null };
let wind: Machine, at: number[];

let queue = Promise.resolve();
page.onmessage = ({ data }) => {
  queue = queue.then(async () => {
    if ("solver" in data) {
      wind = (await Machines.from((await unzipped(data.solver)) as Uint8Array<ArrayBuffer>)).open("wind");
      at = data.names.map((name) => wind.index(name));
    } else wind.step(data.seconds);
    const now = Float32Array.from(at, (i) => wind.value(i));
    page.postMessage(now, [now.buffer]);
  });
  // Said aloud, so that the page hears of it as the worker's error.
  queue.catch((e) => setTimeout(() => { throw e; }));
};
