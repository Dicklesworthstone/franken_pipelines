/** Reads a baked model (src/models/finish.ts) into three.js geometry, one mesh for each paint on each piece. */
import { MeshoptDecoder } from "meshoptimizer/decoder";
import * as THREE from "three";
import { unzipped } from "../land/unzip";
import { handOver } from "./handover";
import { material, type Material } from "./material";

type Chunk = [at: number, length: number];
export interface PieceFile {
  name: string;
  low: [number, number, number];
  span: number;
  vertices: number;
  indices: number;
  groups: [paint: Material, start: number, count: number][];
  place: Chunk;
  turned: Chunk;
  wear: Chunk;
  index: Chunk;
}
export interface ModelFile {
  name: string;
  marks: Record<string, [number, number, number]>;
  pieces: PieceFile[];
  /** For a room, the most light any corner carries; `wear` holds each one's share. */
  lit?: number;
}

export interface Model {
  marks: Record<string, THREE.Vector3>;
  /** The geometry of a piece, with one group for each paint, and the paints in the same order. */
  piece(name: string): { geometry: THREE.BufferGeometry; paints: Material[] };
  /** A new mesh of a piece, sharing its geometry. */
  mesh(name: string): THREE.Mesh;
  /** Many copies of a piece in one draw. */
  copies(name: string, count: number): THREE.InstancedMesh;
  names: string[];
}

function unpack(file: Uint8Array, base: number, p: PieceFile): THREE.BufferGeometry {
  const read = ([at, length]: Chunk) => file.subarray(base + at, base + at + length);
  const place = new Uint16Array(p.vertices * 4);
  const turned = new Int16Array(p.vertices * 2);
  const wear = new Uint8Array(p.vertices * 4);
  const index = new Uint32Array(p.indices);
  MeshoptDecoder.decodeVertexBuffer(new Uint8Array(place.buffer), p.vertices, 8, read(p.place));
  MeshoptDecoder.decodeVertexBuffer(new Uint8Array(turned.buffer), p.vertices, 4, read(p.turned));
  MeshoptDecoder.decodeVertexBuffer(wear, p.vertices, 4, read(p.wear));
  MeshoptDecoder.decodeIndexBuffer(new Uint8Array(index.buffer), p.indices, 4, read(p.index));
  const [position, normal] = [new Float32Array(p.vertices * 3), new Int16Array(p.vertices * 4)];
  const step = p.span / 65535;
  for (let i = 0; i < p.vertices; i++) {
    for (let k = 0; k < 3; k++) position[i * 3 + k] = p.low[k]! + place[i * 4 + k]! * step;
    let [x, y] = [turned[i * 2]! / 32767, turned[i * 2 + 1]! / 32767];
    const z = 1 - Math.abs(x) - Math.abs(y);
    if (z < 0) [x, y] = [(1 - Math.abs(y)) * (Math.sign(x) || 1), (1 - Math.abs(x)) * (Math.sign(y) || 1)];
    const l = 32767 / Math.hypot(x, y, z);
    normal.set([Math.round(x * l), Math.round(y * l), Math.round(z * l)], i * 4);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(position, 3));
  g.setAttribute("normal", new THREE.BufferAttribute(normal, 4, true));
  g.setAttribute("wear", new THREE.BufferAttribute(wear, 4, true));
  g.setIndex(new THREE.BufferAttribute(p.vertices > 65535 ? index : Uint16Array.from(index), 1));
  p.groups.forEach(([, start, count], i) => g.addGroup(start, count, i));
  g.computeBoundingBox();
  return handOver(g);
}

/** Builds a model from its file. Pieces unpack when first asked for. */
export async function model(file: Uint8Array): Promise<Model> {
  await MeshoptDecoder.ready;
  const head = new DataView(file.buffer, file.byteOffset).getUint32(0, true);
  const about = JSON.parse(new TextDecoder().decode(file.subarray(4, 4 + head))) as ModelFile;
  const base = Math.ceil((4 + head) / 4) * 4;
  const paint = (name: Material) => material(name, about.lit);
  const made = new Map<string, { geometry: THREE.BufferGeometry; paints: Material[] }>();
  const piece = (name: string) => {
    let one = made.get(name);
    if (!one) {
      const p = about.pieces.find((q) => q.name === name);
      if (!p) throw new Error(`The model ${about.name} has no piece called ${name}`);
      made.set(name, (one = { geometry: unpack(file, base, p), paints: p.groups.map(([paint]) => paint) }));
    }
    return one;
  };
  return {
    names: about.pieces.map((p) => p.name),
    marks: Object.fromEntries(Object.entries(about.marks).map(([k, v]) => [k, new THREE.Vector3(...v)])),
    piece,
    mesh(name) {
      const { geometry, paints } = piece(name);
      const mesh = new THREE.Mesh(geometry, paints.map(paint));
      mesh.name = name;
      mesh.castShadow = mesh.receiveShadow = true;
      return mesh;
    },
    copies(name, count) {
      const { geometry, paints } = piece(name);
      const mesh = new THREE.InstancedMesh(geometry, paints.map(paint), count);
      mesh.name = name;
      mesh.castShadow = mesh.receiveShadow = true;
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      return mesh;
    },
  };
}
/** A model by name, as src/models/bake.ts wrote it. */
export const fetchModel = async (name: string): Promise<Model> => model(await unzipped(`/media/models/${name}.bin.gz`));
