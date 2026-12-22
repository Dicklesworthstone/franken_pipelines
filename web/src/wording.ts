/** Registry text as the page prints it. Shared by the build and the terminal. */

/** A refusal's meaning without its pointers into the plan, and with "As 201" written out. */
export const plain = (meaning: string) =>
  meaning
    .replace(/^As 201, (?:state )?(.+)$/, (_, state: string) => `Using a value whose state forbids the use: ${state.replaceAll("_", " ")}`)
    .replace(/\s*\((?=[^()]*(?:\b[DK]-\w|§|INV-|KILL|ANTIGOAL|BD-\d|round \d|exit \d|F-\d|GATE|B3|Appendix|PR\d))[^()]*\)/g, "")
    .replace(/[;,] B3 \d+/g, "")
    .replace(/"([^"]+)"/g, "“$1”")
    .replace(/; includes Identity.*$/, "");
