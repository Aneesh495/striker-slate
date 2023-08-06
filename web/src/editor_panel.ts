import { CustomEditorState, createEmptyEditorState, placeNextAvailablePiece, removeNearestPiece } from "./editor.js";
import { PieceColor } from "./types.js";

export interface EditorPanelHooks {
  onCustomBoardChanged: (editor: CustomEditorState) => void;
  onStatusMessage: (msg: string) => void;
}

/// Interactive Custom Board & Puzzle Studio controller managing palette selection,
/// piece placement/removal on canvas coordinates, and JSON puzzle export.
export class CustomBoardEditorController {
  public state: CustomEditorState = createEmptyEditorState();
  private hooks: EditorPanelHooks;
  private rootEl: HTMLElement;

  constructor(rootEl: HTMLElement, hooks: EditorPanelHooks) {
    this.rootEl = rootEl;
    this.hooks = hooks;
    this.renderUi();
  }

  public isActive(): boolean {
    return this.state.active;
  }

  public handleCanvasClick(xCm: number, yCm: number, removeMode: boolean): boolean {
    if (!this.state.active) return false;
    if (removeMode) {
      const removed = removeNearestPiece(this.state, xCm, yCm);
      this.hooks.onStatusMessage(
        removed ? `Removed piece near (${xCm.toFixed(1)}, ${yCm.toFixed(1)}).` : "No piece under cursor."
      );
      this.hooks.onCustomBoardChanged(this.state);
      this.renderUi();
      return true;
    }

    const res = placeNextAvailablePiece(this.state, xCm, yCm);
    this.hooks.onStatusMessage(res.reason);
    if (res.ok) {
      this.hooks.onCustomBoardChanged(this.state);
      this.renderUi();
    }
    return true;
  }

  public exportPuzzleJson(): string {
    const active = this.state.pieces.filter((p) => p.on_board);
    return JSON.stringify(
      {
        schema_version: 1,
        active_seat: this.state.activeSeat,
        piece_count: active.length,
        pieces: active,
      },
      null,
      2
    );
  }

  private setColor(c: PieceColor): void {
    this.state.selectedColor = c;
    this.renderUi();
  }

  private renderUi(): void {
    const activeCount = this.state.pieces.filter((p) => p.on_board).length;
    const wCount = this.state.pieces.filter((p) => p.on_board && p.color === "White").length;
    const bCount = this.state.pieces.filter((p) => p.on_board && p.color === "Black").length;
    const qCount = this.state.pieces.filter((p) => p.on_board && p.color === "Queen").length;

    this.rootEl.innerHTML = `
      <div class="editor-panel">
        <div class="editor-row">
          <button type="button" id="ed-toggle-btn" class="btn btn-sm ${this.state.active ? "btn-accent" : ""}">
            ${this.state.active ? "Exit Board Editor" : "Open Board Studio"}
          </button>
          <button type="button" id="ed-clear-btn" class="btn btn-sm">Clear Pieces</button>
          <button type="button" id="ed-export-btn" class="btn btn-sm">Export JSON</button>
        </div>
        <div class="editor-row ${this.state.active ? "" : "hidden"}">
          <button type="button" data-color="White" class="btn btn-sm ed-color-btn ${this.state.selectedColor === "White" ? "btn-primary" : ""}">White (${wCount}/9)</button>
          <button type="button" data-color="Black" class="btn btn-sm ed-color-btn ${this.state.selectedColor === "Black" ? "btn-primary" : ""}">Black (${bCount}/9)</button>
          <button type="button" data-color="Queen" class="btn btn-sm ed-color-btn ${this.state.selectedColor === "Queen" ? "btn-primary" : ""}">Queen (${qCount}/1)</button>
        </div>
        <div class="muted-note mono">Placed: ${activeCount}/19 (Click board while active; Shift+Click removes)</div>
      </div>
    `;

    this.rootEl.querySelector("#ed-toggle-btn")?.addEventListener("click", () => {
      this.state.active = !this.state.active;
      this.hooks.onStatusMessage(
        this.state.active
          ? `Board Studio active (${this.state.selectedColor}). Click board to place disks.`
          : "Returned to match shooting mode."
      );
      this.hooks.onCustomBoardChanged(this.state);
      this.renderUi();
    });

    this.rootEl.querySelector("#ed-clear-btn")?.addEventListener("click", () => {
      const keepActive = this.state.active;
      this.state = createEmptyEditorState();
      this.state.active = keepActive;
      this.hooks.onCustomBoardChanged(this.state);
      this.renderUi();
    });

    this.rootEl.querySelector("#ed-export-btn")?.addEventListener("click", () => {
      const payload = this.exportPuzzleJson();
      const blob = new Blob([payload], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "custom-carrom-setup.json";
      a.click();
      URL.revokeObjectURL(url);
      this.hooks.onStatusMessage("Exported custom board setup JSON.");
    });

    this.rootEl.querySelectorAll<HTMLButtonElement>(".ed-color-btn").forEach((btn) => {
      btn.addEventListener("click", () => {
        const col = (btn.dataset.color as PieceColor) || "White";
        this.setColor(col);
      });
    });
  }
}
