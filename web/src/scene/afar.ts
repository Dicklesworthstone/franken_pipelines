/**
 * Reads what src/models/afar.ts baked: the company's places and the buildings round them as they are seen from the air,
 * and the vehicles between them. Each corner has its own colour, so one paint does for all of it.
 */
import { MeshoptDecoder } from "meshoptimizer/decoder";
import * as THREE from "three";
import { unzipped } from "../land/unzip";
import { handOver } from "./handover";

export interface AfarPiece {
  name: string;
  low: number[];
  span: number[];
  vertices: number;
  indices: number;
  /** Bytes each: places, then the way corners face with their colours, then the faces. */
  parts: number[];
}
export interface AfarFile {
  pieces: AfarPiece[];
  marks: Record<string, [number, number, number]>;
}

export class Afar {
  readonly marks: Record<string, THREE.Vector3>;
  readonly material: THREE.MeshStandardMaterial;
  private readonly made = new Map<string, THREE.BufferGeometry>();
  private readonly starts = new Map<string, { piece: AfarPiece; at: number }>();
  /** `given` lets the graphics card have the shapes for good; the opening map keeps them, so that it can come back from a lost card. */
  constructor(
    private readonly file: Uint8Array,
    private readonly given: boolean,
  ) {
    const head = new DataView(file.buffer, file.byteOffset).getUint32(0, true);
    const about = JSON.parse(new TextDecoder().decode(file.subarray(4, 4 + head))) as AfarFile;
    let at = 4 + head;
    for (const piece of about.pieces) {
      this.starts.set(piece.name, { piece, at });
      at += piece.parts.reduce((s, n) => s + n, 0);
    }
    this.marks = Object.fromEntries(Object.entries(about.marks).map(([k, v]) => [k, new THREE.Vector3(...v)]));
    this.material = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.72, metalness: 0 });
    // Colours are kept as square roots, which holds dark ones apart in eight bits.
    this.material.onBeforeCompile = (s) => {
      s.vertexShader = s.vertexShader.replace("#include <color_vertex>", "#include <color_vertex>\nvColor.rgb = color.rgb * color.rgb;\n#ifdef USE_INSTANCING_COLOR\nvColor.rgb *= instanceColor.rgb;\n#endif");
    };
    this.material.customProgramCacheKey = () => "afar";
  }
  private geometry(name: string): THREE.BufferGeometry {
    let g = this.made.get(name);
    if (g) return g;
    const found = this.starts.get(name);
    if (!found) throw new Error(`Nothing called ${name} was baked for a view from the air`);
    const { piece: p } = found;
    let { at } = found;
    const [place, look, index] = [new Uint8Array(p.vertices * 8), new Uint8Array(p.vertices * 8), new Uint32Array(p.indices)];
    const take = (n: number) => this.file.subarray(at, (at += n));
    MeshoptDecoder.decodeVertexBuffer(place, p.vertices, 8, take(p.parts[0]!));
    MeshoptDecoder.decodeVertexBuffer(look, p.vertices, 8, take(p.parts[1]!));
    MeshoptDecoder.decodeIndexBuffer(new Uint8Array(index.buffer), p.indices, 4, take(p.parts[2]!));
    const steps = new Uint16Array(place.buffer);
    const position = new Float32Array(p.vertices * 3);
    for (let i = 0; i < p.vertices; i++) for (let k = 0; k < 3; k++) position[i * 3 + k] = p.low[k]! + (steps[i * 4 + k]! / 65535) * p.span[k]!;
    g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(position, 3));
    g.setAttribute("normal", new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(new Int8Array(look.buffer), 8), 3, 0, true));
    g.setAttribute("color", new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(look, 8), 3, 4, true));
    g.setIndex(new THREE.BufferAttribute(p.vertices > 65535 ? index : Uint16Array.from(index), 1));
    g.computeBoundingSphere();
    this.made.set(name, this.given ? handOver(g) : g);
    return g;
  }
  mesh(name: string): THREE.Mesh {
    const mesh = new THREE.Mesh(this.geometry(name), this.material);
    mesh.name = name;
    mesh.castShadow = mesh.receiveShadow = true;
    return mesh;
  }
  copies(name: string, count: number): THREE.InstancedMesh {
    const mesh = new THREE.InstancedMesh(this.geometry(name), this.material, count);
    mesh.name = name;
    mesh.castShadow = mesh.receiveShadow = true;
    mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    return mesh;
  }
}

export async function fetchAfar(url = "/media/models/valley.bin.gz", given = false): Promise<Afar> {
  const [file] = await Promise.all([unzipped(url), MeshoptDecoder.ready]);
  return new Afar(file, given);
}
