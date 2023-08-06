import { fetchRoomAnalysis, RoomAnalysisPayload } from "./csn_drawer.js";

export interface CsnValidationResponse {
  ok: boolean;
  moves?: number;
  profile?: string;
  round_trip?: string;
  error?: string;
}

/// Interactive CSN (Carrom Shot Notation) & Board Pattern Inspector panel.
export class ReplayInspectorController {
  private container: HTMLElement;
  private lastAnalysis: RoomAnalysisPayload | null = null;

  constructor(container: HTMLElement) {
    this.container = container;
    this.renderEmpty();
  }

  public async inspectRoom(roomId: string): Promise<void> {
    this.container.innerHTML = `<div class="muted-note">Loading CSN trace and pocket hanger scan...</div>`;
    try {
      const data = await fetchRoomAnalysis(roomId);
      this.lastAnalysis = data;
      this.renderPayload(data);
    } catch (err) {
      this.container.innerHTML = `<div class="muted-note">Replay analysis failed: ${String(err)}</div>`;
    }
  }

  public async validateCsnText(csnText: string): Promise<CsnValidationResponse> {
    const res = await fetch("/api/v1/coach/evaluate-csn", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ csn: csnText }),
    });
    return (await res.json()) as CsnValidationResponse;
  }

  private renderEmpty(): void {
    this.container.innerHTML = `<div class="muted-note">Click Refresh CSN / Patterns to inspect notation and hangers.</div>`;
  }

  private renderPayload(data: RoomAnalysisPayload): void {
    const ownHangers = data.patterns.own_hangers.length;
    const oppHangers = data.patterns.opp_hangers.length;
    const clusters = data.patterns.clusters.length;
    const blocked = data.patterns.blocked_own_pieces.length;

    const wrap = document.createElement("div");
    wrap.className = "csn-inspector";

    const summary = document.createElement("div");
    summary.className = "csn-stats mono";
    summary.textContent = `Own Hangers: ${ownHangers} | Opp Hangers: ${oppHangers} | Clusters: ${clusters} | Blocked: ${blocked}`;

    const pre = document.createElement("textarea");
    pre.className = "csn-textarea mono";
    pre.rows = 6;
    pre.value = data.csn_text;

    const btnRow = document.createElement("div");
    btnRow.className = "btn-row";

    const checkBtn = document.createElement("button");
    checkBtn.className = "btn btn-sm";
    checkBtn.textContent = "Validate CSN Round-Trip";

    const status = document.createElement("div");
    status.className = "muted-note mono";

    checkBtn.addEventListener("click", () => {
      void this.validateCsnText(pre.value)
        .then((resp) => {
          if (resp.ok) {
            status.textContent = `Valid CSN-v1: ${resp.moves ?? 0} move(s), profile=${resp.profile ?? "icf"}`;
            if (resp.round_trip) pre.value = resp.round_trip;
          } else {
            status.textContent = `CSN Error: ${resp.error ?? "invalid"}`;
          }
        })
        .catch((err) => {
          status.textContent = `Validation failed: ${String(err)}`;
        });
    });

    const copyBtn = document.createElement("button");
    copyBtn.className = "btn btn-sm";
    copyBtn.textContent = "Download .csn";
    copyBtn.addEventListener("click", () => {
      const blob = new Blob([pre.value], { type: "text/plain;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${this.lastAnalysis?.room_id ?? "match"}.csn`;
      a.click();
      URL.revokeObjectURL(url);
    });

    btnRow.appendChild(checkBtn);
    btnRow.appendChild(copyBtn);
    wrap.appendChild(summary);
    wrap.appendChild(pre);
    wrap.appendChild(btnRow);
    wrap.appendChild(status);

    this.container.innerHTML = "";
    this.container.appendChild(wrap);
  }
}
