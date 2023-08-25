import { PuzzleItem } from "./types.js";

export interface PuzzleSolveRecord {
  puzzleId: string;
  attempts: number;
  solved: boolean;
}

/// Manages searchable training puzzle catalog filtering, persisted completion badges,
/// and direct puzzle room launching.
export class PuzzleBrowserController {
  private container: HTMLElement;
  private puzzles: PuzzleItem[] = [];
  private records = new Map<string, PuzzleSolveRecord>();
  private onLaunchPuzzle: (puzzleId: string) => void;

  constructor(container: HTMLElement, onLaunchPuzzle: (puzzleId: string) => void) {
    this.container = container;
    this.onLaunchPuzzle = onLaunchPuzzle;
    this.loadSavedRecords();
  }

  public setPuzzles(list: PuzzleItem[]): void {
    this.puzzles = list;
    this.render("all");
  }

  public markAttempt(puzzleId: string, solved: boolean): void {
    const prev = this.records.get(puzzleId) ?? { puzzleId, attempts: 0, solved: false };
    const updated: PuzzleSolveRecord = {
      puzzleId,
      attempts: prev.attempts + 1,
      solved: prev.solved || solved,
    };
    this.records.set(puzzleId, updated);
    this.persistRecords();
    this.render("all");
  }

  private loadSavedRecords(): void {
    try {
      const raw = window.localStorage.getItem("ss_puzzle_progress_v1");
      if (!raw) return;
      const arr = JSON.parse(raw) as PuzzleSolveRecord[];
      for (const r of arr) {
        this.records.set(r.puzzleId, r);
      }
    } catch {
      // Ignore storage restrictions
    }
  }

  private persistRecords(): void {
    try {
      window.localStorage.setItem(
        "ss_puzzle_progress_v1",
        JSON.stringify(Array.from(this.records.values()))
      );
    } catch {
      // Ignore storage quota
    }
  }

  private render(difficultyFilter: string): void {
    const filtered =
      difficultyFilter === "all"
        ? this.puzzles
        : this.puzzles.filter((p) => p.difficulty === difficultyFilter);

    const solvedCount = Array.from(this.records.values()).filter((r) => r.solved).length;
    this.container.innerHTML = "";

    const header = document.createElement("div");
    header.className = "coach-meta mono";
    header.textContent = `Drills (${filtered.length}/${this.puzzles.length}) | Solved: ${solvedCount}`;
    this.container.appendChild(header);

    const filterRow = document.createElement("div");
    filterRow.className = "editor-row";
    for (const diff of ["all", "novice", "club", "master"]) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = `btn btn-sm ${diff === difficultyFilter ? "btn-primary" : ""}`;
      b.textContent = diff.toUpperCase();
      b.addEventListener("click", () => this.render(diff));
      filterRow.appendChild(b);
    }
    this.container.appendChild(filterRow);

    const list = document.createElement("div");
    list.className = "coach-list";
    for (const p of filtered.slice(0, 6)) {
      const rec = this.records.get(p.id);
      const card = document.createElement("div");
      card.className = "coach-row";
      const badge = rec?.solved ? "SOLVED" : p.difficulty;
      card.innerHTML = `<div class="coach-row-head"><strong>${escapeText(p.title)}</strong><span class="mono">${escapeText(badge)}</span></div><div class="muted-note">${escapeText(p.description)}</div>`;
      const goBtn = document.createElement("button");
      goBtn.type = "button";
      goBtn.className = "btn btn-sm";
      goBtn.textContent = "Launch Drill";
      goBtn.addEventListener("click", () => this.onLaunchPuzzle(p.id));
      card.appendChild(goBtn);
      list.appendChild(card);
    }
    this.container.appendChild(list);
  }
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
