import { RoomSnapshotView, Seat } from "./types.js";

export interface BoardPresetItem {
  id: string;
  title: string;
  description: string;
}

export class TournamentDoublesPanel {
  private seatRingEl: HTMLElement;
  private presetSelectEl: HTMLSelectElement | null;

  constructor(seatRingEl: HTMLElement, presetSelectEl: HTMLSelectElement | null) {
    this.seatRingEl = seatRingEl;
    this.presetSelectEl = presetSelectEl;
  }

  public async loadPresets(): Promise<void> {
    if (!this.presetSelectEl) return;
    try {
      const res = await fetch("/api/v1/presets");
      const data = (await res.json()) as { ok?: boolean; presets?: BoardPresetItem[] };
      if (!res.ok || !data.ok || !data.presets) return;
      this.presetSelectEl.innerHTML = "";
      for (const p of data.presets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.title;
        this.presetSelectEl.appendChild(opt);
      }
    } catch {
      // Presets optional before server responds
    }
  }

  public renderSeatRotation(snap: RoomSnapshotView): void {
    const order: Seat[] = ["South", "East", "North", "West"];
    const nextSeat = snap.doubles_enabled
      ? order[(order.indexOf(snap.active_seat) + 1) % 4]
      : snap.active_seat === "South"
      ? "North"
      : snap.active_seat === "North"
      ? "South"
      : snap.active_seat === "East"
      ? "West"
      : "East";

    const seatsHtml = order
      .map((s) => {
        const isCurrent = s === snap.active_seat;
        const isNext = s === nextSeat;
        const team = s === "South" || s === "North" ? "W" : "B";
        const cls = isCurrent
          ? "seat-chip seat-active"
          : isNext
          ? "seat-chip seat-next"
          : "seat-chip";
        return `<span class="${cls}">${s} (${team})${isCurrent ? " *" : isNext ? " ->" : ""}</span>`;
      })
      .join("");

    const modeTag = snap.doubles_enabled
      ? "ICF Doubles Order (Right-Hand Rotation)"
      : "Singles Order (Opposite Seats)";
    this.seatRingEl.innerHTML = `
      <div class="seat-mode-tag mono">${modeTag}</div>
      <div class="seat-chip-row">${seatsHtml}</div>
    `;
  }
}
