/** The stage every 3D scene stands on: renderer, light, reflections and camera. Metres and seconds, y up. */
import * as THREE from "three";
import { Sky } from "three/examples/jsm/objects/Sky.js";
import { SUN } from "../land/sun";

export interface Shot {
  eye: [number, number, number];
  look: [number, number, number];
  /** Degrees from the bottom of the picture to its top. */
  fov: number;
  /** The narrowest picture, as width over height, that still shows the subject; narrower ones widen the lens. */
  wide?: number;
}
export interface Lit {
  /** "hall" is a tall room with roof lights and an open door; "day" is outdoors; "room" brings its own light. */
  place: "hall" | "day" | "room";
  /** For daylight: the sun's height and compass bearing in degrees (0 is -z, 90 is +x). */
  sun?: { height: number; bearing: number };
  /** Half the width of the ground that gets sharp shadows, and its centre. */
  shadow?: { reach: number; at: [number, number, number] };
  /** Side of the shadow map in pixels. */
  detail?: number;
  haze?: number;
  /** The baked clouds, from `clouds()`. */
  clouds?: THREE.Texture;
}

/** Loads the sky's clouds (src/land/clouds.ts). */
export async function clouds(url = "/media/land/clouds.webp"): Promise<THREE.Texture> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`clouds: ${r.status}`);
  const t = new THREE.Texture(await createImageBitmap(await r.blob(), { imageOrientation: "flipY", colorSpaceConversion: "none" }));
  t.wrapS = THREE.RepeatWrapping;
  t.flipY = false;
  t.minFilter = THREE.LinearFilter;
  t.generateMipmaps = false;
  t.needsUpdate = true;
  return t;
}

/** The light in a working hall, as a small scene that the reflections are taken from. */
function hall(): THREE.Scene {
  const room = new THREE.Scene();
  const put = (w: number, h: number, d: number, x: number, y: number, z: number, colour: number, glow = 0) => {
    const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), glow ? new THREE.MeshBasicMaterial({ color: new THREE.Color(colour).multiplyScalar(glow) }) : new THREE.MeshStandardMaterial({ color: colour, roughness: 0.9 }));
    m.position.set(x, y, z);
    room.add(m);
  };
  put(40, 0.2, 40, 0, -1.6, 0, 0x6f6a62);
  put(40, 0.2, 40, 0, 11, 0, 0x8d9294);
  put(0.2, 14, 40, -20, 5, 0, 0x9aa0a0);
  put(0.2, 14, 40, 20, 5, 0, 0x9aa0a0);
  put(40, 14, 0.2, 0, 5, -20, 0x9aa0a0);
  put(40, 14, 0.2, 0, 5, 20, 0x7d8586);
  // Roof lights in rows, a run of high windows, and daylight through an open door.
  for (let x = -12; x <= 12; x += 8) for (let z = -12; z <= 12; z += 8) put(0.9, 0.1, 5, x, 10.8, z, 0xfff6e6, 26);
  put(0.1, 2.2, 30, -19.8, 7.6, 0, 0xdfeaf5, 9);
  put(9, 6.5, 0.1, 7, 1.7, 19.8, 0xf2f6fa, 12);
  // Structure and plant break the reflections up, as they do in life.
  for (const x of [-19, -11, -3, 5, 13]) for (const z of [-19.4, 19.4]) put(0.4, 13, 0.4, x, 5, z, 0x5b6468);
  put(5, 3, 3, -12, 0, -11, 0x35575a);
  put(3, 4, 5, 13, 0.4, -10, 0x7b7f7d);
  room.add(new THREE.PointLight(0xffffff, 260, 0, 1.6));
  room.children[room.children.length - 1]!.position.set(0, 8, 0);
  return room;
}

export class Stage {
  readonly renderer: THREE.WebGLRenderer;
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(35, 1, 0.1, 4000);
  readonly sun = new THREE.DirectionalLight(0xffffff, 3);
  /** Points towards the sun. */
  readonly towards = new THREE.Vector3(0.4, 0.8, 0.45).normalize();
  private shot: Shot | undefined;
  private shift: [number, number] = [0, 0];
  /**
   * The shape of the whole picture, width over height, where the canvas shows the part of it that `object-fit: cover`
   * would; 0 when the canvas is the whole picture. A live view drawn over a photograph of the same place takes the
   * photograph's shape, so that the two line up whatever the window's shape.
   */
  frame = 0;
  /** How long the picture is exposed: 1 for a room, less out of doors. */
  exposure = 1;

  /** Stages can share a renderer: each draws with its own light when it is its turn. */
  constructor(lit: Lit, on?: HTMLCanvasElement | OffscreenCanvas | THREE.WebGLRenderer) {
    const r = (this.renderer = on instanceof THREE.WebGLRenderer ? on : new THREE.WebGLRenderer({ canvas: on, antialias: true, powerPreference: "high-performance" }));
    r.toneMapping = THREE.ACESFilmicToneMapping;
    r.shadowMap.enabled = true;
    r.shadowMap.type = THREE.PCFSoftShadowMap;
    // Asking a shader for its log makes the page wait for the driver.
    r.debug.checkShaderErrors = false;
    this.light(lit);
    this.scene.add(this.sun, this.sun.target);
  }

  light(lit: Lit) {
    const pmrem = new THREE.PMREMGenerator(this.renderer);
    this.scene.environment?.dispose();
    const { sun, scene } = this;
    if (lit.place === "hall") {
      scene.environment = pmrem.fromScene(hall(), 0.02).texture;
      scene.environmentIntensity = 0.62;
      this.towards.set(-0.38, 0.86, 0.5).normalize();
      sun.color.set("#fff2df");
      sun.intensity = 2.1;
      this.exposure = 1;
    } else if (lit.place === "room") {
      scene.environment = null;
    } else {
      const { height, bearing } = lit.sun ?? SUN;
      const [h, b] = [THREE.MathUtils.degToRad(height), THREE.MathUtils.degToRad(bearing)];
      this.towards.set(Math.cos(h) * Math.sin(b), Math.sin(h), -Math.cos(h) * Math.cos(b));
      const sky = new Sky();
      sky.scale.setScalar(3000);
      const u = sky.material.uniforms;
      u.turbidity!.value = 2.2;
      u.rayleigh!.value = 1.5;
      u.mieCoefficient!.value = 0.0035;
      u.mieDirectionalG!.value = 0.78;
      if (lit.clouds) {
        u.uClouds = { value: lit.clouds };
        const end = "gl_FragColor = vec4( retColor, 1.0 );";
        if (!sky.material.fragmentShader.includes(end)) throw new Error("three's sky has changed");
        // The clouds' picture is a share of the sunlight that falls on them; the clear sky is a fifth as bright as they are, as it is.
        sky.material.fragmentShader = `uniform sampler2D uClouds;\n#define SUNLIGHT 5.0\n#define SKY 0.42\n${sky.material.fragmentShader.replace(end, `
			{
				float lift = asin( clamp( direction.y, 0.0, 1.0 ) ) / 1.5707963;
				// The lower half of the picture, first in its rows, says how much clear sky shows; the upper is the clouds' light.
				vec2 at = vec2( atan( direction.x, -direction.z ) / 6.2831853, clamp( pow( lift, 1.0 / 1.35 ), 0.002, 0.998 ) * 0.5 );
				vec4 clear = textureLod( uClouds, at, 0.0 ), sent = textureLod( uClouds, at + vec2( 0.0, 0.5 ), 0.0 );
				retColor = retColor * SKY * clear.r + sent.rgb * sent.rgb * SUNLIGHT;
			}
			${end}`)}`;
      }
      u.sunPosition!.value.copy(this.towards);
      const only = new THREE.Scene();
      only.add(sky);
      scene.environment = pmrem.fromScene(only, 0, 0.1, 5000).texture;
      scene.environmentIntensity = lit.clouds ? 0.95 : 0.5;
      scene.add(sky);
      sun.color.setRGB(1, 0.93 - 0.35 * Math.max(0, 0.3 - Math.sin(h)), 0.82 - 0.9 * Math.max(0, 0.35 - Math.sin(h)));
      sun.intensity = 5;
      this.exposure = 0.78;
      if (lit.haze) scene.fog = new THREE.FogExp2(0xa9bdd0, lit.haze);
    }
    pmrem.dispose();
    sun.castShadow = true;
    sun.shadow.mapSize.setScalar(lit.detail ?? 2048);
    this.shade(lit.shadow ?? { reach: 8, at: [0, 0, 0] });
  }
  /** Puts the true shadows round a place: its middle, and half the side of the square they cover. */
  shade({ reach, at }: { reach: number; at: readonly [number, number, number] }) {
    const { sun } = this;
    sun.shadow.bias = -0.0002;
    sun.shadow.normalBias = reach / 400;
    sun.shadow.radius = 4;
    const c = sun.shadow.camera;
    c.left = c.bottom = -reach;
    c.right = c.top = reach;
    c.near = 1;
    c.far = reach * 8;
    c.updateProjectionMatrix();
    sun.target.position.set(...at);
    sun.position.set(...at).addScaledVector(this.towards, reach * 4);
  }

  /** Lights a room by itself: takes what is seen from `at` as the light and the reflections of all that stands there. */
  bounce(at: [number, number, number], times = 1) {
    const { scene, renderer } = this;
    const pmrem = new THREE.PMREMGenerator(renderer);
    for (let i = 0; i < times; i++) {
      const last = scene.environment;
      scene.environment = pmrem.fromScene(scene, 0, 0.1, 60, { position: new THREE.Vector3(...at) }).texture;
      last?.dispose();
    }
    pmrem.dispose();
  }

  size(w: number, h: number, ratio = 1) {
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    if (this.shot) this.aim(this.shot, ...this.shift);
  }
  /** Points the camera. `right` and `up` move the subject off centre, as shares of the whole picture. */
  aim(shot: Shot, right = 0, up = 0) {
    const { camera } = this;
    this.shot = shot;
    this.shift = [right, up];
    const size = this.renderer.getSize(new THREE.Vector2());
    const own = size.x / size.y;
    const whole = this.frame || own;
    camera.aspect = whole;
    const narrow = Math.max(1, (shot.wide ?? 0) / whole);
    camera.fov = 2 * THREE.MathUtils.radToDeg(Math.atan(Math.tan(THREE.MathUtils.degToRad(shot.fov / 2)) * narrow));
    camera.position.set(...shot.eye);
    camera.lookAt(...shot.look);
    const far = camera.position.distanceTo(new THREE.Vector3(...shot.look));
    camera.near = Math.min(0.4, Math.max(0.03, far * 0.02));
    // The whole picture, scaled to cover the canvas, and the canvas's part of it from its middle. A shifted lens
    // rather than a turned camera, so uprights stay upright.
    const [wide, tall] = whole > own ? [size.y * whole, size.y] : [size.x, size.x / whole];
    camera.setViewOffset(wide, tall, (wide - size.x) / 2 - right * wide, (tall - size.y) / 2 + up * tall, size.x, size.y);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  }
  /** Where a point falls in the picture, as shares of its width and height from the top left. */
  spot(at: THREE.Vector3) {
    const p = at.clone().project(this.camera);
    return { x: (p.x + 1) / 2, y: (1 - p.y) / 2, seen: p.z < 1 };
  }
  draw() {
    this.renderer.toneMappingExposure = this.exposure;
    this.renderer.render(this.scene, this.camera);
  }
}
