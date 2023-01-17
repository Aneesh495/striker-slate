import { baselineWorldCoords, CarromBoardRenderer, worldToBaselineParam } from "./board.js";
import { RoomSnapshotView } from "./types.js";

export interface InputCallbacks {
  getSnapshot: () => RoomSnapshotView | null;
  onAimChanged: (baselineS: number, aimAngleRad: number, powerSpeed: number) => void;
  onStrikeRequested: () => void;
}

export class BoardInputController {
  private canvas: HTMLCanvasElement;
  private renderer: CarromBoardRenderer;
  private cb: InputCallbacks;
  private dragMode: "none" | "slide" | "sling" | "pan" = "none";
  private lastPan: [number, number] = [0, 0];
  public baselineS = 0;
  public aimAngleRad = Math.PI / 2;
  public powerSpeed = 220;

  constructor(
    canvas: HTMLCanvasElement,
    renderer: CarromBoardRenderer,
    cb: InputCallbacks
  ) {
    this.canvas = canvas;
    this.renderer = renderer;
    this.cb = cb;
    this.bindEvents();
  }

  private bindEvents(): void {
    this.canvas.addEventListener("pointerdown", (e) => {
      const snap = this.cb.getSnapshot();
      if (!snap) return;
      this.canvas.setPointerCapture(e.pointerId);
      if (e.button === 1 || e.shiftKey) {
        this.dragMode = "pan";
        this.lastPan = [e.clientX, e.clientY];
        return;
      }
      const [wx, wy] = this.renderer.clientToWorld(e.clientX, e.clientY);
      const [sx, sy] = baselineWorldCoords(snap.active_seat, this.baselineS);
      if (Math.hypot(wx - sx, wy - sy) <= 3.2) {
        this.dragMode = e.altKey ? "slide" : "sling";
      } else {
        this.dragMode = "slide";
        this.baselineS = worldToBaselineParam(snap.active_seat, wx, wy);
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      }
    });

    this.canvas.addEventListener("pointermove", (e) => {
      if (this.dragMode === "none") return;
      const snap = this.cb.getSnapshot();
      if (!snap) return;
      if (this.dragMode === "pan") {
        this.renderer.viewport.panX += e.clientX - this.lastPan[0];
        this.renderer.viewport.panY += e.clientY - this.lastPan[1];
        this.lastPan = [e.clientX, e.clientY];
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
        return;
      }
      const [wx, wy] = this.renderer.clientToWorld(e.clientX, e.clientY);
      if (this.dragMode === "slide") {
        this.baselineS = worldToBaselineParam(snap.active_seat, wx, wy);
      } else if (this.dragMode === "sling") {
        const [sx, sy] = baselineWorldCoords(snap.active_seat, this.baselineS);
        const dx = sx - wx;
        const dy = sy - wy;
        const dist = Math.hypot(dx, dy);
        if (dist > 0.6) {
          this.aimAngleRad = Math.atan2(dy, dx);
          this.powerSpeed = Math.max(25, Math.min(415, dist * 16.5));
        }
      }
      this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
    });

    this.canvas.addEventListener("pointerup", (e) => {
      if (this.dragMode === "sling") {
        const snap = this.cb.getSnapshot();
        const [wx, wy] = this.renderer.clientToWorld(e.clientX, e.clientY);
        if (snap) {
          const [sx, sy] = baselineWorldCoords(snap.active_seat, this.baselineS);
          if (Math.hypot(sx - wx, sy - wy) > 2.2) {
            this.cb.onStrikeRequested();
          }
        }
      }
      this.dragMode = "none";
    });

    this.canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      const factor = e.deltaY < 0 ? 1.08 : 0.92;
      this.renderer.viewport.zoom = Math.max(0.75, Math.min(2.6, this.renderer.viewport.zoom * factor));
      this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
    }, { passive: false });

    this.canvas.addEventListener("keydown", (e) => {
      if (e.key === "ArrowLeft" || e.key === "a" || e.key === "A") {
        this.baselineS = Math.max(-23.5, this.baselineS - 0.5);
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === "ArrowRight" || e.key === "d" || e.key === "D") {
        this.baselineS = Math.min(23.5, this.baselineS + 0.5);
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === "q" || e.key === "Q") {
        this.aimAngleRad += 0.03;
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === "e" || e.key === "E") {
        this.aimAngleRad -= 0.03;
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === "w" || e.key === "W" || e.key === "ArrowUp") {
        e.preventDefault();
        this.powerSpeed = Math.min(415, this.powerSpeed + 10);
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === "s" || e.key === "S" || e.key === "ArrowDown") {
        e.preventDefault();
        this.powerSpeed = Math.max(25, this.powerSpeed - 10);
        this.cb.onAimChanged(this.baselineS, this.aimAngleRad, this.powerSpeed);
      } else if (e.key === " " || e.key === "Enter") {
        e.preventDefault();
        this.cb.onStrikeRequested();
      }
    });
  }
}
