import { StrikerApiClient } from "./api.js";
import { CarromAudioEngine } from "./audio_haptics.js";
import { AimOverlayState, CarromBoardRenderer } from "./board.js";
import { CoachPanelController } from "./coach_panel.js";
import { fetchRoomAnalysis } from "./csn_drawer.js";
import { createEmptyEditorState, placeNextAvailablePiece } from "./editor.js";
import { CustomBoardEditorController } from "./editor_panel.js";
import { renderAuditBadgeList } from "./foul_audit_view.js";
import { BoardInputController } from "./input.js";
import { KeyboardHudManager } from "./keyboard_hud.js";
import { MatchHistoryDrawer } from "./match_history_ui.js";
import { renderPhysicsLabHtml } from "./physics_lab_ui.js";
import { PuzzleBrowserController } from "./puzzle_browser.js";
import { ReplayInspectorController } from "./replay_inspector_ui.js";
import { RoomLobbyController } from "./room_lobby_ui.js";
import { ProceduralCarromSynth } from "./sound_synth.js";
import { renderKinematicsSparklineSvg, renderWinProbTimelineSvg } from "./telemetry_charts.js";
import { renderShotTelemetrySvg } from "./telemetry_panel.js";
import { TournamentDoublesPanel } from "./tournament_view.js";
import {
  BotDifficulty,
  BotSuggestResp,
  GameMode,
  RoomSnapshotView,
  RulesProfileKind,
  Seat,
  ShotFrameView,
} from "./types.js";

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`Missing DOM element #${id}`);
  return el as T;
}

class StrikerSlateApp {
  private api = new StrikerApiClient();
  private audio = new CarromAudioEngine();
  private synth = new ProceduralCarromSynth();
  private editorState = createEmptyEditorState();
  private lastBotSug: BotSuggestResp | null = null;
  private coachPanel: CoachPanelController;
  private tournamentPanel: TournamentDoublesPanel;
  private editorStudio: CustomBoardEditorController;
  private csnInspector: ReplayInspectorController;
  private puzzleBrowser: PuzzleBrowserController;
  private matchHistory: MatchHistoryDrawer;
  private roomLobby: RoomLobbyController;
  private keyboardHud = new KeyboardHudManager();
  private winProbHistory: number[] = [0.5];
  private canvas = byId<HTMLCanvasElement>("carrom-canvas");
  private renderer = new CarromBoardRenderer(this.canvas);
  private input: BoardInputController;

  private roomId: string | null = null;
  private seatTokens = new Map<Seat, string>();
  private snapshot: RoomSnapshotView | null = null;
  private activeReplayFrame: ShotFrameView | null = null;
  private arcHistory: [number, number][] = [];
  private showAids = true;
  private animating = false;

  constructor() {
    this.input = new BoardInputController(this.canvas, this.renderer, {
      getSnapshot: () => this.snapshot,
      onAimChanged: (s, ang, spd) => {
        this.syncSlidersFromInput(s, ang, spd);
        this.draw();
      },
      onStrikeRequested: () => {
        void this.handleStrike();
      },
    });
    this.coachPanel = new CoachPanelController(
      byId("coach-candidates-box"),
      (sCm, angleRad, speedCmS) => {
        this.input.baselineS = sCm;
        this.input.aimAngleRad = angleRad;
        this.input.powerSpeed = speedCmS;
        this.syncSlidersFromInput(sCm, angleRad, speedCmS);
        this.draw();
      }
    );
    this.tournamentPanel = new TournamentDoublesPanel(
      byId("seat-rotation-box"),
      document.getElementById("preset-select") as HTMLSelectElement | null
    );
    this.editorStudio = new CustomBoardEditorController(byId("editor-studio-box"), {
      onCustomBoardChanged: (ed) => {
        this.editorState = ed;
        this.draw();
      },
      onStatusMessage: (msg) => this.setLiveStatus(msg),
    });
    this.csnInspector = new ReplayInspectorController(byId("csn-inspector-box"));
    this.puzzleBrowser = new PuzzleBrowserController(byId("puzzle-browser-box"), (puzzleId) => {
      byId<HTMLSelectElement>("mode-select").value = "training-puzzle";
      byId("puzzle-row").classList.remove("hidden");
      byId<HTMLSelectElement>("puzzle-select").value = puzzleId;
      void this.createMatch();
    });
    this.matchHistory = new MatchHistoryDrawer(document.getElementById("ply-history-box"));
    this.roomLobby = new RoomLobbyController(document.getElementById("lobby-invite-box"));
    this.canvas.addEventListener("click", (ev) => {
      if (!this.editorStudio.isActive()) return;
      const [wx, wy] = this.renderer.clientToWorld(ev.clientX, ev.clientY);
      this.editorStudio.handleCanvasClick(wx, wy, ev.shiftKey);
    });
    this.bindUi();
    void this.tournamentPanel.loadPresets();
    void this.initPuzzlesAndStart();
  }

  private async initPuzzlesAndStart(): Promise<void> {
    try {
      const puzzles = await this.api.listPuzzles();
      const sel = byId<HTMLSelectElement>("puzzle-select");
      sel.innerHTML = "";
      for (const p of puzzles) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = `${p.title} (${p.difficulty})`;
        sel.appendChild(opt);
      }
      this.puzzleBrowser.setPuzzles(puzzles);
    } catch {
      // Ignore if offline before server boot
    }
    await this.createMatch();
  }

  private bindUi(): void {
    const modeSel = byId<HTMLSelectElement>("mode-select");
    modeSel.addEventListener("change", () => {
      const mode = modeSel.value as GameMode;
      byId("puzzle-row").classList.toggle("hidden", mode !== "training-puzzle");
      byId("bot-diff-row").classList.toggle(
        "hidden",
        mode !== "solo-pve" && mode !== "bot-vs-bot"
      );
    });

    byId("new-match-btn").addEventListener("click", () => {
      void this.createMatch();
    });
    byId("join-room-btn").addEventListener("click", () => {
      const code = window.prompt("Enter Room ID (e.g., ss-0065):");
      if (code && code.trim()) {
        void this.joinRoom(code.trim());
      }
    });

    const sBase = byId<HTMLInputElement>("slider-baseline");
    const sAng = byId<HTMLInputElement>("slider-angle");
    const sPow = byId<HTMLInputElement>("slider-power");
    const onSlider = () => {
      this.input.baselineS = Number(sBase.value);
      this.input.aimAngleRad = (Number(sAng.value) * Math.PI) / 180;
      this.input.powerSpeed = Number(sPow.value);
      this.syncSlidersFromInput(
        this.input.baselineS,
        this.input.aimAngleRad,
        this.input.powerSpeed
      );
      this.draw();
    };
    sBase.addEventListener("input", onSlider);
    sAng.addEventListener("input", onSlider);
    sPow.addEventListener("input", onSlider);

    byId<HTMLInputElement>("aid-toggle").addEventListener("change", (e) => {
      this.showAids = (e.target as HTMLInputElement).checked;
      this.draw();
    });
    byId<HTMLInputElement>("sound-toggle").addEventListener("change", (e) => {
      this.synth.muted = !(e.target as HTMLInputElement).checked;
    });
    byId("coach-refresh-btn").addEventListener("click", () => {
      if (this.roomId) {
        void this.coachPanel.refreshRoomCoach(this.roomId);
      }
    });
    byId("csn-refresh-btn").addEventListener("click", () => {
      if (this.roomId) {
        void this.csnInspector.inspectRoom(this.roomId);
      }
    });

    byId("shoot-btn").addEventListener("click", () => void this.handleStrike());
    byId("suggest-btn").addEventListener("click", () => void this.handleBotSuggest());
    byId("bot-step-btn").addEventListener("click", () => void this.handleBotStep());
    byId("next-board-btn").addEventListener("click", () => void this.handleNextBoard());
    byId("sync-btn").addEventListener("click", () => void this.handleSync());
    byId("export-replay-btn").addEventListener("click", () => void this.handleExportReplay());

    const scrubber = byId<HTMLInputElement>("replay-scrubber");
    scrubber.addEventListener("input", () => {
      if (!this.snapshot || this.snapshot.last_frames.length === 0) return;
      const idx = Number(scrubber.value);
      const frame = this.snapshot.last_frames[idx];
      if (frame) {
        this.activeReplayFrame = frame;
        byId("replay-time").textContent = `${frame.time_s.toFixed(2)} s`;
        this.draw();
      }
    });

    byId("replay-play-btn").addEventListener("click", () => {
      if (this.snapshot && this.snapshot.last_frames.length > 0) {
        void this.playFrames(this.snapshot.last_frames);
      }
    });

    byId("zoom-in-btn").addEventListener("click", () => {
      this.renderer.viewport.zoom = Math.min(2.6, this.renderer.viewport.zoom * 1.15);
      byId("zoom-label").textContent = `${Math.round(this.renderer.viewport.zoom * 100)}%`;
      this.draw();
    });
    byId("zoom-out-btn").addEventListener("click", () => {
      this.renderer.viewport.zoom = Math.max(0.75, this.renderer.viewport.zoom / 1.15);
      byId("zoom-label").textContent = `${Math.round(this.renderer.viewport.zoom * 100)}%`;
      this.draw();
    });
    byId("zoom-reset-btn").addEventListener("click", () => {
      this.renderer.viewport = { zoom: 1.0, panX: 0, panY: 0 };
      byId("zoom-label").textContent = "100%";
      this.draw();
    });
  }

  private async createMatch(): Promise<void> {
    const mode = byId<HTMLSelectElement>("mode-select").value as GameMode;
    const rawRules = byId<HTMLSelectElement>("rules-select").value;
    const doubles = rawRules === "icf-doubles";
    const rules_profile: RulesProfileKind =
      rawRules === "icf-doubles"
        ? "icf-official"
        : (rawRules as RulesProfileKind);
    const surface_profile = byId<HTMLSelectElement>("surface-select").value;
    const bot_difficulty = byId<HTMLSelectElement>("bot-diff-select").value as BotDifficulty;
    const puzzle_id =
      mode === "training-puzzle"
        ? byId<HTMLSelectElement>("puzzle-select").value || null
        : null;
    const enable_aim_noise = byId<HTMLInputElement>("noise-toggle").checked;

    try {
      const resp = await this.api.createRoom({
        schema_version: 1,
        mode,
        rules_profile: mode === "training-puzzle" ? "training-puzzle" : rules_profile,
        doubles,
        surface_profile,
        bot_difficulty,
        bot_strategy: "noise-aware-search",
        puzzle_id,
        enable_aim_noise,
        seed: Date.now() % 1_000_000,
      });
      this.roomId = resp.room_id;
      this.seatTokens.clear();
      for (const [s, tok] of resp.seat_tokens) {
        this.seatTokens.set(s, tok);
      }
      this.roomLobby.renderInvitePanel(resp.room_id, this.seatTokens);
      this.applySnapshot(resp.snapshot);
      this.api.connectWebSocket(
        resp.room_id,
        (snap) => this.applySnapshot(snap),
        (ok) => {
          const badge = byId("conn-badge");
          badge.textContent = ok ? "Connected (WS)" : "Polling / Reconnecting";
          badge.className = ok ? "pill pill-ok" : "pill pill-warn";
        }
      );
      this.setLiveStatus(`Created room ${resp.room_id} (${resp.snapshot.rules_label}).`);
    } catch (err) {
      this.setLiveStatus(`Failed to create match: ${String(err)}`);
    }
  }

  private async joinRoom(roomId: string): Promise<void> {
    try {
      const snap = await this.api.getRoom(roomId);
      this.roomId = roomId;
      this.applySnapshot(snap);
      this.api.connectWebSocket(
        roomId,
        (s) => this.applySnapshot(s),
        (ok) => {
          const badge = byId("conn-badge");
          badge.textContent = ok ? "Connected (WS)" : "Disconnected";
          badge.className = ok ? "pill pill-ok" : "pill pill-warn";
        }
      );
      this.setLiveStatus(`Joined room ${roomId} at ply ${snap.ply_count}.`);
    } catch (err) {
      this.setLiveStatus(`Could not join room: ${String(err)}`);
    }
  }

  private async handleStrike(): Promise<void> {
    if (!this.roomId || !this.snapshot || this.animating) return;
    const seat = this.snapshot.active_seat;
    const token = this.seatTokens.get(seat) ?? "local-host";
    try {
      this.audio.playStrikeClick(this.input.powerSpeed);
      this.synth.playStrike(this.input.powerSpeed);
      const resp = await this.api.submitShot(this.roomId, {
        schema_version: 1,
        player_token: token,
        seq: this.snapshot.seq + 1,
        seat,
        baseline_s_cm: this.input.baselineS,
        aim_angle_rad: this.input.aimAngleRad,
        power_speed_cm_s: this.input.powerSpeed,
        claim_queen: false,
      });
      await this.playFrames(resp.snapshot.last_frames);
      this.applySnapshot(resp.snapshot);
      const evStr = JSON.stringify(resp.snapshot.last_audit_events);
      if (evStr.includes("PiecePocketed")) {
        this.audio.playPocketChime();
        this.synth.playPocketDrop();
        this.renderer.effects.spawnPocketPulse(0);
      } else if (evStr.includes("StrikerFaultDue")) {
        this.synth.playFoulChime();
      } else {
        this.synth.playCoinClack(0.5);
      }
      if (this.snapshot.mode === "solo-pve" && this.snapshot.active_team === "Black") {
        setTimeout(() => void this.handleBotStep(), 300);
      }
    } catch (err) {
      this.setLiveStatus(`Shot rejected: ${String(err)}`);
    }
  }

  private async handleBotSuggest(): Promise<void> {
    if (!this.roomId) return;
    try {
      const diff = byId<HTMLSelectElement>("bot-diff-select").value;
      const sug = await this.api.suggestBot(this.roomId, diff);
      this.lastBotSug = sug;
      this.input.baselineS = sug.baseline_s_cm;
      this.input.aimAngleRad = sug.aim_angle_rad;
      this.input.powerSpeed = sug.power_speed_cm_s;
      this.syncSlidersFromInput(sug.baseline_s_cm, sug.aim_angle_rad, sug.power_speed_cm_s);
      renderShotTelemetrySvg(byId("bot-telemetry"), this.snapshot, this.lastBotSug);
      if (this.roomId) {
        void fetchRoomAnalysis(this.roomId).catch(() => undefined);
        void placeNextAvailablePiece;
        void this.editorState;
      }
      this.draw();
    } catch (err) {
      this.setLiveStatus(`Bot suggestion failed: ${String(err)}`);
    }
  }

  private async handleBotStep(): Promise<void> {
    if (!this.roomId || this.animating) return;
    try {
      const resp = await this.api.stepBot(this.roomId);
      await this.playFrames(resp.snapshot.last_frames);
      this.applySnapshot(resp.snapshot);
    } catch (err) {
      this.setLiveStatus(`Bot step failed: ${String(err)}`);
    }
  }

  private async handleNextBoard(): Promise<void> {
    if (!this.roomId) return;
    try {
      const snap = await this.api.nextBoard(this.roomId);
      this.applySnapshot(snap);
    } catch (err) {
      this.setLiveStatus(`Advance board failed: ${String(err)}`);
    }
  }

  private async handleSync(): Promise<void> {
    if (!this.roomId || !this.snapshot) return;
    try {
      const res = await this.api.syncSince(this.roomId, this.snapshot.ply_count);
      this.applySnapshot(res.snapshot);
      this.setLiveStatus(`Synchronized at ply ${res.snapshot.ply_count} (${res.snapshot.state_hash.slice(0, 12)}).`);
    } catch (err) {
      this.setLiveStatus(`Sync failed: ${String(err)}`);
    }
  }

  private async handleExportReplay(): Promise<void> {
    if (!this.roomId) return;
    const data = await this.api.exportReplay(this.roomId);
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${this.roomId}-replay.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  private async playFrames(frames: ShotFrameView[]): Promise<void> {
    if (frames.length === 0) return;
    this.animating = true;
    this.arcHistory = frames
      .filter((f) => f.bodies.length > 19 && f.bodies[19][0])
      .map((f) => [f.bodies[19][1], f.bodies[19][2]]);
    const scrubber = byId<HTMLInputElement>("replay-scrubber");
    scrubber.max = String(Math.max(0, frames.length - 1));
    for (let i = 0; i < frames.length; i++) {
      this.activeReplayFrame = frames[i];
      scrubber.value = String(i);
      byId("replay-time").textContent = `${frames[i].time_s.toFixed(2)} s`;
      this.draw();
      await new Promise((r) => setTimeout(r, 16));
    }
    this.activeReplayFrame = null;
    this.animating = false;
  }

  private applySnapshot(snap: RoomSnapshotView): void {
    this.snapshot = snap;
    this.activeReplayFrame = null;

    byId("room-code-badge").textContent = `Room: ${snap.room_id}`;
    const rBadge = byId("rules-badge");
    rBadge.textContent = snap.rules_label;
    rBadge.className = snap.is_competition_official ? "pill pill-official" : "pill";
    byId("surface-badge").textContent = snap.surface_label;

    byId("turn-banner").textContent = `Active Seat: ${snap.active_seat} (${snap.active_team} Team)`;
    byId("score-white").textContent = String(snap.scores[0]);
    byId("score-black").textContent = String(snap.scores[1]);
    const wLeft = snap.pieces.filter((p) => p.on_board && p.color === "White").length;
    const bLeft = snap.pieces.filter((p) => p.on_board && p.color === "Black").length;
    byId("left-white").textContent = `${wLeft} on board | Due: ${snap.pending_dues[0]}`;
    byId("left-black").textContent = `${bLeft} on board | Due: ${snap.pending_dues[1]}`;
    byId("board-num").textContent = String(snap.board_number);
    byId("turn-num").textContent = String(snap.turn_index);
    byId("queen-status").textContent = JSON.stringify(snap.queen_state);
    byId("state-hash").textContent = snap.state_hash.slice(0, 14);
    byId("next-board-btn").classList.toggle("hidden", snap.board_end_summary === null);

    // Orient inward default angle for active seat
    const inward =
      snap.active_seat === "South"
        ? Math.PI / 2
        : snap.active_seat === "East"
        ? Math.PI
        : snap.active_seat === "North"
        ? -Math.PI / 2
        : 0;
    this.input.aimAngleRad = inward;
    if (snap.legal_intervals_cm.length > 0) {
      const [lo, hi] = snap.legal_intervals_cm[0];
      if (!this.isPlacementLegal(this.input.baselineS, snap)) {
        this.input.baselineS = 0.5 * (lo + hi);
      }
    }
    this.syncSlidersFromInput(
      this.input.baselineS,
      this.input.aimAngleRad,
      this.input.powerSpeed
    );

    const scrubber = byId<HTMLInputElement>("replay-scrubber");
    scrubber.max = String(Math.max(0, snap.last_frames.length - 1));
    scrubber.value = scrubber.max;

    const list = byId<HTMLUListElement>("audit-log");
    renderAuditBadgeList(list, snap.last_audit_events);
    void this.keyboardHud;

    const diff = (bLeft - wLeft) * 0.45 + (snap.scores[0] - snap.scores[1]) * 0.2;
    const estProb = 1 / (1 + Math.exp(-diff));
    if (snap.ply_count === 0) {
      this.winProbHistory = [0.5];
    } else if (this.winProbHistory.length <= snap.ply_count) {
      this.winProbHistory.push(estProb);
    }
    this.tournamentPanel.renderSeatRotation(snap);
    this.matchHistory.recordSnapshot(snap);
    byId("kinematics-chart-box").innerHTML = renderKinematicsSparklineSvg(snap.last_frames);
    byId("winprob-chart-box").innerHTML = renderWinProbTimelineSvg(this.winProbHistory);

    this.draw();
  }

  private isPlacementLegal(s: number, snap: RoomSnapshotView): boolean {
    return snap.legal_intervals_cm.some(([lo, hi]) => s >= lo - 1e-4 && s <= hi + 1e-4);
  }

  private syncSlidersFromInput(s: number, ang: number, spd: number): void {
    byId<HTMLInputElement>("slider-baseline").value = s.toFixed(1);
    byId("val-baseline").textContent = `${s.toFixed(1)} cm`;
    const deg = (ang * 180) / Math.PI;
    byId<HTMLInputElement>("slider-angle").value = deg.toFixed(1);
    byId("val-angle").textContent = `${deg.toFixed(1)} deg`;
    byId<HTMLInputElement>("slider-power").value = spd.toFixed(0);
    byId("val-power").textContent = `${spd.toFixed(0)} cm/s`;
    byId("zoom-label").textContent = `${Math.round(this.renderer.viewport.zoom * 100)}%`;
    const surfId = (document.getElementById("surface-select") as HTMLSelectElement | null)?.value ?? "tournament-powdered";
    byId("physics-lab-box").innerHTML = renderPhysicsLabHtml(surfId, spd);
  }

  private setLiveStatus(msg: string): void {
    byId("live-status").textContent = msg;
  }

  private draw(): void {
    const legal = this.snapshot
      ? this.isPlacementLegal(this.input.baselineS, this.snapshot)
      : true;
    const aim: AimOverlayState = {
      baselineS: this.input.baselineS,
      aimAngleRad: this.input.aimAngleRad,
      powerSpeed: this.input.powerSpeed,
      showAids: this.showAids,
      isLegalPlacement: legal,
    };
    const effectiveSnap =
      this.snapshot && this.editorStudio.isActive()
        ? { ...this.snapshot, pieces: this.editorStudio.state.pieces }
        : this.snapshot;
    this.renderer.render(effectiveSnap, aim, this.activeReplayFrame, this.arcHistory);
  }
}

window.addEventListener("DOMContentLoaded", () => {
  new StrikerSlateApp();
});
