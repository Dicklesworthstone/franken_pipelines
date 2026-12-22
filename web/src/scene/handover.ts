/**
 * Lets go of the page's own copy of a shape or a picture once the graphics card has it. Only for what never changes: a
 * shape or a picture handed over cannot be read or altered afterwards. A card that loses its memory cannot be given them
 * again, so the page goes back to its photographs then (src/client/world-worker.ts).
 */
import type { BufferGeometry, DataTexture, InterleavedBufferAttribute, TypedArray } from "three";

/** For one list of numbers: `numbers.onUpload(letGo)`. */
export function letGo(this: { array: TypedArray }) {
  this.array = new (this.array.constructor as new (n: number) => TypedArray)(0);
}

export function handOver<G extends BufferGeometry>(shape: G): G {
  // The renderer asks for its bounds when it first looks for it, which may be after the numbers are gone.
  if (!shape.boundingSphere) shape.computeBoundingSphere();
  for (const a of [...Object.values(shape.attributes), shape.index]) {
    if (!a) continue;
    ((a as InterleavedBufferAttribute).isInterleavedBufferAttribute ? (a as InterleavedBufferAttribute).data : (a as { onUpload(done: () => void): unknown })).onUpload(letGo);
  }
  return shape;
}

export function handOverPicture<T extends DataTexture>(picture: T): T {
  picture.onUpdate = () => {
    picture.image.data = new Uint8Array(0);
  };
  return picture;
}
