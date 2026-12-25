/**
 * Wind on water, for a fragment shader. Waves a quarter of a metre to three metres long, each travelling at the speed gravity
 * and surface tension give a wave of its length, spread either side of the wind. Needs `uniform sampler2D uNoise`.
 */
export const WAVES = `
// Gusts roughen one reach and leave the next like glass.
float gusts(vec2 at, float time) {
  vec2 drift = at - vec2(0.8, 0.6) * time * 2.2;
  return smoothstep(0.38, 0.66, texture2D(uNoise, drift / 340.0).r * 0.6 + texture2D(uNoise, drift.yx / 90.0).g * 0.4);
}
// The surface's slope, and how much the waves too small to see from here blur what the water mirrors. \`seen\` is metres to a pixel.
vec3 waves(vec2 at, float time, float seen, float gust) {
  vec2 slope = vec2(0.0);
  float blur = 0.0, long_ = 2.9;
  for (int i = 0; i < 14; i++) {
    float n = float(i);
    float k = 6.2832 / long_;
    float w = sqrt(9.81 * k + 7.3e-5 * k * k * k);
    float a = 0.64 + (fract(n * 0.618 + 0.13) - 0.5) * 2.3;
    vec2 d = vec2(cos(a), sin(a));
    float steep = 0.034 * mix(0.12, 1.0, gust);
    float shown = 1.0 - smoothstep(0.12, 0.45, seen / long_);
    // Short waves ride in groups, so no crest runs on for long.
    float group = 0.5 + 0.5 * sin(dot(vec2(-d.y, d.x), at) * k * 0.21 + n * 2.4) * sin(dot(d, at) * k * 0.13 - w * time * 0.065 + n);
    slope += d * cos(dot(d, at) * k - w * time + n * 1.7) * steep * group * shown;
    blur += steep * steep * 0.5 * (1.0 - shown * shown);
    long_ *= 0.79;
  }
  return vec3(slope, blur);
}
// How rough the mirror looks from here, for a surface \`own\` rough without the waves.
float ruffled(float own, float blur) {
  return min(1.0, sqrt(own * own + 2.0 * sqrt(blur) * 0.55));
}`;
