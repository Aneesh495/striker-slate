import { ShotFrameView } from "./types.js";

export interface EnergyTimelinePoint {
  timeS: number;
  kineticProxy: number;
  activeCount: number;
}

/// Computes normalized frame-by-frame kinetic speed proxy and active body counts
/// directly from recorded `ShotFrameView` steps.
export function extractFrameKinematics(frames: ShotFrameView[]): EnergyTimelinePoint[] {
  if (frames.length < 2) {
    return [];
  }
  const points: EnergyTimelinePoint[] = [];
  for (let i = 1; i < frames.length; i++) {
    const prev = frames[i - 1];
    const curr = frames[i];
    const dt = Math.max(1e-4, curr.time_s - prev.time_s);
    let sumV2 = 0;
    let activeCount = 0;
    const count = Math.min(prev.bodies.length, curr.bodies.length);
    for (let b = 0; b < count; b++) {
      const [a0, x0, y0] = prev.bodies[b];
      const [a1, x1, y1] = curr.bodies[b];
      if (a1) activeCount++;
      if (a0 && a1) {
        const vx = (x1 - x0) / dt;
        const vy = (y1 - y0) / dt;
        const mass = b === 19 ? 15.0 : 5.5;
        sumV2 += 0.5 * mass * (vx * vx + vy * vy);
      }
    }
    points.push({
      timeS: curr.time_s,
      kineticProxy: sumV2 / 1000.0,
      activeCount,
    });
  }
  return points;
}

export function renderKinematicsSparklineSvg(frames: ShotFrameView[]): string {
  const pts = extractFrameKinematics(frames);
  if (pts.length === 0) {
    return `<div class="muted-note">Execute a shot to inspect kinetic dissipation profile.</div>`;
  }

  const w = 320;
  const h = 84;
  const pad = 8;
  const maxE = Math.max(1e-3, ...pts.map((p) => p.kineticProxy));
  const maxT = Math.max(1e-3, pts[pts.length - 1].timeS);

  const coords = pts
    .map((p) => {
      const x = pad + (p.timeS / maxT) * (w - 2 * pad);
      const y = h - pad - (p.kineticProxy / maxE) * (h - 2 * pad);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  const areaCoords = `${pad},${h - pad} ${coords} ${w - pad},${h - pad}`;
  const peakE = maxE.toFixed(1);
  const endE = pts[pts.length - 1].kineticProxy.toFixed(2);

  return `
    <div class="sparkline-card">
      <div class="sparkline-hdr mono">
        <span>Kinetic Decay (k-ergs)</span>
        <span>Peak ${peakE} -> ${endE} | ${maxT.toFixed(2)}s</span>
      </div>
      <svg viewBox="0 0 ${w} ${h}" class="sparkline-svg" role="img" aria-label="Kinetic Energy Decay Curve">
        <polygon points="${areaCoords}" fill="rgba(224, 159, 62, 0.20)" />
        <polyline points="${coords}" fill="none" stroke="#e09f3e" stroke-width="2.0" />
      </svg>
    </div>
  `;
}

export function renderWinProbTimelineSvg(winProbsWhite: number[]): string {
  if (winProbsWhite.length === 0) {
    return `<div class="muted-note">Win probability history populates after ply 1.</div>`;
  }
  const w = 320;
  const h = 72;
  const pad = 6;
  const coords = winProbsWhite
    .map((p, idx) => {
      const x =
        winProbsWhite.length === 1
          ? w * 0.5
          : pad + (idx / (winProbsWhite.length - 1)) * (w - 2 * pad);
      const y = h - pad - Math.max(0, Math.min(1, p)) * (h - 2 * pad);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
  const midY = (h * 0.5).toFixed(1);
  const latest = (winProbsWhite[winProbsWhite.length - 1] * 100).toFixed(1);

  return `
    <div class="sparkline-card">
      <div class="sparkline-hdr mono">
        <span>White Win Estimate</span>
        <span>${latest}% (Plies: ${winProbsWhite.length})</span>
      </div>
      <svg viewBox="0 0 ${w} ${h}" class="sparkline-svg" role="img" aria-label="Win Probability History">
        <line x1="${pad}" y1="${midY}" x2="${w - pad}" y2="${midY}" stroke="rgba(255,255,255,0.18)" stroke-dasharray="3 3" />
        <polyline points="${coords}" fill="none" stroke="#5ce098" stroke-width="2.0" />
      </svg>
    </div>
  `;
}
