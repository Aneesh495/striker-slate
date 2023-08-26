import { RoomSnapshotView, Seat } from "./types.js";

export interface TurnTimelineEntry {
  ply: number;
  seq: number;
  seat: Seat;
  whiteScore: number;
  blackScore: number;
  whiteRemaining: number;
  blackRemaining: number;
  stateHashShort: string;
}

/// Tracks turn-by-turn match progression in the browser client and renders
/// a compact historical ply ledger with active turn highlight.
export class MatchHistoryDrawer {
  private entries: TurnTimelineEntry[] = [];
  private container: HTMLElement | null;

  constructor(container: HTMLElement | null) {
    this.container = container;
  }

  public recordSnapshot(snap: RoomSnapshotView): void {
    if (snap.ply_count === 0) {
      this.entries = [];
    }
    const exists = this.entries.some((e) => e.seq === snap.seq);
    if (!exists) {
      const wRem = snap.pieces.filter((p) => p.on_board && p.color === "White").length;
      const bRem = snap.pieces.filter((p) => p.on_board && p.color === "Black").length;
      this.entries.push({
        ply: snap.ply_count,
        seq: snap.seq,
        seat: snap.active_seat,
        whiteScore: snap.scores[0],
        blackScore: snap.scores[1],
        whiteRemaining: wRem,
        blackRemaining: bRem,
        stateHashShort: snap.state_hash.slice(0, 8),
      });
    }
    this.render();
  }

  public getEntries(): TurnTimelineEntry[] {
    return [...this.entries];
  }

  private render(): void {
    if (!this.container) return;
    if (this.entries.length === 0) {
      this.container.innerHTML = `<div class="muted-note">No plies recorded yet.</div>`;
      return;
    }

    const recent = this.entries.slice(-10).reverse();
    const rows = recent
      .map(
        (e) =>
          `<div class="history-row mono"><span>#${e.ply} (${e.seat})</span><span>W:${e.whiteRemaining} B:${e.blackRemaining}</span><span>${e.whiteScore}-${e.blackScore}</span><span>${e.stateHashShort}</span></div>`
      )
      .join("");

    this.container.innerHTML = `<div class="history-list">${rows}</div>`;
  }
}
