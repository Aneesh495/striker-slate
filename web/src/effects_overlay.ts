export interface ImpactShockwave {
  xCm: number;
  yCm: number;
  color: string;
  birthMs: number;
  durationMs: number;
  maxRadiusCm: number;
}

/// Manages transient Canvas 2D impact shockwaves and corner-pocket capture pulse
/// indicators in physical board centimeter coordinates.
export class BoardEffectsLayer {
  private waves: ImpactShockwave[] = [];

  public spawnShockwave(xCm: number, yCm: number, color = "#e09f3e", maxRadiusCm = 5.2): void {
    this.waves.push({
      xCm,
      yCm,
      color,
      birthMs: performance.now(),
      durationMs: 420,
      maxRadiusCm,
    });
  }

  public spawnPocketPulse(pocketIndex: number): void {
    const off = 34.4;
    const coords: [number, number][] = [
      [off, off],
      [-off, off],
      [-off, -off],
      [off, -off],
    ];
    const [x, y] = coords[pocketIndex % 4];
    this.spawnShockwave(x, y, "#5ce098", 6.5);
  }

  public hasActiveAnimations(): boolean {
    const now = performance.now();
    this.waves = this.waves.filter((w) => now - w.birthMs < w.durationMs);
    return this.waves.length > 0;
  }

  public drawOverlay(ctx: CanvasRenderingContext2D): void {
    const now = performance.now();
    this.waves = this.waves.filter((w) => now - w.birthMs < w.durationMs);
    if (this.waves.length === 0) return;

    ctx.save();
    for (const w of this.waves) {
      const t = (now - w.birthMs) / w.durationMs;
      const r = 1.6 + t * w.maxRadiusCm;
      const alpha = Math.max(0, 1 - t);
      ctx.beginPath();
      ctx.arc(w.xCm, w.yCm, r, 0, Math.PI * 2);
      ctx.strokeStyle = w.color;
      ctx.globalAlpha = alpha * 0.75;
      ctx.lineWidth = 0.25 * (1 - 0.5 * t);
      ctx.stroke();
    }
    ctx.restore();
  }
}
