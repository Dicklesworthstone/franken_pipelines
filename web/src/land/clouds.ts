/**
 * `bun run clouds`: lights a sky of fair-weather cumulus and writes it to media/land/clouds.webp, which is committed.
 *
 * The clouds are volumes: flat bases at the height where rising air reaches its dew point, billowing tops, and droplets
 * that thin sunlight by a twentieth for each metre, as cumulus does. Each line of sight is marched through them, and at
 * every step the sunlight that got that far is found by marching on towards the sun. Light scattered many times is
 * summed in octaves (Wrenninge, Kulla and Lundqvist, 2013). A few passes with shifted steps are averaged.
 *
 * The picture is the upper half of the sky, bearing across and height up; its top half is the light the clouds send,
 * its lower half how much of the clear sky shows through them.
 */
import { join, resolve } from "node:path";
import { CLOUDS, SUN } from "./sun";

const { chromium } = await import("playwright-core");
const web = resolve(import.meta.dir, "../..");
const passes = 24;

const FRAGMENT = `#version 300 es
precision highp float;
uniform vec2 size;
uniform vec3 toSun;
uniform float shift;
out vec4 light;
const float BASE = 1150.0, TOP = 2350.0, EARTH = 6371000.0;
uvec3 mixed(uvec3 v) {
  v = v * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> 16u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return v;
}
vec3 hash(ivec3 p) { return vec3(mixed(uvec3(p + 100000))) / 4294967295.0; }
float smooth_(vec3 p) {
  ivec3 i = ivec3(floor(p));
  vec3 f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float s = 0.0;
  for (int k = 0; k < 8; k++) {
    ivec3 o = ivec3(k & 1, (k >> 1) & 1, k >> 2);
    vec3 w = mix(1.0 - f, f, vec3(o));
    s += hash(i + o).x * w.x * w.y * w.z;
  }
  return s;
}
// Round cells, close to 1 at their middles: the billows of rising air.
float billow(vec3 p) {
  ivec3 i = ivec3(floor(p));
  vec3 f = fract(p);
  float d = 9.0;
  for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
    vec3 o = vec3(x, y, z) + hash(i + ivec3(x, y, z)) - f;
    d = min(d, dot(o, o));
  }
  return 1.0 - min(1.0, sqrt(d));
}
// How strongly air rises at a place: fair-weather cumulus stands in groups of round towers, each a rising column.
float field(vec2 p) {
  float wide = smooth_(vec3(p / 7300.0, 3.7)) * 0.6 + smooth_(vec3(p / 2900.0, 9.1)) * 0.4;
  vec2 near = 1.0 - vec2(billow(vec3(p / 1500.0, 0.5)), billow(vec3(p / 610.0, 4.5)));
  float towers = 1.0 - dot(near * near, vec2(0.62, 0.38));
  return clamp((wide - 0.645) * 2.4 + (towers - 0.83) * 1.7, 0.0, 1.0);
}
float density(vec3 p, bool fine) {
  float up = p.y - BASE;
  if (up < -40.0 || p.y > TOP) return 0.0;
  float grown = field(p.xz);
  if (grown <= 0.0) return 0.0;
  // A tower's sides are steep and its head round, so its height goes as the root of how far in from its edge one stands.
  float tall = 1050.0 * sqrt(grown) * (0.45 + 0.55 * grown);
  float d = (tall - up) / 330.0;
  d = min(d, (up + 40.0) / 50.0);
  if (d <= -0.4) return 0.0;
  float b = billow(p / 390.0) * 0.5 + billow(p / 165.0) * 0.3;
  if (fine) b += billow(p / 70.0) * 0.17 + billow(p / 29.0) * 0.09; else b += 0.12;
  d += (b - 0.66) * 1.7;
  return clamp(d * 4.0, 0.0, 1.0) * 0.05;
}
float phase(float c, float g) { return (1.0 - g * g) / (12.566 * pow(1.0 + g * g - 2.0 * g * c, 1.5)); }
void main() {
  vec2 uv = gl_FragCoord.xy / size;
  float bearing = uv.x * 6.2831853;
  float lift = pow(uv.y, 1.35) * 1.5707963 + 0.0005;
  vec3 way = vec3(cos(lift) * sin(bearing), sin(lift), -cos(lift) * cos(bearing));
  // Where the line of sight meets the layer, over a round earth.
  float s = EARTH * way.y;
  float from = -s + sqrt(s * s + 2.0 * EARTH * (BASE - 40.0)), to = -s + sqrt(s * s + 2.0 * EARTH * TOP);
  float c = dot(way, toSun);
  float through = 1.0;
  float sun = 0.0, sky = 0.0, reach = 0.0, weight = 0.0;
  if (from < 60000.0) {
    const int N = 150;
    float span = min(to - from, 14000.0) / float(N);
    float noise = fract(hash(ivec3(gl_FragCoord.xy, 5)).x + shift);
    for (int i = 0; i < N && through > 0.004; i++) {
      float t = from + (float(i) + noise) * span;
      vec3 p = way * t;
      p.y += dot(p.xz, p.xz) / (2.0 * EARTH);
      float thick = density(p, t < 16000.0);
      if (thick <= 0.0) continue;
      float depth = 0.0, step_ = 18.0;
      vec3 q = p;
      for (int k = 0; k < 8; k++) {
        q += toSun * step_;
        depth += density(q, k < 2) * step_;
        step_ *= 1.62;
      }
      float up = clamp((p.y - BASE) / 900.0, 0.0, 1.0);
      float lit = 0.0, a = 1.0, b = 1.0, g = 1.0;
      for (int o = 0; o < 6; o++) {
        lit += a * exp(-depth * b) * mix(phase(c, 0.82 * g), phase(c, -0.25 * g), 0.3);
        a *= 0.78; b *= 0.4; g *= 0.55;
      }
      float stop = 1.0 - exp(-thick * span);
      sun += through * stop * lit;
      sky += through * stop * mix(0.62, 1.0, up);
      reach += through * stop * t;
      weight += through * stop;
      through *= 1.0 - stop;
    }
  }
  // Thin ice cloud, far above: streaks drawn out along the wind.
  float high = 9200.0 / max(way.y, 0.03);
  vec2 q = (way.xz * high) * mat2(0.82, 0.57, -0.57, 0.82) / vec2(17000.0, 2600.0);
  q += (vec2(smooth_(vec3(q * 1.7, 0.2)), smooth_(vec3(q * 1.7, 5.2))) - 0.5) * 1.1;
  float ice = 0.0, share = 0.5;
  vec2 r = q;
  for (int i = 0; i < 6; i++) { ice += share * smooth_(vec3(r, 20.0 + float(i))); r = r * vec2(1.7, 2.3) + 7.0; share *= 0.52; }
  ice = smoothstep(0.55, 0.9, ice) * 0.26 * smoothstep(0.02, 0.2, way.y);
  // The air between dims a far cloud into the colour of the sky behind it.
  float air = exp(-(weight > 0.0 ? reach / weight : 0.0) / 26000.0);
  float cover = (1.0 - through) * air;
  float clear = (1.0 - cover) * (1.0 - ice);
  float iceSun = ice * (phase(c, 0.6) * 2.2 + 0.09) * (1.0 - cover);
  light = vec4(sun * air + iceSun, (sky * air + ice * (1.0 - cover)) * 0.075, clear, 1.0);
}`;

const browser = await chromium.launch({ channel: "chrome", args: ["--use-angle=metal", "--ignore-gpu-blocklist"] });
const page = await browser.newPage();
page.on("console", (m) => console.log(m.text()));
const { height, bearing } = SUN;
const [h, b] = [(height * Math.PI) / 180, (bearing * Math.PI) / 180];
const toSun = [Math.cos(h) * Math.sin(b), Math.sin(h), -Math.cos(h) * Math.cos(b)];
const image = await page.evaluate(
  async ([code, w, h, toSun, passes]) => {
    const canvas = new OffscreenCanvas(w, h);
    const gl = canvas.getContext("webgl2")!;
    if (!gl.getExtension("EXT_color_buffer_float")) throw new Error("no float targets");
    const p = gl.createProgram()!;
    for (const [kind, text] of [[gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(vec2(gl_VertexID&1,gl_VertexID>>1)*4.0-1.0,0.0,1.0);}"], [gl.FRAGMENT_SHADER, code]] as const) {
      const s = gl.createShader(kind)!;
      gl.shaderSource(s, text);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)!);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    gl.useProgram(p);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, w, h);
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer());
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, gl.getParameter(gl.TEXTURE_BINDING_2D), 0);
    gl.viewport(0, 0, w, h);
    gl.uniform2f(gl.getUniformLocation(p, "size"), w, h);
    gl.uniform3fv(gl.getUniformLocation(p, "toSun"), toSun);
    gl.enable(gl.SCISSOR_TEST);
    const sum = new Float32Array(w * h * 4);
    const got = new Float32Array(w * h * 4);
    for (let i = 0; i < passes; i++) {
      gl.uniform1f(gl.getUniformLocation(p, "shift"), (i + 0.5) / passes);
      // Strips, so that no single draw holds the machine up.
      for (let y = 0; y < h; y += 64) {
        gl.scissor(0, y, w, 64);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.finish();
      }
      gl.readPixels(0, 0, w, h, gl.RGBA, gl.FLOAT, got);
      for (let k = 0; k < sum.length; k++) sum[k]! += got[k]! / passes;
    }
    const out = new OffscreenCanvas(w, h * 2);
    const pen = out.getContext("2d")!;
    const data = pen.createImageData(w, h * 2);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) {
        const s = ((h - 1 - y) * w + x) * 4;
        const [sun, sky, clear] = [sum[s]!, sum[s + 1]!, sum[s + 2]!];
        // Sunlight a little warm and skylight blue, as they are; the root spends the bytes where the eye does.
        const put = (v: number) => Math.round(255 * Math.sqrt(Math.min(1, v)));
        data.data.set([put(sun * 1.02 + sky * 0.75), put(sun * 0.97 + sky * 0.95), put(sun * 0.88 + sky * 1.25), 255], (y * w + x) * 4);
        const c = Math.round(255 * Math.min(1, clear));
        data.data.set([c, c, c, 255], ((y + h) * w + x) * 4);
      }
    pen.putImageData(data, 0, 0);
    const bytes = new Uint8Array(await (await out.convertToBlob({ type: "image/webp", quality: 0.86 })).arrayBuffer());
    let text = "";
    for (let i = 0; i < bytes.length; i += 8192) text += String.fromCharCode(...bytes.subarray(i, i + 8192));
    return btoa(text);
  },
  [FRAGMENT, CLOUDS.wide, CLOUDS.tall, toSun, passes] as const,
);
await browser.close();
const bytes = Buffer.from(image, "base64");
await Bun.write(join(web, "media/land/clouds.webp"), bytes);
console.log(`clouds.webp: ${(bytes.length / 1024).toFixed(0)} KB`);
