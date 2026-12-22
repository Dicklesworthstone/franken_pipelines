/** Where the loading lanes' trench drains run, for the model that fills them and the paving that is left open for them. */

/** Half the width of paving a drain takes the place of, and how far past its channel's ends, in metres. */
export const DRAIN = { half: 0.3, end: 0.1 } as const;

/** The truck rack's drains: the middle of each lane, across the lane, and how far each runs either way along it. */
export const LANES = { drains: [0, 6.1], reach: 6 } as const;
