/**
 * Where a truck's driver sits and what the hands hold, for the model and for the page. Metres in the tractor's frame:
 * x forwards from the middle of the drive tandem, y up from the road, z to the driver's right.
 *
 * The wheel is an 18 in one, tilted towards the driver. A heavy truck's steering box and column turn the road wheels
 * about one degree for every 18 of the steering wheel.
 */
export const CAB = {
  seat: { at: [3.02, 1.74, -0.5], floor: 1.26 },
  wheel: { at: [3.47, 2.06, -0.5], r: 0.2286, rim: 0.0165, tilt: 0.66 },
  ratio: 18,
} as const;
