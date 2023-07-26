export interface CoachCandidateRow {
  rank: number;
  family: string;
  s_cm: number;
  angle_deg: number;
  speed_cm_s: number;
  det_utility: number;
  noisy_utility: number;
  p_pocket: number;
  p_foul: number;
}

export interface RoomPatternsPayload {
  open_hangers?: unknown[];
  clusters?: unknown[];
  white_pocketing_routes?: number;
  black_pocketing_routes?: number;
}

export interface RoomCoachResponse {
  ok: boolean;
  room_id: string;
  seq: number;
  patterns?: RoomPatternsPayload;
  candidates: CoachCandidateRow[];
}

export class CoachPanelController {
  private container: HTMLElement;
  private onApplyCandidate: (sCm: number, angleRad: number, speedCmS: number) => void;

  constructor(
    container: HTMLElement,
    onApplyCandidate: (sCm: number, angleRad: number, speedCmS: number) => void
  ) {
    this.container = container;
    this.onApplyCandidate = onApplyCandidate;
  }

  public async refreshRoomCoach(roomId: string): Promise<void> {
    this.container.innerHTML = `<div class="muted-note">Running noise-aware tactical sweep...</div>`;
    try {
      const res = await fetch(`/api/v1/coach/room?room=${encodeURIComponent(roomId)}`);
      const data = (await res.json()) as RoomCoachResponse;
      if (!res.ok || !data.ok) {
        this.container.innerHTML = `<div class="muted-note">Coach analysis unavailable for room ${roomId}.</div>`;
        return;
      }
      this.renderCandidates(data);
    } catch (err) {
      this.container.innerHTML = `<div class="muted-note">Coach request failed: ${String(err)}</div>`;
    }
  }

  public renderCandidates(data: RoomCoachResponse): void {
    if (data.candidates.length === 0) {
      this.container.innerHTML = `<div class="muted-note">No tactical candidates returned for seq ${data.seq}.</div>`;
      return;
    }

    const hangerCount = data.patterns?.open_hangers?.length ?? 0;
    const clusterCount = data.patterns?.clusters?.length ?? 0;

    const wrapper = document.createElement("div");
    wrapper.className = "coach-wrap";

    const meta = document.createElement("div");
    meta.className = "coach-meta mono";
    meta.textContent = `Seq ${data.seq} | Hangers: ${hangerCount} | Clusters: ${clusterCount}`;
    wrapper.appendChild(meta);

    const list = document.createElement("div");
    list.className = "coach-list";

    for (const c of data.candidates) {
      const row = document.createElement("div");
      row.className = "coach-row";

      const title = document.createElement("div");
      title.className = "coach-row-head";
      title.innerHTML = `<strong>#${c.rank} ${escapeHtml(c.family)}</strong> <span class="mono">E[U]=${c.noisy_utility.toFixed(2)} (Det ${c.det_utility.toFixed(2)})</span>`;

      const specs = document.createElement("div");
      specs.className = "coach-row-specs mono";
      specs.textContent = `s=${c.s_cm.toFixed(1)}cm  a=${c.angle_deg.toFixed(1)}deg  v=${c.speed_cm_s.toFixed(0)}cm/s  P(pot)=${(c.p_pocket * 100).toFixed(0)}%  P(foul)=${(c.p_foul * 100).toFixed(0)}%`;

      const barTrack = document.createElement("div");
      barTrack.className = "prob-track";
      const potFill = document.createElement("div");
      potFill.className = "prob-fill-pot";
      potFill.style.width = `${Math.max(4, Math.min(100, c.p_pocket * 100))}%`;
      barTrack.appendChild(potFill);

      const btn = document.createElement("button");
      btn.className = "btn btn-sm coach-apply-btn";
      btn.textContent = "Load Aim";
      btn.addEventListener("click", () => {
        this.onApplyCandidate(c.s_cm, (c.angle_deg * Math.PI) / 180, c.speed_cm_s);
      });

      row.appendChild(title);
      row.appendChild(specs);
      row.appendChild(barTrack);
      row.appendChild(btn);
      list.appendChild(row);
    }

    wrapper.appendChild(list);
    this.container.innerHTML = "";
    this.container.appendChild(wrapper);
  }
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
