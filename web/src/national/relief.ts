/**
 * The ground under the national map: hills shaded from Terrain Tiles on AWS, and close in the USGS photograph. The reader's
 * browser loads the few tiles in view. Each tile is square on the web's Mercator grid and is bent here to the map's own.
 */
import { mercator, unmercator } from "./ground";
import { albers, lonlat } from "./look";
import { linked, type View } from "./map";

type Kind = "terrain" | "photo";
const URLS: Record<Kind, (z: number, x: number, y: number) => string> = {
  terrain: (z, x, y) => `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`,
  photo: (z, x, y) => `https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/${z}/${y}/${x}`,
};
/** Pixels to a metre past which the ground is photographed rather than shaded. */
const CLOSE = 1 / 70;
const CELLS = 8;
/** Metres to a pixel at the equator, at zoom 0. */
const WHOLE = 156543.034;
const MOST = 260;

const VERTEX = `#version 300 es
precision highp float;
layout(location=0) in vec2 at;
layout(location=1) in vec2 share;
uniform vec2 centre;
uniform float scale;
uniform vec2 size;
out vec2 uv;
void main() {
  uv = share;
  gl_Position = vec4((at - centre) * scale * 2.0 / size, 0, 1);
}`;
const FRAGMENT = `#version 300 es
precision highp float;
precision highp sampler2D;
in vec2 uv;
uniform sampler2D tile;
uniform float photo;
/** Metres on the ground to a pixel of the tile. */
uniform float step_;
out vec4 ink;
float height(ivec2 p) {
  vec3 c = texelFetch(tile, clamp(p, ivec2(0), ivec2(255)), 0).rgb * 255.0;
  return c.r * 256.0 + c.g + c.b / 256.0 - 32768.0;
}
float smoothed(vec2 p) {
  vec2 q = p - 0.5, f = fract(q);
  ivec2 i = ivec2(floor(q));
  return mix(mix(height(i), height(i + ivec2(1, 0)), f.x), mix(height(i + ivec2(0, 1)), height(i + ivec2(1, 1)), f.x), f.y);
}
void main() {
  if (photo > 0.5) {
    vec3 c = texture(tile, uv).rgb;
    ink = vec4(mix(vec3(dot(c, vec3(0.3, 0.59, 0.11))), c, 0.8) * 0.62, 1);
    return;
  }
  vec2 p = uv * 256.0;
  // One-sided at the tile's own edge, where the next pixel belongs to another tile.
  vec2 lo = max(p - 1.0, vec2(0.5)), hi = min(p + 1.0, vec2(255.5));
  vec2 slope = vec2(smoothed(vec2(hi.x, p.y)) - smoothed(vec2(lo.x, p.y)), smoothed(vec2(p.x, hi.y)) - smoothed(vec2(p.x, lo.y))) / ((hi - lo) * step_);
  float h = smoothed(p);
  // Far out, a hill is a pixel or two wide and its slope is small, so it is raised to read at every scale.
  vec3 n = normalize(vec3(-slope * clamp(step_ / 90.0, 3.0, 22.0), 1.0));
  float light = clamp(dot(n, normalize(vec3(-0.55, -0.6, 0.62))), 0.0, 1.0);
  vec3 low = vec3(0.045, 0.103, 0.108), high = vec3(0.142, 0.146, 0.128);
  vec3 land = mix(low, high, smoothstep(100.0, 2800.0, h)) * (0.35 + 1.25 * light);
  ink = vec4(mix(vec3(0.016, 0.043, 0.051), land, smoothstep(-2.0, 4.0, h)), 1);
}`;

interface Tile {
  z: number;
  x: number;
  y: number;
  kind: Kind;
  texture?: WebGLTexture;
  vao?: WebGLVertexArrayObject;
  buffer?: WebGLBuffer;
  used: number;
  /** Tried and not to be had: off the edge of the survey, or no connection. */
  lost?: boolean;
}

export class Relief {
  private readonly program: WebGLProgram;
  private readonly where: Record<string, WebGLUniformLocation | null>;
  private readonly tiles = new Map<string, Tile>();
  private clock = 0;
  private loading = 0;
  private readonly wanted: Tile[] = [];

  constructor(private readonly gl: WebGL2RenderingContext, private readonly redraw: () => void) {
    this.program = linked(gl, VERTEX, FRAGMENT);
    this.where = Object.fromEntries(["centre", "scale", "size", "tile", "photo", "step_"].map((n) => [n, gl.getUniformLocation(this.program, n)]));
  }

  /** The tiles that cover the view, at the zoom that suits it. */
  static cover(view: View, width: number, height: number): { z: number; kind: Kind; tiles: [x: number, y: number][] } {
    const [, lat] = lonlat(view.x, view.y), kind: Kind = view.scale > CLOSE ? "photo" : "terrain";
    const fine = Math.log2(WHOLE * Math.cos((lat * Math.PI) / 180) * view.scale) + 0.35;
    const z = Math.max(3, Math.min(kind === "photo" ? 16 : 12, Math.round(fine))), n = 2 ** z;
    let [u0, v0, u1, v1] = [1, 1, 0, 0];
    for (let i = 0; i <= 6; i++)
      for (let j = 0; j <= 6; j++) {
        const [u, v] = mercator(...lonlat(view.x + ((i / 6 - 0.5) * width) / view.scale, view.y + ((j / 6 - 0.5) * height) / view.scale));
        if (Number.isNaN(u + v)) continue;
        [u0, v0, u1, v1] = [Math.min(u0, u), Math.min(v0, v), Math.max(u1, u), Math.max(v1, v)];
      }
    const tiles: [number, number][] = [];
    for (let x = Math.max(0, Math.floor(u0 * n)); x <= Math.min(n - 1, Math.floor(u1 * n)); x++) for (let y = Math.max(0, Math.floor(v0 * n)); y <= Math.min(n - 1, Math.floor(v1 * n)); y++) tiles.push([x, y]);
    return { z, kind, tiles };
  }

  draw(view: View, width: number, height: number) {
    const { gl, where: w } = this, { z, kind, tiles } = Relief.cover(view, width, height);
    if (tiles.length > 120) return;
    this.clock++;
    this.wanted.length = 0;
    const show = new Set<Tile>();
    for (const [x, y] of tiles) {
      const own = this.tile(kind, z, x, y);
      own.used = this.clock;
      if (own.texture) show.add(own);
      else {
        if (!own.lost) this.wanted.push(own);
        // Until it comes, whatever coarser tile is here already stands in for it: the same kind first, then the hills.
        for (const k of kind === "photo" ? (["photo", "terrain"] as const) : (["terrain"] as const)) {
          let up = 1;
          for (; up <= z - 3; up++) {
            const t = this.tiles.get(`${k}/${z - up}/${x >> up}/${y >> up}`);
            if (!t?.texture) continue;
            t.used = this.clock;
            show.add(t);
            break;
          }
          if (up <= z - 3) break;
        }
      }
    }
    // The middle of the view first.
    const [cu, cv] = mercator(...lonlat(view.x, view.y)), far = (t: Tile) => Math.hypot((t.x + 0.5) / 2 ** z - cu, (t.y + 0.5) / 2 ** z - cv);
    this.wanted.sort((a, b) => far(a) - far(b));
    this.fetch();
    gl.useProgram(this.program);
    gl.disable(gl.BLEND);
    gl.uniform2f(w.centre!, view.x, view.y);
    gl.uniform1f(w.scale!, view.scale);
    gl.uniform2f(w.size!, width, height);
    gl.uniform1i(w.tile!, 0);
    gl.activeTexture(gl.TEXTURE0);
    for (const t of [...show].sort((a, b) => (a.kind === b.kind ? a.z - b.z : a.kind === "terrain" ? -1 : 1))) {
      const [, lat] = unmercator(0.5, (t.y + 0.5) / 2 ** t.z);
      gl.uniform1f(w.photo!, Number(t.kind === "photo"));
      gl.uniform1f(w.step_!, (WHOLE * Math.cos((lat * Math.PI) / 180)) / 2 ** t.z);
      gl.bindTexture(gl.TEXTURE_2D, t.texture!);
      gl.bindVertexArray(t.vao!);
      gl.drawArrays(gl.TRIANGLES, 0, CELLS * CELLS * 6);
    }
    gl.bindVertexArray(null);
  }

  private tile(kind: Kind, z: number, x: number, y: number) {
    const key = `${kind}/${z}/${x}/${y}`, had = this.tiles.get(key);
    if (had) return had;
    const t: Tile = { kind, z, x, y, used: 0 };
    this.tiles.set(key, t);
    return t;
  }
  /** Loads what the last view wanted, eight at a time. A tile the reader has moved on from is never asked for. */
  private fetch() {
    while (this.loading < 8) {
      const t = this.wanted.shift();
      if (!t) return;
      if (t.lost || t.texture) continue;
      this.loading++;
      t.lost = true; // Until it arrives, so that no other frame asks again.
      fetch(URLS[t.kind](t.z, t.x, t.y))
        .then((r) => (r.ok ? r.blob() : Promise.reject(Error(String(r.status)))))
        .then((b) => createImageBitmap(b, { colorSpaceConversion: "none", premultiplyAlpha: "none" }))
        .then((image) => {
          this.load(t, image);
          image.close();
          this.redraw();
        })
        .catch(() => undefined)
        .finally(() => {
          this.loading--;
          this.fetch();
        });
    }
  }
  private load(t: Tile, image: ImageBitmap) {
    const { gl } = this;
    if (gl.isContextLost()) return;
    t.lost = false;
    t.texture = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, t.texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
    const filter = t.kind === "photo" ? gl.LINEAR : gl.NEAREST;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const n = 2 ** t.z, f = new Float32Array(CELLS * CELLS * 24);
    let k = 0;
    for (let i = 0; i < CELLS; i++)
      for (let j = 0; j < CELLS; j++)
        for (const [a, b] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]] as const) {
          const s = (i + a) / CELLS, r = (j + b) / CELLS;
          f.set(albers(...unmercator((t.x + s) / n, (t.y + r) / n)), k);
          f[k + 2] = s;
          f[k + 3] = r;
          k += 4;
        }
    t.vao = gl.createVertexArray()!;
    t.buffer = gl.createBuffer()!;
    gl.bindVertexArray(t.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, t.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, f, gl.STATIC_DRAW);
    for (const [at, offset] of [[0, 0], [1, 8]] as const) {
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 16, offset);
    }
    gl.bindVertexArray(null);
    this.forget();
  }
  /** Lets go of the tiles seen longest ago once there are many. */
  private forget() {
    const held = [...this.tiles].filter(([, t]) => t.texture);
    if (held.length <= MOST) return;
    held.sort(([, a], [, b]) => a.used - b.used);
    for (const [key, t] of held.slice(0, held.length - MOST + 40)) {
      if (t.used === this.clock) return;
      this.gl.deleteTexture(t.texture!);
      this.gl.deleteVertexArray(t.vao!);
      this.gl.deleteBuffer(t.buffer!);
      this.tiles.delete(key);
    }
  }
}
