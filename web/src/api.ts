import {
  BotSuggestResp,
  CreateRoomReq,
  CreateRoomResp,
  PuzzleItem,
  RoomSnapshotView,
  SubmitShotReq,
  SubmitShotResp,
} from "./types.js";

export class StrikerApiClient {
  private ws: WebSocket | null = null;
  private onSnapshotCb: ((snap: RoomSnapshotView) => void) | null = null;
  private onConnCb: ((connected: boolean) => void) | null = null;

  public async listPuzzles(): Promise<PuzzleItem[]> {
    const res = await fetch("/api/puzzles");
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return res.json() as Promise<PuzzleItem[]>;
  }

  public async createRoom(req: CreateRoomReq): Promise<CreateRoomResp> {
    const res = await fetch("/api/rooms", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(req),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as CreateRoomResp;
  }

  public async getRoom(roomId: string): Promise<RoomSnapshotView> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}`);
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as RoomSnapshotView;
  }

  public async submitShot(roomId: string, req: SubmitShotReq): Promise<SubmitShotResp> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/shot`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(req),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as SubmitShotResp;
  }

  public async suggestBot(roomId: string, difficulty: string): Promise<BotSuggestResp> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/bot-suggest`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ schema_version: 1, difficulty, strategy: "noise-aware-search" }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as BotSuggestResp;
  }

  public async stepBot(roomId: string): Promise<SubmitShotResp> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/bot-step`, {
      method: "POST",
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as SubmitShotResp;
  }

  public async nextBoard(roomId: string): Promise<RoomSnapshotView> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/next-board`, {
      method: "POST",
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as RoomSnapshotView;
  }

  public async syncSince(roomId: string, fromPly: number): Promise<{ snapshot: RoomSnapshotView }> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/sync?from_ply=${fromPly}`);
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data as { snapshot: RoomSnapshotView };
  }

  public async exportReplay(roomId: string): Promise<unknown> {
    const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/replay`);
    const data = await res.json();
    if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
    return data;
  }

  public connectWebSocket(
    roomId: string,
    onSnapshot: (snap: RoomSnapshotView) => void,
    onConn: (ok: boolean) => void
  ): void {
    this.onSnapshotCb = onSnapshot;
    this.onConnCb = onConn;
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${window.location.host}/ws?room=${encodeURIComponent(roomId)}`);
    ws.onopen = () => {
      if (this.onConnCb) this.onConnCb(true);
    };
    ws.onclose = () => {
      if (this.onConnCb) this.onConnCb(false);
    };
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(String(ev.data)) as { type?: string; snapshot?: RoomSnapshotView };
        if (msg.type === "snapshot" && msg.snapshot && this.onSnapshotCb) {
          this.onSnapshotCb(msg.snapshot);
        }
      } catch {
        // Ignore malformed non-snapshot frames
      }
    };
    this.ws = ws;
  }
}
