/** Registry text as the page prints it. Shared by the build and the terminal. */

/** A refusal's meaning without its pointers into the plan, and with "As 201" written out. */
export const plain = (meaning: string) =>
  meaning
    .replace(/^As 201, (?:state )?(.+)$/, (_, state: string) => `Using a value whose state forbids the use: ${state.replaceAll("_", " ")}`)
    .replace(/\s*\((?=[^()]*(?:\b[DK]-\w|§|INV-|KILL|ANTIGOAL|BD-\d|round \d|exit \d|F-\d|GATE|B3|Appendix|PR\d))[^()]*\)/g, "")
    .replace(/[;,] B3 \d+/g, "")
    .replace(/"([^"]+)"/g, "“$1”")
    .replace(/; includes Identity.*$/, "");

/** The catalogue's examples use a few real companies. The page shows stand-ins that parse the same way. */
const STANDINS: [RegExp, string][] = [
  [/Alliance Pipeline/g, "Example Pipeline"],
  [/ebb\.alliance/g, "ebb.example"],
  [/epping-/g, "spur-"],
  [/C001060/g, "C900001"],
  [/C000118/g, "C900002"],
  [/C000640/g, "C900003"],
];
export const unnamed = (text: string) => STANDINS.reduce((s, [from, to]) => s.replace(from, to), text);
