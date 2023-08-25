import { BoardEffectsLayer } from "./effects_overlay.js";
import { PieceView, RoomSnapshotView, Seat, ShotFrameView } from "./types.js";

export interface AimOverlayState {
  baselineS: number;
  aimAngleRad: number;
  powerSpeed: number;
  showAids: boolean;
  isLegalPlacement: boolean;
}

export interface BoardViewport {
  zoom: number;
  panX: number;
  panY: number;
}

const HALF_BOARD_CM = 37.0;
const FRAME_WIDTH_CM = 6.5;
const OUTER_HALF_CM = HALF_BOARD_CM + FRAME_WIDTH_CM;
const POCKET_OFFSET_CM = 34.4;
const POCKET_RADIUS_CM = 2.225;
const BASELINE_OFFSET_CM = 25.26;
const BASELINE_HALF_LEN_CM = 23.5;
const BASELINE_BAND_HALF = 1.59;
const COIN_RADIUS_CM = 1.55;
const STRIKER_RADIUS_CM = 2.05;

export function baselineWorldCoords(seat: Seat, sCm: number): [number, number] {
  switch (seat) {
    case "South":
      return [sCm, -BASELINE_OFFSET_CM];
    case "East":
      return [BASELINE_OFFSET_CM, sCm];
    case "North":
      return [-sCm, BASELINE_OFFSET_CM];
    case "West":
      return [-BASELINE_OFFSET_CM, -sCm];
  }
}

export function worldToBaselineParam(seat: Seat, wx: number, wy: number): number {
  let s = 0;
  switch (seat) {
    case "South":
      s = wx;
      break;
    case "East":
      s = wy;
      break;
    case "North":
      s = -wx;
      break;
    case "West":
      s = -wy;
      break;
  }
  return Math.max(-BASELINE_HALF_LEN_CM, Math.min(BASELINE_HALF_LEN_CM, s));
}

export class CarromBoardRenderer {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  public viewport: BoardViewport = { zoom: 1.0, panX: 0, panY: 0 };
  public effects: BoardEffectsLayer = new BoardEffectsLayer();

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    const context = canvas.getContext("2d");
    if (!context) {
      throw new Error("2D canvas context unavailable");
    }
    this.ctx = context;
  }

  public clientToWorld(clientX: number, clientY: number): [number, number] {
    const rect = this.canvas.getBoundingClientRect();
    const nx = ((clientX - rect.left) / rect.width) * this.canvas.width;
    const ny = ((clientY - rect.top) / rect.height) * this.canvas.height;
    const scale = this.baseScale() * this.viewport.zoom;
    const cx = this.canvas.width * 0.5 + this.viewport.panX;
    const cy = this.canvas.height * 0.5 + this.viewport.panY;
    const wx = (nx - cx) / scale;
    const wy = -(ny - cy) / scale;
    return [wx, wy];
  }

  private baseScale(): number {
    return (Math.min(this.canvas.width, this.canvas.height) * 0.94) / (2 * OUTER_HALF_CM);
  }

  public render(
    snap: RoomSnapshotView | null,
    aim: AimOverlayState,
    replayFrame: ShotFrameView | null,
    arcHistory: [number, number][]
  ): void {
    const ctx = this.ctx;
    const w = this.canvas.width;
    const h = this.canvas.height;
    ctx.clearRect(0, 0, w, h);

    ctx.save();
    const scale = this.baseScale() * this.viewport.zoom;
    ctx.translate(w * 0.5 + this.viewport.panX, h * 0.5 + this.viewport.panY);
    // Flip Y so +Y is North (upward) in Carrom world coordinates
    ctx.scale(scale, -scale);

    this.drawTableSurface(ctx);
    this.drawMarkings(ctx);

    if (snap) {
      this.drawActiveBaselineHighlight(ctx, snap, aim);
    }

    if (arcHistory.length >= 2) {
      this.drawShotArc(ctx, arcHistory);
    }

    if (replayFrame) {
      this.drawFrameBodies(ctx, replayFrame, snap?.pieces ?? []);
    } else if (snap) {
      for (const piece of snap.pieces) {
        if (piece.on_board) {
          this.drawPiece(ctx, piece);
        }
      }
      const [sx, sy] = baselineWorldCoords(snap.active_seat, aim.baselineS);
      this.drawStriker(ctx, sx, sy, aim.isLegalPlacement);
      if (aim.showAids) {
        this.drawAimOverlays(ctx, sx, sy, aim, snap.pieces);
      }
    }

    this.effects.drawOverlay(ctx);
    ctx.restore();
  }

  private drawTableSurface(ctx: CanvasRenderingContext2D): void {
    // Outer hardwood frame
    const rOuter = OUTER_HALF_CM;
    ctx.fillStyle = "#2b1d14";
    this.roundRect(ctx, -rOuter, -rOuter, 2 * rOuter, 2 * rOuter, 3.2);
    ctx.fill();

    ctx.lineWidth = 0.45;
    ctx.strokeStyle = "#4d3524";
    ctx.stroke();

    // Inner birch playing surface
    const rPlay = HALF_BOARD_CM;
    const grad = ctx.createRadialGradient(0, 0, 4, 0, 0, 48);
    grad.addColorStop(0, "#f5e6c8");
    grad.addColorStop(0.75, "#edd8b1");
    grad.addColorStop(1, "#e2c89b");
    ctx.fillStyle = grad;
    this.roundRect(ctx, -rPlay, -rPlay, 2 * rPlay, 2 * rPlay, 2.6);
    ctx.fill();

    // Subtle rail shadow
    ctx.lineWidth = 0.35;
    ctx.strokeStyle = "rgba(40, 22, 10, 0.45)";
    ctx.stroke();

    // Four recessed corner pockets
    const corners: [number, number][] = [
      [POCKET_OFFSET_CM, POCKET_OFFSET_CM],
      [-POCKET_OFFSET_CM, POCKET_OFFSET_CM],
      [-POCKET_OFFSET_CM, -POCKET_OFFSET_CM],
      [POCKET_OFFSET_CM, -POCKET_OFFSET_CM],
    ];
    for (const [px, py] of corners) {
      ctx.beginPath();
      ctx.arc(px, py, POCKET_RADIUS_CM, 0, Math.PI * 2);
      ctx.fillStyle = "#11161b";
      ctx.fill();
      ctx.lineWidth = 0.22;
      ctx.strokeStyle = "#5a3f28";
      ctx.stroke();
    }
  }

  private drawMarkings(ctx: CanvasRenderingContext2D): void {
    // Center red circle (3.18 cm diameter) and outer circle (17.0 cm diameter)
    ctx.beginPath();
    ctx.arc(0, 0, 1.59, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(182, 52, 46, 0.85)";
    ctx.fill();
    ctx.lineWidth = 0.16;
    ctx.strokeStyle = "#221d1a";
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(0, 0, 8.5, 0, Math.PI * 2);
    ctx.lineWidth = 0.18;
    ctx.strokeStyle = "#2a231e";
    ctx.stroke();

    // Four ICF baselines with twin parallel lines and end base circles
    const seats: Seat[] = ["South", "East", "North", "West"];
    for (const seat of seats) {
      ctx.save();
      const rot =
        seat === "South"
          ? 0
          : seat === "East"
          ? Math.PI / 2
          : seat === "North"
          ? Math.PI
          : -Math.PI / 2;
      ctx.rotate(rot);

      ctx.strokeStyle = "#221c18";
      ctx.lineWidth = 0.26;
      ctx.beginPath();
      ctx.moveTo(-BASELINE_HALF_LEN_CM, -BASELINE_OFFSET_CM - BASELINE_BAND_HALF);
      ctx.lineTo(BASELINE_HALF_LEN_CM, -BASELINE_OFFSET_CM - BASELINE_BAND_HALF);
      ctx.stroke();

      ctx.lineWidth = 0.14;
      ctx.beginPath();
      ctx.moveTo(-BASELINE_HALF_LEN_CM, -BASELINE_OFFSET_CM + BASELINE_BAND_HALF);
      ctx.lineTo(BASELINE_HALF_LEN_CM, -BASELINE_OFFSET_CM + BASELINE_BAND_HALF);
      ctx.stroke();

      for (const sx of [-BASELINE_HALF_LEN_CM, BASELINE_HALF_LEN_CM]) {
        ctx.beginPath();
        ctx.arc(sx, -BASELINE_OFFSET_CM, 1.59, 0, Math.PI * 2);
        ctx.fillStyle = "#b6342e";
        ctx.fill();
        ctx.lineWidth = 0.16;
        ctx.strokeStyle = "#221c18";
        ctx.stroke();
      }
      ctx.restore();
    }

    // Four diagonal foul arrows pointing toward pockets
    const arrowCorners: [number, number][] = [
      [1, 1],
      [-1, 1],
      [-1, -1],
      [1, -1],
    ];
    ctx.strokeStyle = "rgba(38, 30, 24, 0.55)";
    ctx.lineWidth = 0.14;
    for (const [sx, sy] of arrowCorners) {
      ctx.beginPath();
      ctx.moveTo(sx * 10.5, sy * 10.5);
      ctx.lineTo(sx * 28.5, sy * 28.5);
      ctx.stroke();
    }
  }

  private drawActiveBaselineHighlight(
    ctx: CanvasRenderingContext2D,
    snap: RoomSnapshotView,
    _aim: AimOverlayState
  ): void {
    for (const [lo, hi] of snap.legal_intervals_cm) {
      const [x1, y1] = baselineWorldCoords(snap.active_seat, lo);
      const [x2, y2] = baselineWorldCoords(snap.active_seat, hi);
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.strokeStyle = "rgba(55, 178, 108, 0.45)";
      ctx.lineWidth = 0.85;
      ctx.lineCap = "round";
      ctx.stroke();
    }
  }

  private drawPiece(ctx: CanvasRenderingContext2D, piece: PieceView): void {
    ctx.beginPath();
    ctx.arc(piece.x_cm, piece.y_cm, COIN_RADIUS_CM, 0, Math.PI * 2);
    if (piece.color === "White") {
      ctx.fillStyle = "#f7f1e3";
      ctx.fill();
      ctx.lineWidth = 0.18;
      ctx.strokeStyle = "#b5a486";
      ctx.stroke();
    } else if (piece.color === "Black") {
      ctx.fillStyle = "#262b30";
      ctx.fill();
      ctx.lineWidth = 0.18;
      ctx.strokeStyle = "#0f1215";
      ctx.stroke();
    } else {
      ctx.fillStyle = "#c0322c";
      ctx.fill();
      ctx.lineWidth = 0.18;
      ctx.strokeStyle = "#761814";
      ctx.stroke();
    }
    // Inner lathe groove detail
    ctx.beginPath();
    ctx.arc(piece.x_cm, piece.y_cm, COIN_RADIUS_CM * 0.62, 0, Math.PI * 2);
    ctx.lineWidth = 0.11;
    ctx.strokeStyle =
      piece.color === "White" ? "rgba(120, 96, 62, 0.45)" : "rgba(255, 255, 255, 0.22)";
    ctx.stroke();
  }

  private drawStriker(ctx: CanvasRenderingContext2D, x: number, y: number, legal: boolean): void {
    ctx.beginPath();
    ctx.arc(x, y, STRIKER_RADIUS_CM, 0, Math.PI * 2);
    ctx.fillStyle = legal ? "#4b6277" : "#a83832";
    ctx.fill();
    ctx.lineWidth = 0.24;
    ctx.strokeStyle = legal ? "#e8eef4" : "#ffd2ce";
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(x, y, STRIKER_RADIUS_CM * 0.55, 0, Math.PI * 2);
    ctx.lineWidth = 0.18;
    ctx.strokeStyle = "#e09f3e";
    ctx.stroke();
  }

  private drawAimOverlays(
    ctx: CanvasRenderingContext2D,
    sx: number,
    sy: number,
    aim: AimOverlayState,
    pieces: PieceView[]
  ): void {
    const dx = Math.cos(aim.aimAngleRad);
    const dy = Math.sin(aim.aimAngleRad);
    const wallLim = HALF_BOARD_CM - STRIKER_RADIUS_CM;

    // Raycast against walls and coins for ghost striker placement
    let bestT = 120.0;
    let hitWall: "x" | "y" | null = null;
    if (dx > 1e-6) {
      const tx = (wallLim - sx) / dx;
      if (tx > 0 && tx < bestT) {
        bestT = tx;
        hitWall = "x";
      }
    } else if (dx < -1e-6) {
      const tx = (-wallLim - sx) / dx;
      if (tx > 0 && tx < bestT) {
        bestT = tx;
        hitWall = "x";
      }
    }
    if (dy > 1e-6) {
      const ty = (wallLim - sy) / dy;
      if (ty > 0 && ty < bestT) {
        bestT = ty;
        hitWall = "y";
      }
    } else if (dy < -1e-6) {
      const ty = (-wallLim - sy) / dy;
      if (ty > 0 && ty < bestT) {
        bestT = ty;
        hitWall = "y";
      }
    }

    const sumR = STRIKER_RADIUS_CM + COIN_RADIUS_CM;
    let hitCoin: PieceView | null = null;
    for (const p of pieces) {
      if (!p.on_board) continue;
      const rx = sx - p.x_cm;
      const ry = sy - p.y_cm;
      const b = rx * dx + ry * dy;
      const c = rx * rx + ry * ry - sumR * sumR;
      const disc = b * b - c;
      if (disc >= 0) {
        const t = -b - Math.sqrt(disc);
        if (t > 0.01 && t < bestT) {
          bestT = t;
          hitCoin = p;
          hitWall = null;
        }
      }
    }

    const gx = sx + dx * bestT;
    const gy = sy + dy * bestT;

    // Incident aim ray
    ctx.save();
    ctx.setLineDash([0.8, 0.7]);
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(gx, gy);
    ctx.strokeStyle = "rgba(242, 183, 73, 0.9)";
    ctx.lineWidth = 0.24;
    ctx.stroke();

    // Ghost striker circle
    ctx.setLineDash([]);
    ctx.beginPath();
    ctx.arc(gx, gy, STRIKER_RADIUS_CM, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(242, 183, 73, 0.65)";
    ctx.lineWidth = 0.18;
    ctx.stroke();

    // Post-contact target line or bank reflection preview
    if (hitCoin) {
      const nx = hitCoin.x_cm - gx;
      const ny = hitCoin.y_cm - gy;
      const len = Math.hypot(nx, ny) || 1;
      ctx.beginPath();
      ctx.moveTo(hitCoin.x_cm, hitCoin.y_cm);
      ctx.lineTo(hitCoin.x_cm + (nx / len) * 18, hitCoin.y_cm + (ny / len) * 18);
      ctx.strokeStyle = "rgba(92, 224, 152, 0.85)";
      ctx.lineWidth = 0.24;
      ctx.stroke();
    } else if (hitWall) {
      const rdx = hitWall === "x" ? -dx : dx;
      const rdy = hitWall === "y" ? -dy : dy;
      ctx.setLineDash([0.6, 0.6]);
      ctx.beginPath();
      ctx.moveTo(gx, gy);
      ctx.lineTo(gx + rdx * 22, gy + rdy * 22);
      ctx.strokeStyle = "rgba(120, 195, 255, 0.75)";
      ctx.lineWidth = 0.2;
      ctx.stroke();
    }
    ctx.restore();
  }

  private drawShotArc(ctx: CanvasRenderingContext2D, pts: [number, number][]): void {
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(pts[0][0], pts[0][1]);
    for (let i = 1; i < pts.length; i++) {
      ctx.lineTo(pts[i][0], pts[i][1]);
    }
    ctx.strokeStyle = "rgba(224, 159, 62, 0.48)";
    ctx.lineWidth = 0.35;
    ctx.stroke();
    ctx.restore();
  }

  private drawFrameBodies(
    ctx: CanvasRenderingContext2D,
    frame: ShotFrameView,
    refPieces: PieceView[]
  ): void {
    for (let i = 0; i < 19 && i < frame.bodies.length; i++) {
      const [active, x, y] = frame.bodies[i];
      if (!active) continue;
      const color = refPieces[i]?.color ?? (i < 9 ? "White" : i < 18 ? "Black" : "Queen");
      this.drawPiece(ctx, { id: i, color, on_board: true, x_cm: x, y_cm: y });
    }
    if (frame.bodies.length > 19) {
      const [sActive, sx, sy] = frame.bodies[19];
      if (sActive) {
        this.drawStriker(ctx, sx, sy, true);
      }
    }
  }

  private roundRect(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    w: number,
    h: number,
    r: number
  ): void {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + r);
    ctx.lineTo(x + w, y + h - r);
    ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    ctx.lineTo(x + r, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - r);
    ctx.lineTo(x, y + r);
    ctx.quadraticCurveTo(x, y, x + r, y);
    ctx.closePath();
  }
}
