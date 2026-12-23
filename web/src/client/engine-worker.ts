/**
 * web/engine in a thread of its own, for an answer slow enough to hold up the page while a slider moves: the refund
 * reserve's two-year accrual runs FrankenPipelines' refund code 24 times, about 60 ms on a fast computer.
 */
import { Engine, Refused, type RefundInput, type RefundRow } from "./engine";

export interface Asked {
  id: string;
  /** Where the engine is: the page's own versioned address, so the browser's copy is used. */
  wasm: string;
  refund: RefundInput;
}
export type Answered = { id: string } & ({ rows: RefundRow[] } | { refused: { code: number | null; why: string } } | { failed: string });

const page = self as unknown as { postMessage(told: Answered): void; onmessage: ((e: MessageEvent<Asked>) => void) | null };
let engine: Promise<Engine> | undefined;

page.onmessage = async ({ data }) => {
  engine ??= fetch(data.wasm)
    .then((r) => {
      if (!r.ok) throw Error(`${data.wasm} answered ${r.status}`);
      return r.arrayBuffer();
    })
    .then((bytes) => Engine.fromBytes(bytes));
  let told: Answered;
  try {
    told = { id: data.id, rows: (await engine).refund(data.refund) };
  } catch (e) {
    told = e instanceof Refused ? { id: data.id, refused: { code: e.code, why: e.message } } : { id: data.id, failed: String(e) };
  }
  page.postMessage(told);
};
