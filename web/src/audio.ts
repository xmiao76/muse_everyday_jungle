// Synthesized jungle sounds (WebAudio, no assets). Unlocked on first gesture.
export class JungleAudio {
  private ctx: AudioContext | null = null;
  private muted = false;

  unlock() {
    try {
      if (!this.ctx) this.ctx = new AudioContext();
      if (this.ctx.state === 'suspended') void this.ctx.resume();
    } catch { /* audio unavailable: stay silent */ }
  }
  setMuted(m: boolean) { this.muted = m; }
  isMuted() { return this.muted; }

  private tone(freq: number, dur: number, type: OscillatorType, gain: number, when = 0, slide = 0) {
    if (this.muted || !this.ctx) return;
    try {
      const t = this.ctx.currentTime + when;
      const o = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      o.type = type;
      o.frequency.setValueAtTime(freq, t);
      if (slide) o.frequency.exponentialRampToValueAtTime(Math.max(30, freq + slide), t + dur);
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(gain, t + 0.015);
      g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
      o.connect(g).connect(this.ctx.destination);
      o.start(t); o.stop(t + dur + 0.05);
    } catch { /* ignore */ }
  }

  move() { this.tone(320, 0.12, 'triangle', 0.18, 0, 120); }
  select() { this.tone(520, 0.06, 'sine', 0.08); }
  capture() {
    this.tone(200, 0.2, 'sawtooth', 0.14, 0, -80);
    this.tone(140, 0.25, 'triangle', 0.16, 0.03, -40);
  }
  win() {
    this.tone(392, 0.16, 'triangle', 0.2);
    this.tone(523, 0.16, 'triangle', 0.2, 0.14);
    this.tone(659, 0.3, 'triangle', 0.22, 0.28);
  }
  lose() {
    this.tone(330, 0.18, 'triangle', 0.16);
    this.tone(247, 0.18, 'triangle', 0.16, 0.16);
    this.tone(196, 0.34, 'triangle', 0.18, 0.32);
  }
  draw() { this.tone(440, 0.2, 'sine', 0.15); this.tone(440, 0.2, 'sine', 0.15, 0.25); }
}
