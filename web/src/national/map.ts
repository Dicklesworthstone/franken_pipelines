/**
 * The national map in WebGL2: every line as quads, one for each straight piece, coloured from a texture with one texel a
 * link, so recolouring 72,000 links is one small upload. Marks run along the lines the way the gas goes. Adapted from the
 * national map of franken_railroads (web/src/national/map.ts there), by the same owner.
 */
import type { Lines } from "./data";
import { PIECE } from "./finer";
import { Relief } from "./relief";
import { Signs } from "./signs";

const VERTEX = `#version 300 es
precision highp float;
precision highp int;
layout(location=0) in vec2 a0;
layout(location=1) in vec2 a1;
layout(location=2) in uint link;
layout(location=3) in float before;
layout(location=4) in vec4 tint;
uniform vec2 centre;
uniform float scale;
uniform vec2 size;
uniform int mode;
uniform sampler2D style;
uniform highp sampler2D motion;
uniform float boost;
uniform bool follow;
out vec4 colour;
out float across;
out float halfWidth;
/** Metres downstream, and how fast marks run here (0 for still). */
out vec2 stream;
const vec2 corner[6] = vec2[6](vec2(0,-1), vec2(1,-1), vec2(1,1), vec2(0,-1), vec2(1,1), vec2(0,1));
void main() {
  vec4 look;
  float width;
  vec2 c = corner[gl_VertexID];
  stream = vec2(0);
  if (mode == 1) {
    look = vec4(tint.rgb, 1.0);
    width = tint.a;
  } else if (mode == 2) {
    // A line of the close map. If it is also one of the network's, the network's gas runs along it, and it may take its colour from there.
    look = vec4(tint.rgb, 1.0);
    width = tint.a * 255.0 / 16.0 * boost;
    if (link != 0u) {
      uint of = (link & 0x7fffffffu) - 1u;
      ivec2 at = ivec2(int(of % 512u), int(of / 512u));
      float runs = texelFetch(motion, at, 0).g * (link >= 0x80000000u ? -1.0 : 1.0);
      stream = vec2(sign(runs) * (before + c.x * distance(a0, a1)), abs(runs));
      if (follow) look.rgb = texelFetch(style, at, 0).rgb;
    }
  } else {
    ivec2 at = ivec2(int(link % 512u), int(link / 512u));
    look = texelFetch(style, at, 0);
    width = look.a * 16.0 * boost;
    look.a = 1.0;
    vec2 move = texelFetch(motion, at, 0).rg;
    stream = vec2(move.x * 1000.0 + sign(move.y) * (before + c.x * distance(a0, a1)), abs(move.y));
  }
  vec2 p0 = (a0 - centre) * scale, p1 = (a1 - centre) * scale;
  vec2 d = p1 - p0;
  float len = length(d);
  vec2 along = len > 0.0 ? d / len : vec2(1, 0);
  vec2 side = vec2(-along.y, along.x);
  float w = width <= 0.0 ? 0.0 : max(width, 0.75) * 0.5 + 0.75;
  // A line's ends reach out a little to cover its joints. With no length it is a mark, as wide as it is tall.
  float reach = len > 0.0 ? w * 0.5 : width * 0.5;
  vec2 p = mix(p0, p1, c.x) + along * (c.x * 2.0 - 1.0) * reach + side * c.y * w;
  gl_Position = vec4(p * 2.0 / size, 0, 1);
  colour = look;
  across = c.y * w;
  halfWidth = width <= 0.0 ? 0.0 : max(width, 0.75) * 0.5;
}`;
const FRAGMENT = `#version 300 es
precision highp float;
in vec4 colour;
in float across;
in float halfWidth;
in vec2 stream;
uniform float scale;
uniform float time;
out vec4 ink;
void main() {
  float edge = clamp(halfWidth + 0.5 - abs(across), 0.0, 1.0);
  float thin = min(halfWidth * 2.0, 1.0);
  vec3 c = colour.rgb;
  if (time >= 0.0 && stream.y > 0.0) {
    // A mark every 46 pixels: a bright head and a tail that fades upstream.
    float at = fract((stream.x * scale - time * (10.0 + 46.0 * stream.y)) / 46.0);
    float glow = at * at * at * (1.0 - smoothstep(0.96, 1.0, at));
    c = mix(c * 0.72, min(c * 1.35 + 0.28, 1.0), glow);
  }
  ink = vec4(c, colour.a * edge * thin);
  if (ink.a <= 0.0) discard;
}`;

interface Batch {
  vao: WebGLVertexArrayObject;
  buffer: WebGLBuffer;
  count: number;
}
export interface View {
  x: number;
  y: number;
  /** Pixels to a metre. */
  scale: number;
}
export type Box = [x0: number, y0: number, x1: number, y1: number];

/** The view that puts `box` in the middle of the part of the canvas the panels leave clear. */
export function fit(box: Box, width: number, height: number, clear: Box): View {
  const w = Math.max(40, clear[2] - clear[0]), h = Math.max(40, clear[3] - clear[1]);
  const scale = Math.min((w * 0.96) / Math.max(1, box[2] - box[0]), (h * 0.96) / Math.max(1, box[3] - box[1]));
  const cx = (clear[0] + clear[2]) / 2, cy = (clear[1] + clear[3]) / 2;
  return { scale, x: (box[0] + box[2]) / 2 - (cx - width / 2) / scale, y: (box[1] + box[3]) / 2 + (cy - height / 2) / scale };
}
/** A round number of miles that fits in `pixels`, and its true length on the screen. */
export function ruler(scale: number, pixels: number) {
  const limit = pixels / (1609.344 * scale), power = 10 ** Math.floor(Math.log10(limit));
  const miles = Number(((limit >= power * 5 ? 5 : limit >= power * 2 ? 2 : 1) * power).toPrecision(1));
  return { miles, width: miles * 1609.344 * scale };
}

export class NationalMap {
  readonly gl: WebGL2RenderingContext;
  private program!: WebGLProgram;
  private where!: Record<string, WebGLUniformLocation | null>;
  private network!: Batch;
  private strokes!: Batch;
  /** Lines from elsewhere, drawn beneath the network. */
  private beneath!: Batch;
  /** The close map's lines, a batch to a square, and the names of the squares to draw. */
  private close = new Map<string, Batch>();
  near: string[] = [];
  /** Whether close lines that are also the network's take its colours. */
  follow = false;
  /** Called when the graphics chip has been taken away and given back, and the close lines have to be sent again. */
  onRestored: (() => void) | null = null;
  private styleTex!: WebGLTexture;
  private motionTex!: WebGLTexture;
  private readonly rows: number;
  private style: Uint8Array<ArrayBuffer>;
  private motion: Float32Array<ArrayBuffer>;
  private laid = new Float32Array(0);
  private stroked: { data: Float32Array<ArrayBuffer>; count: number } = { data: new Float32Array(0), count: 0 };
  private relief?: Relief;
  private signs?: Signs;
  private signed = new Float32Array(0);
  /** The plant whose mark is ringed, by its place in `setSigns`, or −1. */
  picked = -1;
  readonly view: View = { x: 0, y: 0, scale: 1 };
  width = 1;
  height = 1;
  private dpr = 0;
  private asked = 0;
  private began = performance.now();
  /** Whether marks run along the lines. */
  moving = false;
  onDraw: (() => void) | null = null;

  constructor(readonly canvas: HTMLCanvasElement, readonly net: Lines) {
    const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" });
    if (!gl) throw Error("This browser has no WebGL2.");
    this.gl = gl;
    this.rows = Math.ceil(net.links / 512);
    this.style = new Uint8Array(512 * this.rows * 4);
    this.motion = new Float32Array(512 * this.rows * 2);
    this.start();
    // A phone may take the graphics chip back while the page is in another tab. Everything here can be sent again.
    canvas.addEventListener("webglcontextlost", (e) => e.preventDefault());
    canvas.addEventListener("webglcontextrestored", () => {
      this.start();
      this.setStyle(this.style);
      this.setMotion(this.motion);
      this.setStrokes(this.stroked.data, this.stroked.count);
      this.setBeneath(this.laid);
      this.setSigns(this.signed);
      this.onRestored?.();
    });
    this.resize();
  }

  private start() {
    const gl = this.gl;
    this.relief = new Relief(gl, () => this.redraw());
    this.program = linked(gl, VERTEX, FRAGMENT);
    this.where = Object.fromEntries(["centre", "scale", "size", "mode", "style", "motion", "boost", "time", "follow"].map((n) => [n, gl.getUniformLocation(this.program, n)]));
    const texture = (format: number) => {
      const t = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, 512, this.rows);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      return t;
    };
    this.styleTex = texture(gl.RGBA8);
    this.motionTex = texture(gl.RG32F);
    const { links, starts, points } = this.net;
    const f = new Float32Array((points.length / 2 - links) * 6), u = new Uint32Array(f.buffer);
    let k = 0;
    for (let i = 0; i < links; i++)
      for (let j = starts[i]!, gone = 0; j < starts[i + 1]! - 1; j++) {
        f.set(points.subarray(j * 2, j * 2 + 4), k);
        u[k + 4] = i;
        f[k + 5] = gone;
        gone += Math.hypot(f[k + 2]! - f[k]!, f[k + 3]! - f[k + 1]!);
        k += 6;
      }
    this.network = this.batch(f, k / 6, "network");
    this.strokes = this.batch(new Float32Array(0), 0, "strokes");
    this.beneath = this.batch(new Float32Array(0), 0, "strokes");
    this.close.clear();
    this.signs = new Signs(gl, linked);
    // Strokes have no link of their own, and WebGL asks for a whole number there all the same.
    gl.vertexAttribI4ui(2, 0, 0, 0, 0);
  }
  private batch(f: Float32Array | Uint8Array, count: number, of: "network" | "strokes" | "close"): Batch {
    const gl = this.gl, vao = gl.createVertexArray()!, buffer = gl.createBuffer()!, stride = { network: 24, strokes: 32, close: PIECE }[of];
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, f, of === "strokes" ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW);
    const floats = (at: number, n: number, offset: number) => {
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, n, gl.FLOAT, false, stride, offset);
      gl.vertexAttribDivisor(at, 1);
    };
    floats(0, 2, 0);
    floats(1, 2, 8);
    if (of === "strokes") floats(4, 4, 16);
    else {
      const at = of === "close" ? 20 : 16;
      gl.enableVertexAttribArray(2);
      gl.vertexAttribIPointer(2, 1, gl.UNSIGNED_INT, stride, at);
      gl.vertexAttribDivisor(2, 1);
      floats(3, 1, at + 4);
    }
    if (of === "close") {
      gl.enableVertexAttribArray(4);
      gl.vertexAttribPointer(4, 4, gl.UNSIGNED_BYTE, true, stride, 16);
      gl.vertexAttribDivisor(4, 1);
    }
    gl.bindVertexArray(null);
    return { vao, buffer, count };
  }

  /** One texel a link: red, green, blue, and the width in sixteenths of a pixel. */
  setStyle(rgba: Uint8Array) {
    this.style.set(rgba.subarray(0, this.style.length));
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.styleTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 512, this.rows, gl.RGBA, gl.UNSIGNED_BYTE, this.style);
    this.redraw();
  }
  /** Two numbers a link: km downstream at its start, and the speed of its marks, 0 to 1, below zero against its drawing. */
  setMotion(v: Float32Array) {
    this.motion.set(v.subarray(0, this.motion.length));
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.motionTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 512, this.rows, gl.RG, gl.FLOAT, this.motion);
    this.redraw();
  }
  /** The same as `setStrokes`, for what lies beneath the network. */
  setBeneath(data: Float32Array<ArrayBuffer>) {
    this.laid = data;
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.beneath.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
    this.beneath.count = data.length / 8;
    this.redraw();
  }
  /** One square of the close map, as `pieces` in finer.ts lays it out, in place of what it had. Nothing takes it off the chip. */
  setClose(name: string, data: Uint8Array | null) {
    const gl = this.gl, had = this.close.get(name);
    if (had) {
      gl.deleteVertexArray(had.vao);
      gl.deleteBuffer(had.buffer);
      this.close.delete(name);
    }
    if (data) this.close.set(name, this.batch(data, data.length / PIECE, "close"));
    this.redraw();
  }
  /** The marks for plants, over everything else, as `packed` in signs.ts lays them out. */
  setSigns(data: Float32Array<ArrayBuffer>) {
    this.signed = data;
    this.signs!.set(data);
    this.redraw();
  }
  /** Strokes over the network, eight numbers each: x0 y0 x1 y1 in metres, red green blue from 0 to 1, width in pixels. */
  setStrokes(data: Float32Array<ArrayBuffer>, count = data.length / 8) {
    this.stroked = { data, count };
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.strokes.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data.subarray(0, count * 8), gl.DYNAMIC_DRAW);
    this.strokes.count = count;
    this.redraw();
  }
  shape(link: number) {
    return this.net.points.subarray(this.net.starts[link]! * 2, this.net.starts[link + 1]! * 2);
  }
  resize() {
    const r = this.canvas.getBoundingClientRect(), dpr = Math.min(devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(r.width)), h = Math.max(1, Math.round(r.height));
    if (w === this.width && h === this.height && dpr === this.dpr) return false;
    [this.width, this.height, this.dpr] = [w, h, dpr];
    this.canvas.width = Math.round(w * dpr);
    this.canvas.height = Math.round(h * dpr);
    this.redraw();
    return true;
  }
  redraw() {
    this.asked ||= requestAnimationFrame(() => this.draw());
  }
  toScreen(x: number, y: number): [number, number] {
    return [(x - this.view.x) * this.view.scale + this.width / 2, this.height / 2 - (y - this.view.y) * this.view.scale];
  }
  toMap(sx: number, sy: number): [number, number] {
    return [this.view.x + (sx - this.width / 2) / this.view.scale, this.view.y - (sy - this.height / 2) / this.view.scale];
  }

  draw() {
    this.asked = 0;
    const gl = this.gl, u = this.where;
    if (gl.isContextLost()) return;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(0.016, 0.043, 0.051, 1);
    gl.clear(gl.COLOR_BUFFER_BIT);
    this.relief?.draw(this.view, this.width, this.height);
    gl.enable(gl.BLEND);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(this.program);
    gl.uniform2f(u.centre!, this.view.x, this.view.y);
    gl.uniform1f(u.scale!, this.view.scale);
    gl.uniform2f(u.size!, this.width, this.height);
    // Lines thicken as the map comes in, to three times their width at street scale.
    gl.uniform1f(u.boost!, Math.min(3, Math.max(1, Math.log2(this.view.scale * 2000) * 0.55)));
    gl.uniform1f(u.time!, this.moving ? ((performance.now() - this.began) / 1000) % 3600 : -1);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.styleTex);
    gl.uniform1i(u.style!, 0);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.motionTex);
    gl.uniform1i(u.motion!, 1);
    gl.uniform1i(u.follow!, Number(this.follow));
    const close = this.near.map((name) => [this.close.get(name), 2] as const);
    for (const [b, mode] of [[this.beneath, 1] as const, ...close, [this.network, 0] as const, [this.strokes, 1] as const]) {
      if (!b?.count) continue;
      gl.uniform1i(u.mode!, mode);
      gl.bindVertexArray(b.vao);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, b.count);
    }
    gl.bindVertexArray(null);
    this.signs?.draw(this.view, this.width, this.height, this.picked);
    this.onDraw?.();
    if (this.moving) this.redraw();
  }

  private readonly grids = new Map<Shapes, Grid>();
  private gridOf(from: Shapes) {
    let grid = this.grids.get(from);
    if (!grid) this.grids.set(from, (grid = index(from)));
    return grid;
  }
  /** Lets go of what was worked out for picking among some lines that are no longer drawn. */
  forget(from: Shapes) {
    this.grids.delete(from);
  }
  /** The links that may pass within `reach` metres of a point. */
  within(x: number, y: number, reach: number) {
    return [...this.gridOf(this.net).within(x - reach, y - reach, x + reach, y + reach)];
  }
  /** The link nearest a point on the screen, within `reach` pixels, or −1. */
  pick(sx: number, sy: number, reach: number, keep: (link: number) => boolean, from: Shapes = this.net): number {
    return this.nearest(sx, sy, reach, keep, from)[0];
  }
  /** The same, with how many pixels off it is. */
  nearest(sx: number, sy: number, reach: number, keep: (link: number) => boolean, from: Shapes = this.net): [link: number, off: number] {
    const grid = this.gridOf(from), [mx, my] = this.toMap(sx, sy), r = reach / this.view.scale;
    let best = -1, near = r * r;
    for (const link of grid.within(mx - r, my - r, mx + r, my + r)) {
      if (!keep(link)) continue;
      const p = from.points.subarray(from.starts[link]! * 2, from.starts[link + 1]! * 2);
      for (let q = 0; q + 3 < p.length; q += 2) {
        const d = toSegment(mx, my, p[q]!, p[q + 1]!, p[q + 2]!, p[q + 3]!);
        if (d < near) (near = d), (best = link);
      }
    }
    return [best, best < 0 ? Infinity : Math.sqrt(near) * this.view.scale];
  }
}

export type Shapes = Pick<Lines, "links" | "starts" | "points">;
interface Grid {
  within(x0: number, y0: number, x1: number, y1: number): Set<number>;
}
/** The links whose boxes touch each 8 km square. */
export function index(net: Shapes): Grid {
  const cell = 8000, squares = new Map<number, number[]>();
  const key = (gx: number, gy: number) => gx * 100_003 + gy;
  for (let i = 0; i < net.links; i++) {
    // Long pieces are listed square by square along themselves, not over the whole box they span.
    const list = (x0: number, y0: number, x1: number, y1: number) => {
      for (let gx = Math.floor(x0 / cell); gx <= Math.floor(x1 / cell); gx++)
        for (let gy = Math.floor(y0 / cell); gy <= Math.floor(y1 / cell); gy++) {
          const k = key(gx, gy), at = squares.get(k);
          if (!at) squares.set(k, [i]);
          else if (at[at.length - 1] !== i) at.push(i);
        }
    };
    for (let j = net.starts[i]!; j < net.starts[i + 1]! - 1; j++) {
      const [ax, ay, bx, by] = net.points.subarray(j * 2, j * 2 + 4) as unknown as [number, number, number, number];
      const parts = Math.ceil(Math.hypot(bx - ax, by - ay) / cell) || 1;
      for (let s = 0; s < parts; s++) {
        const px = ax + ((bx - ax) * s) / parts, py = ay + ((by - ay) * s) / parts, qx = ax + ((bx - ax) * (s + 1)) / parts, qy = ay + ((by - ay) * (s + 1)) / parts;
        list(Math.min(px, qx), Math.min(py, qy), Math.max(px, qx), Math.max(py, qy));
      }
    }
  }
  return {
    within(x0, y0, x1, y1) {
      const found = new Set<number>();
      for (let gx = Math.floor(x0 / cell); gx <= Math.floor(x1 / cell); gx++) for (let gy = Math.floor(y0 / cell); gy <= Math.floor(y1 / cell); gy++) for (const i of squares.get(key(gx, gy)) ?? []) found.add(i);
      return found;
    },
  };
}
export function toSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number) {
  const dx = bx - ax, dy = by - ay, l2 = dx * dx + dy * dy;
  const t = l2 ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / l2)) : 0;
  return (ax + t * dx - px) ** 2 + (ay + t * dy - py) ** 2;
}
export function linked(gl: WebGL2RenderingContext, vs: string, fs: string) {
  const make = (type: number, src: string) => {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS) && !gl.isContextLost()) throw Error(gl.getShaderInfoLog(s) ?? "A shader didn't compile.");
    return s;
  };
  const p = gl.createProgram()!;
  gl.attachShader(p, make(gl.VERTEX_SHADER, vs));
  gl.attachShader(p, make(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) throw Error(gl.getProgramInfoLog(p) ?? "The map's shaders didn't link.");
  return p;
}
