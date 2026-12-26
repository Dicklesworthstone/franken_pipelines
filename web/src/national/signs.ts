/**
 * The marks for plants on the map: one small quad for each, cut to its shape in the shader. They are sent to the graphics chip
 * once, and each fades in at the scale it is meant for, so that moving and zooming the map sends nothing.
 */
import { growth, KINDS, SHAPES, type Shown, since, type Site, tint, wideness } from "./sites";
import type { View } from "./map";

const VERTEX = `#version 300 es
precision highp float;
layout(location=0) in vec2 place;
/** Its width in pixels, the scale it shows from, its shape. */
layout(location=1) in vec3 look;
layout(location=2) in vec3 tint;
uniform vec2 centre;
uniform float scale;
uniform vec2 size;
uniform float grown;
uniform int picked;
out vec2 at;
out vec3 colour;
flat out float radius;
flat out int shape;
flat out float seen;
flat out float chosen;
const vec2 corner[6] = vec2[6](vec2(-1,-1), vec2(1,-1), vec2(1,1), vec2(-1,-1), vec2(1,1), vec2(-1,1));
void main() {
  chosen = gl_InstanceID == picked ? 1.0 : 0.0;
  seen = look.x <= 0.0 ? 0.0 : look.y <= 0.0 || chosen > 0.0 ? 1.0 : clamp(scale / look.y * 10.0 - 9.0, 0.0, 1.0);
  radius = look.x * grown * 0.5;
  shape = int(look.z);
  colour = tint;
  at = corner[gl_VertexID] * (radius + 5.0);
  gl_Position = vec4(((place - centre) * scale + at) * 2.0 / size, 0, seen > 0.0 ? 1 : 0);
}`;
/** Each shape by how far a pixel is outside it. */
const FRAGMENT = `#version 300 es
precision highp float;
in vec2 at;
in vec3 colour;
flat in float radius;
flat in int shape;
flat in float seen;
flat in float chosen;
out vec4 ink;
float outside(vec2 p, float r) {
  vec2 q = abs(p);
  if (shape == 1) return length(p) - r * 0.92;
  if (shape == 2) return (q.x + q.y - r * 1.12) * 0.7071;
  if (shape == 3) return max(q.x * 0.866 + p.y * 0.5, -p.y) - r * 0.6;
  if (shape == 4) return max(q.x * 0.866 + q.y * 0.5, q.y) - r * 0.9;
  if (shape == 5) return min(max(q.x - r, q.y - r * 0.36), max(q.x - r * 0.36, q.y - r));
  if (shape == 6) return max(q.x - r, q.y - r * 0.45);
  return max(q.x, q.y) - r * 0.8;
}
void main() {
  float d = outside(at, radius);
  vec3 dark = vec3(0.02, 0.06, 0.08);
  vec3 c = mix(colour, dark, clamp(d + 0.5, 0.0, 1.0));
  // A tank seen from above, once it is wide enough to show its rim.
  if (shape == 1 && radius > 5.0) c = mix(c, dark, 0.55 * clamp(1.0 - abs(length(at) - radius * 0.58), 0.0, 1.0));
  float rim = 1.3;
  if (chosen > 0.0) {
    c = mix(c, vec3(1), clamp(d - 0.7, 0.0, 1.0));
    rim = 3.6;
  }
  ink = vec4(c, seen * clamp(rim + 0.5 - d, 0.0, 1.0));
  if (ink.a <= 0.0) discard;
}`;

const WORDS = 8;
/** Eight numbers for each plant: x, y, width, the scale it shows from, shape, red, green, blue. A kind that is off has no width. */
export function packed(list: Site[], shown: Shown): Float32Array<ArrayBuffer> {
  const out = new Float32Array(list.length * WORDS);
  list.forEach((s, i) => {
    const { shape } = KINDS[s.kind], colour = tint(s);
    out.set([s.x, s.y, shown.off.has(s.kind) ? 0 : wideness(s), shown.all.has(s.kind) ? 0 : since(s), SHAPES.indexOf(shape), ...[1, 3, 5].map((k) => parseInt(colour.slice(k, k + 2), 16) / 255)], i * WORDS);
  });
  return out;
}

export class Signs {
  private readonly program: WebGLProgram;
  private readonly where: Record<string, WebGLUniformLocation | null>;
  private readonly vao: WebGLVertexArrayObject;
  private readonly buffer: WebGLBuffer;
  private count = 0;

  constructor(private readonly gl: WebGL2RenderingContext, linked: (gl: WebGL2RenderingContext, vertex: string, fragment: string) => WebGLProgram) {
    this.program = linked(gl, VERTEX, FRAGMENT);
    this.where = Object.fromEntries(["centre", "scale", "size", "grown", "picked"].map((n) => [n, gl.getUniformLocation(this.program, n)]));
    this.vao = gl.createVertexArray()!;
    this.buffer = gl.createBuffer()!;
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    for (const [at, n, offset] of [[0, 2, 0], [1, 3, 8], [2, 3, 20]] as const) {
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, n, gl.FLOAT, false, WORDS * 4, offset);
      gl.vertexAttribDivisor(at, 1);
    }
    gl.bindVertexArray(null);
  }
  set(data: Float32Array<ArrayBuffer>) {
    const { gl } = this;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
    this.count = data.length / WORDS;
  }
  draw(view: View, width: number, height: number, picked: number) {
    if (!this.count) return;
    const { gl, where } = this;
    gl.useProgram(this.program);
    gl.uniform2f(where.centre!, view.x, view.y);
    gl.uniform1f(where.scale!, view.scale);
    gl.uniform2f(where.size!, width, height);
    gl.uniform1f(where.grown!, growth(view.scale));
    gl.uniform1i(where.picked!, picked);
    gl.bindVertexArray(this.vao);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, this.count);
    gl.bindVertexArray(null);
  }
}
