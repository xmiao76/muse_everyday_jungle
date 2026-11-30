// Canvas board view. The base image always comes from the shared Rust
// renderer (same pixels as the Arena entrant); the shell only adds
// selection/hover/legal-move overlays and the slide animation.
import { renderFrame, type Snapshot } from './engine';

export const BOARD_W = 448;
export const BOARD_H = 576;
export const TILE = 64;

export class BoardView {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private img: ImageData;
  flipped = false;
  selected: number | null = null;
  hover: number | null = null;
  legal: [number, number][] = [];
  animating = false;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('no 2d context');
    this.ctx = ctx;
    this.img = ctx.createImageData(BOARD_W, BOARD_H);
  }

  /** Wire square under a pointer event, or null. */
  eventSquare(ev: PointerEvent): number | null {
    const r = this.canvas.getBoundingClientRect();
    const x = ((ev.clientX - r.left) / r.width) * BOARD_W;
    const y = ((ev.clientY - r.top) / r.height) * BOARD_H;
    if (x < 0 || y < 0 || x >= BOARD_W || y >= BOARD_H) return null;
    const c = Math.floor(x / TILE);
    const rr = Math.floor(y / TILE);
    const cell = rr * 7 + c;
    return this.flipped ? 62 - cell : cell;
  }

  /** Draw a settled (or progress) frame plus overlays. */
  draw(snap: Snapshot, progress = 1000, toPlayOverride?: 'red' | 'blue') {
    const view: Snapshot = toPlayOverride ? { ...snap, to_play: toPlayOverride } : snap;
    const px = renderFrame(view, this.flipped, progress);
    this.img.data.set(px);
    this.ctx.putImageData(this.img, 0, 0);
    this.drawOverlays(snap);
  }

  private cellCenter(sq: number): [number, number] {
    const cell = this.flipped ? 62 - sq : sq;
    const c = cell % 7, r = Math.floor(cell / 7);
    return [c * TILE + 32, r * TILE + 32];
  }

  private drawOverlays(snap: Snapshot) {
    const ctx = this.ctx;
    // legal destinations for the selection
    if (this.selected != null) {
      const [sx, sy] = this.cellCenter(this.selected);
      ctx.save();
      ctx.strokeStyle = '#f6d47c';
      ctx.lineWidth = 4;
      ctx.beginPath();
      ctx.arc(sx, sy, 29, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
      for (const [s, d] of this.legal) {
        if (s !== this.selected) continue;
        const [dx, dy] = this.cellCenter(d);
        const isCap = snap.board[d] != null;
        ctx.save();
        if (isCap) {
          ctx.strokeStyle = '#e74c3c';
          ctx.lineWidth = 5;
          ctx.beginPath();
          ctx.arc(dx, dy, 26, 0, Math.PI * 2);
          ctx.stroke();
          ctx.fillStyle = 'rgba(231,76,60,0.85)';
          ctx.beginPath();
          ctx.arc(dx, dy, 7, 0, Math.PI * 2);
          ctx.fill();
        } else {
          ctx.fillStyle = 'rgba(46,125,50,0.9)';
          ctx.strokeStyle = 'rgba(255,255,255,0.9)';
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.arc(dx, dy, 9, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
        ctx.restore();
      }
    }
    // hover ring
    if (this.hover != null && this.hover !== this.selected) {
      const [hx, hy] = this.cellCenter(this.hover);
      ctx.save();
      ctx.strokeStyle = 'rgba(255,255,255,0.75)';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(hx, hy, 29, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }
  }

  /** Slide animation for a committed move, then settle. ~200ms. */
  async animateMove(snap: Snapshot): Promise<void> {
    if (this.animating) { this.draw(snap); return; }
    this.animating = true;
    try {
      const steps = [220, 470, 720, 1000];
      for (const p of steps) {
        this.draw(snap, p);
        await new Promise((r) => requestAnimationFrame(r));
      }
    } finally {
      this.animating = false;
    }
  }
}
