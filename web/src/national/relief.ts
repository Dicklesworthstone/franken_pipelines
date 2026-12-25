/**
 * The ground under the national map: photographs from space and from aeroplanes, by the USGS, under the shade of the hills,
 * worked out from Terrain Tiles on AWS. The reader's browser loads the few tiles in view. Each tile is square on the web's
 * Mercator grid and is bent here to the map's own.
 */
import { mercator, unmercator } from "./ground";
import { albers, lonlat } from "./look";
import { linked, type Box, type View } from "./map";

type Kind = "terrain" | "photo";
const URLS: Record<Kind, (z: number, x: number, y: number) => string> = {
  terrain: (z, x, y) => `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`,
  photo: (z, x, y) => `https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/${z}/${y}/${x}`,
};
/** The finest zoom each has, and for photographs the finest that shows the whole world. Past it the open sea is left clear or black, and Canada and Mexico white. */
const FINEST: Record<Kind, number> = { terrain: 12, photo: 16 }, EVERYWHERE = 8;
const CELLS = 8;
/** Metres to a pixel at the equator, at zoom 0. */
const WHOLE = 156543.034;
/** The most tiles of a kind one view may take, and the most kept. */
export const VIEW = 120;
const MOST = 320;

/** How strong the hills' shade is at a scale in pixels to a metre. Close in, the photographs have the sun's own. */
export const shade = (scale: number) => 0.9 * Math.max(0, Math.min(1, Math.log(1 / 45 / scale) / Math.log(200 / 45)));
/** How bright a photograph is laid. The world's are dark; those from aeroplanes are not, and lie under many lines until the map is close. */
export const bright = (z: number) => (z <= EVERYWHERE ? 0.52 : Math.min(0.62, 0.42 + 0.05 * (z - EVERYWHERE - 1)));

/** Whether a photograph has nothing in it, or gaps (clear, black or white), from the colours of points spread over it: red, green, blue and alpha, 0 to 255. */
export function blank(points: Uint8ClampedArray): "all" | "some" | "none" {
  let none = 0;
  for (let i = 0; i < points.length; i += 4) {
    const least = Math.min(points[i]!, points[i + 1]!, points[i + 2]!), most = Math.max(points[i]!, points[i + 1]!, points[i + 2]!);
    if (points[i + 3]! < 128 || most <= 2 || least >= 253) none++;
  }
  // A white roof or a black pond is a point or two.
  return none * 4 === points.length ? "all" : none > points.length / 100 ? "some" : "none";
}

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
/** 0 for the land's plain colour, 1 for a photograph, 2 for the shade of the hills. */
uniform int kind;
/** How strong the shade is, or how bright the photograph. */
uniform float much;
/** Whether it was taken from an aeroplane, through haze that greys and blues it. */
uniform bool hazy;
/** Whether the photograph has places left out. */
uniform bool gaps;
out vec4 ink;
const vec3 SEA = vec3(0.016, 0.043, 0.051);
float seen(vec2 at) {
  vec4 c = texture(tile, at);
  return smoothstep(0.5, 1.0, c.a) * smoothstep(0.01, 0.04, max(c.r, max(c.g, c.b))) * (1.0 - smoothstep(0.96, 0.985, min(c.r, min(c.g, c.b))));
}
void main() {
  if (kind == 1) {
    vec3 c = texture(tile, uv).rgb;
    float there = 1.0;
    // A pixel in from the edge of a gap, where the photograph is mixed with what is not there.
    if (gaps) for (int i = 0; i < 4; i++) there = min(there, seen(uv + vec2(i % 2 * 2 - 1, i / 2 * 2 - 1) / 256.0));
    if (hazy) c = max(c - vec3(0.04, 0.05, 0.085), 0.0) * 1.1;
    ink = vec4(max(mix(vec3(dot(c, vec3(0.3, 0.59, 0.11))), c, 0.8) * much, SEA), there);
    return;
  }
  // Red is the sunlight, green the land and blue its height, as SHADED left them.
  vec3 ground = texture(tile, uv).rgb;
  if (kind == 0) {
    ink = vec4(mix(SEA, mix(vec3(0.05, 0.114, 0.119), vec3(0.157, 0.161, 0.142), ground.b), ground.g), 1);
    return;
  }
  // Level ground keeps its brightness. Drawn at half, for the blending doubles it, so that a sunny slope can be brighter than what is under it.
  ink = vec4(vec3(0.5 * mix(1.0, (0.35 + 1.25 * ground.r) / 1.107, much * ground.g)), 1);
}`;
/** Sunlight on a tile of heights. It never changes, so it is worked out once, when the tile comes, into a picture as big. */
const WHOLE_TILE = `#version 300 es
void main() {
  gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0, 1);
}`;
const SHADED = `#version 300 es
precision highp float;
precision highp sampler2D;
uniform sampler2D tile;
/** Metres on the ground to a pixel of the tile. */
uniform float step_;
out vec4 ink;
float height(ivec2 p) {
  vec3 c = texelFetch(tile, p, 0).rgb * 255.0;
  return c.r * 256.0 + c.g + c.b / 256.0 - 32768.0;
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  // One-sided at the tile's own edge, where the next pixel belongs to another tile.
  ivec2 lo = max(p - 1, 0), hi = min(p + 1, 255);
  vec2 slope = vec2(height(ivec2(hi.x, p.y)) - height(ivec2(lo.x, p.y)), height(ivec2(p.x, hi.y)) - height(ivec2(p.x, lo.y))) / (vec2(hi - lo) * step_);
  float h = height(p);
  // Far out, a hill is a pixel or two wide and its slope is small, so it is raised to read at every scale.
  vec3 n = normalize(vec3(-slope * clamp(step_ / 90.0, 3.0, 22.0), 1.0));
  ink = vec4(clamp(dot(n, normalize(vec3(-0.55, -0.6, 0.62))), 0.0, 1.0), smoothstep(-2.0, 4.0, h), smoothstep(100.0, 2800.0, h), 1);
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
  gaps?: boolean;
  /** Tried and not to be had: off the edge of the survey, or no connection. */
  lost?: boolean;
}

export class Relief {
  private readonly program: WebGLProgram;
  private readonly shaded: WebGLProgram;
  private readonly canvas: WebGLFramebuffer;
  private readonly where: Record<string, WebGLUniformLocation | null>;
  private readonly tiles = new Map<string, Tile>();
  private clock = 0;
  private loading = 0;
  private readonly wanted: Tile[] = [];

  constructor(private readonly gl: WebGL2RenderingContext, private readonly redraw: () => void) {
    this.program = linked(gl, VERTEX, FRAGMENT);
    this.shaded = linked(gl, WHOLE_TILE, SHADED);
    this.canvas = gl.createFramebuffer()!;
    this.where = Object.fromEntries(["centre", "scale", "size", "tile", "kind", "much", "hazy", "gaps"].map((n) => [n, gl.getUniformLocation(this.program, n)]));
  }

  /** The tiles of a kind that cover the view, at the zoom that suits it, or on a big screen at the finest that takes no more than `VIEW`. */
  static cover(kind: Kind, view: View, width: number, height: number): { z: number; tiles: [x: number, y: number][] } {
    const [, lat] = lonlat(view.x, view.y), fine = Math.log2(WHOLE * Math.cos((lat * Math.PI) / 180) * view.scale) + 0.35;
    let [u0, v0, u1, v1] = [1, 1, 0, 0];
    for (let i = 0; i <= 6; i++)
      for (let j = 0; j <= 6; j++) {
        const [u, v] = mercator(...lonlat(view.x + ((i / 6 - 0.5) * width) / view.scale, view.y + ((j / 6 - 0.5) * height) / view.scale));
        if (Number.isNaN(u + v)) continue;
        [u0, v0, u1, v1] = [Math.min(u0, u), Math.min(v0, v), Math.max(u1, u), Math.max(v1, v)];
      }
    const span = (z: number) => [u0, v0, u1, v1].map((s) => Math.max(0, Math.min(2 ** z - 1, Math.floor(s * 2 ** z)))) as Box;
    let z = Math.max(3, Math.min(FINEST[kind], Math.round(fine))), [x0, y0, x1, y1] = span(z);
    while (z > 3 && (x1 - x0 + 1) * (y1 - y0 + 1) > VIEW) [x0, y0, x1, y1] = span(--z);
    const tiles: [number, number][] = [];
    for (let x = x0; x <= x1; x++) for (let y = y0; y <= y1; y++) tiles.push([x, y]);
    return { z, tiles };
  }

  /** What there is to draw of a kind, coarse first. What isn't here yet is asked for, and whatever coarser tile is stands in for it; `whole` if that leaves nothing bare. */
  private gather(kind: Kind, view: View, width: number, height: number, ask: boolean): { tiles: Tile[]; whole: boolean } {
    const { z, tiles } = Relief.cover(kind, view, width, height), show = new Set<Tile>();
    let whole = true;
    const want = (zoom: number, x: number, y: number) => {
      const own = this.tile(kind, zoom, x, y);
      own.used = this.clock;
      if (own.texture) show.add(own);
      else if (ask && !own.lost) this.wanted.push(own);
      return own;
    };
    for (const [x, y] of tiles) {
      const own = want(z, x, y);
      if (own.texture && !own.gaps) continue;
      // The world's own photograph lies under the gaps in the finer ones.
      if (kind === "photo" && z > EVERYWHERE) want(EVERYWHERE, x >> (z - EVERYWHERE), y >> (z - EVERYWHERE));
      let filled = false;
      for (let up = 1; up <= z - 3 && !filled; up++) {
        const t = this.tiles.get(`${kind}/${z - up}/${x >> up}/${y >> up}`);
        if (!t?.texture) continue;
        t.used = this.clock;
        show.add(t);
        filled = !t.gaps;
      }
      whole &&= filled;
    }
    return { tiles: [...show].sort((a, b) => a.z - b.z), whole };
  }

  draw(view: View, width: number, height: number) {
    const { gl, where: w } = this, strong = shade(view.scale);
    this.clock++;
    this.wanted.length = 0;
    const photos = this.gather("photo", view, width, height, true), hills = this.gather("terrain", view, width, height, strong > 0).tiles;
    // The world's own first, for it stands in for the rest, and then from the middle of the view outwards.
    const [cu, cv] = mercator(...lonlat(view.x, view.y)), far = (t: Tile) => Math.hypot((t.x + 0.5) / 2 ** t.z - cu, (t.y + 0.5) / 2 ** t.z - cv);
    const finest = Math.max(0, ...this.wanted.filter((t) => t.kind === "photo").map((t) => t.z)), first = (t: Tile) => Number(t.kind === "photo" && t.z < finest);
    this.wanted.sort((a, b) => first(b) - first(a) || far(a) - far(b));
    for (let i = this.wanted.length - 1; i > 0; i--) if (this.wanted[i] === this.wanted[i - 1]) this.wanted.splice(i, 1);
    this.fetch();

    gl.useProgram(this.program);
    gl.uniform2f(w.centre!, view.x, view.y);
    gl.uniform1f(w.scale!, view.scale);
    gl.uniform2f(w.size!, width, height);
    gl.uniform1i(w.tile!, 0);
    gl.activeTexture(gl.TEXTURE0);
    const lay = (tiles: Tile[], kind: number, much: (t: Tile) => number) => {
      gl.uniform1i(w.kind!, kind);
      for (const t of tiles) {
        gl.uniform1f(w.much!, much(t));
        gl.uniform1i(w.hazy!, Number(t.z > EVERYWHERE));
        gl.uniform1i(w.gaps!, Number(!!t.gaps));
        gl.bindTexture(gl.TEXTURE_2D, t.texture!);
        gl.bindVertexArray(t.vao!);
        gl.drawArrays(gl.TRIANGLES, 0, CELLS * CELLS * 6);
      }
    };
    gl.disable(gl.BLEND);
    if (!photos.whole) lay(hills, 0, () => 0);
    gl.enable(gl.BLEND);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    lay(photos.tiles, 1, (t) => bright(t.z));
    if (strong > 0) {
      // The finest first, and each place once: a coarser tile that stands in for a neighbour would shade it twice.
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LESS);
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.blendFuncSeparate(gl.DST_COLOR, gl.SRC_COLOR, gl.ZERO, gl.ONE);
      lay(hills.reverse(), 2, () => strong);
      gl.disable(gl.DEPTH_TEST);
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
  /** Loads what the last view wanted, twelve at a time. A tile the reader has moved on from is never asked for. */
  private fetch() {
    while (this.loading < 12) {
      const t = this.wanted.shift();
      if (!t) return;
      if (t.lost || t.texture) continue;
      this.loading++;
      t.lost = true; // Until it arrives, so that no other frame asks again.
      fetch(URLS[t.kind](t.z, t.x, t.y))
        .then((r) => (r.ok ? r.blob() : Promise.reject(Error(String(r.status)))))
        .then((b) => createImageBitmap(b, { colorSpaceConversion: "none", premultiplyAlpha: "none" }))
        .then((image) => {
          const holes = t.kind === "photo" && t.z > EVERYWHERE ? blank(points(image)) : "none";
          // With nothing in it, it stays lost.
          if (holes !== "all") this.load(t, image, holes === "some");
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
  private load(t: Tile, image: ImageBitmap, gaps: boolean) {
    const { gl } = this;
    if (gl.isContextLost()) return;
    t.lost = false;
    t.gaps = gaps;
    t.texture = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, t.texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
    this.smooth();
    if (t.kind === "terrain") t.texture = this.light(t, t.texture);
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
  private smooth() {
    const { gl } = this;
    for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.LINEAR);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
  }
  /** Turns a tile's heights into the light on them, and lets the heights go. */
  private light(t: Tile, heights: WebGLTexture): WebGLTexture {
    const { gl } = this, lit = gl.createTexture()!, [, lat] = unmercator(0.5, (t.y + 0.5) / 2 ** t.z);
    gl.bindTexture(gl.TEXTURE_2D, lit);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, 256, 256);
    this.smooth();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.canvas);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, lit, 0);
    gl.bindTexture(gl.TEXTURE_2D, heights);
    gl.useProgram(this.shaded);
    gl.uniform1i(gl.getUniformLocation(this.shaded, "tile"), 0);
    gl.uniform1f(gl.getUniformLocation(this.shaded, "step_"), (WHOLE * Math.cos((lat * Math.PI) / 180)) / 2 ** t.z);
    gl.disable(gl.BLEND);
    gl.viewport(0, 0, 256, 256);
    gl.bindVertexArray(null);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.deleteTexture(heights);
    return lit;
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

let pen: OffscreenCanvasRenderingContext2D | undefined;
/** Colours at points spread over a tile, 16 to a side. */
function points(image: ImageBitmap): Uint8ClampedArray {
  pen ??= new OffscreenCanvas(16, 16).getContext("2d", { willReadFrequently: true })!;
  pen.imageSmoothingEnabled = false;
  pen.clearRect(0, 0, 16, 16);
  pen.drawImage(image, 0, 0, 16, 16);
  return pen.getImageData(0, 0, 16, 16).data;
}
