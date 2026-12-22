/**
 * Paints a sheet of small pictures on the graphics card. Each is drawn on one smoothed cell and copied to its place: a
 * whole sheet drawn smoothed would hold ten times its own size in buffers for as long as it is kept.
 */
import * as THREE from "three";

export class Easel {
  private readonly cell: THREE.WebGLRenderTarget;
  private readonly sheet: THREE.WebGLRenderTarget;
  private readonly before: { target: THREE.WebGLRenderTarget | null; clear: THREE.Color; alpha: number; auto: boolean };

  /** `side` is a cell's in pixels, `ground` the color under the pictures, `count` how many sheets are painted at once. */
  constructor(
    private readonly renderer: THREE.WebGLRenderer,
    side: number,
    across: number,
    down: number,
    ground: THREE.Color,
    count = 1,
  ) {
    this.cell = new THREE.WebGLRenderTarget(side, side, { count, samples: 4 });
    this.sheet = new THREE.WebGLRenderTarget(side * across, side * down, {
      count,
      depthBuffer: false,
      generateMipmaps: true,
      minFilter: THREE.LinearMipmapLinearFilter,
      magFilter: THREE.LinearFilter,
      anisotropy: 4,
    });
    this.before = { target: renderer.getRenderTarget(), clear: renderer.getClearColor(new THREE.Color()), alpha: renderer.getClearAlpha(), auto: renderer.autoClear };
    renderer.autoClear = false;
    renderer.setClearColor(ground, 0);
    renderer.setRenderTarget(this.sheet);
    renderer.clear();
    // The smaller copies are made once, when every picture is there.
    for (const t of this.sheet.textures) t.generateMipmaps = false;
  }

  /** Paints a picture with its lower left corner at a pixel of the sheet. */
  paint(scene: THREE.Scene, eye: THREE.Camera, x: number, y: number) {
    this.renderer.setRenderTarget(this.cell);
    this.renderer.clear();
    this.renderer.render(scene, eye);
    const at = new THREE.Vector2(x, y);
    this.cell.textures.forEach((t, i) => this.renderer.copyTextureToTexture(t, this.sheet.textures[i]!, null, at));
  }

  /** Finishes the sheet, gives back the cell and leaves the renderer as it was. */
  done(): THREE.Texture[] {
    for (const t of this.sheet.textures) t.generateMipmaps = true;
    // Three.js makes the smaller copies at the end of a render, even one of nothing.
    this.renderer.setRenderTarget(this.sheet);
    this.renderer.render(new THREE.Scene(), new THREE.Camera());
    this.renderer.setRenderTarget(this.before.target);
    this.renderer.setClearColor(this.before.clear, this.before.alpha);
    this.renderer.autoClear = this.before.auto;
    this.cell.dispose();
    return this.sheet.textures;
  }
}
