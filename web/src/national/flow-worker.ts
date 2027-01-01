/** The network solver in a thread of its own: one step of the national network can take a good part of a second. */
import { fetched, flowFile, type FlowFile } from "./data";
import { FlowNet, painted, type Totals } from "./flow";
import type { Slam } from "./surge";

export type Asked =
  | { do: "open"; wasm: string; data: string }
  | { do: "step"; seconds: number }
  | { do: "shut"; run: number; shut: boolean }
  | { do: "stop"; place: number; off: boolean }
  | { do: "need"; scale: number }
  | { do: "friction"; lines: Float64Array }
  | { do: "wave"; room: Float64Array; places: number; pieces: number; marks: number; call: number }
  /** The average day of a month, by what it puts in at each place and the push of each joint across the border, or with nothing given, of the year. */
  | { do: "month"; put?: Float32Array; push?: Float32Array }
  | { do: "reset" };
export type Because = "open" | "step" | "reset" | "month";
export type Told =
  | { said: "state"; flows: Float64Array; pressures: Float64Array; served: Float64Array; working: Float64Array; over: Float64Array; flow: Float32Array; pressure: Float32Array; totals: Totals; ms: number; because: Because }
  | { said: "stopped"; place: number; count: number }
  | { said: "friction"; loss: Float64Array }
  | { said: "wave"; slam: Slam; call: number }
  | { said: "refused"; why: string; asked: Asked["do"] };

const page = self as unknown as { postMessage(told: Told, transfer?: Transferable[]): void; onmessage: ((e: MessageEvent<Asked>) => void) | null };
let file: FlowFile, net: FlowNet;

function state(ms: number, because: Because) {
  const flows = net.flows(), pressures = net.pressures(), served = net.served(), working = net.working(), over = net.over();
  const { flow, pressure } = painted(file, flows, pressures);
  page.postMessage({ said: "state", flows, pressures, served, working, over, flow, pressure, totals: net.totals(), ms, because }, [flows.buffer, pressures.buffer, served.buffer, working.buffer, over.buffer, flow.buffer, pressure.buffer]);
}

// One at a time and in order: a step must not begin before the line it follows is shut.
let queue = Promise.resolve();
page.onmessage = ({ data }) => {
  queue = queue.then(async () => {
    try {
      if (data.do === "open") {
        const [packed, wasm] = await Promise.all([
          fetched(data.data),
          fetch(data.wasm).then((r) => {
            if (!r.ok) throw Error(`${data.wasm.split("?")[0]} answered ${r.status}`);
            return r.arrayBuffer();
          }),
        ]);
        file = flowFile(packed);
        const from = performance.now();
        net = await FlowNet.open(wasm, file);
        return state(performance.now() - from, "open");
      }
      const from = performance.now();
      if (data.do === "step") {
        net.run(data.seconds);
        state(performance.now() - from, "step");
      } else if (data.do === "reset") {
        net.reset();
        state(performance.now() - from, "reset");
      } else if (data.do === "month") {
        net.load(data.put ?? file.arrays.put!, data.push);
        state(performance.now() - from, "month");
      } else if (data.do === "shut") net.shut(data.run, data.shut);
      else if (data.do === "need") net.need(data.scale);
      else if (data.do === "friction") page.postMessage({ said: "friction", loss: net.friction(data.lines) });
      else if (data.do === "wave") {
        const slam = net.wave(data.room, data.places, data.pieces, data.marks);
        page.postMessage({ said: "wave", slam, call: data.call }, [slam.film.buffer]);
      } else page.postMessage({ said: "stopped", place: data.place, count: net.stop(data.place, data.off) });
    } catch (e) {
      page.postMessage({ said: "refused", why: e instanceof Error ? e.message : String(e), asked: data.do });
    }
  });
};
