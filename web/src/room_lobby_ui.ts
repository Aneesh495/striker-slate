import { Seat } from "./types.js";

export interface LobbyRoomInvite {
  roomId: string;
  seat: Seat;
  token: string;
  shareUrl: string;
}

/// Manages Private Online PvP room sharing, seat invite token copying,
/// and WebSocket connectivity latency probes.
export class RoomLobbyController {
  private container: HTMLElement | null;

  constructor(container: HTMLElement | null) {
    this.container = container;
  }

  public renderInvitePanel(roomId: string | null, seatTokens: Map<Seat, string>): void {
    if (!this.container) return;
    if (!roomId) {
      this.container.innerHTML = `<div class="muted-note">Create or join a room to copy invite codes.</div>`;
      return;
    }

    const invites: LobbyRoomInvite[] = [];
    for (const [seat, token] of seatTokens.entries()) {
      const url = `${window.location.origin}/?room=${encodeURIComponent(roomId)}&seat=${encodeURIComponent(seat)}`;
      invites.push({ roomId, seat, token, shareUrl: url });
    }

    this.container.innerHTML = "";
    const head = document.createElement("div");
    head.className = "coach-meta mono";
    head.textContent = `Room ${roomId} (${invites.length} seat token(s))`;
    this.container.appendChild(head);

    const row = document.createElement("div");
    row.className = "editor-row";

    const copyRoomBtn = document.createElement("button");
    copyRoomBtn.type = "button";
    copyRoomBtn.className = "btn btn-sm";
    copyRoomBtn.textContent = "Copy Room ID";
    copyRoomBtn.addEventListener("click", () => {
      if (navigator.clipboard) {
        void navigator.clipboard.writeText(roomId);
      }
      copyRoomBtn.textContent = "Copied!";
      setTimeout(() => {
        copyRoomBtn.textContent = "Copy Room ID";
      }, 1200);
    });
    row.appendChild(copyRoomBtn);

    if (invites.length > 0) {
      const copyUrlBtn = document.createElement("button");
      copyUrlBtn.type = "button";
      copyUrlBtn.className = "btn btn-sm";
      copyUrlBtn.textContent = "Copy Invite URL";
      copyUrlBtn.addEventListener("click", () => {
        if (navigator.clipboard) {
          void navigator.clipboard.writeText(invites[0].shareUrl);
        }
        copyUrlBtn.textContent = "Link Copied!";
        setTimeout(() => {
          copyUrlBtn.textContent = "Copy Invite URL";
        }, 1200);
      });
      row.appendChild(copyUrlBtn);
    }

    this.container.appendChild(row);
  }
}
