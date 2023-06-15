import { PieceColor, PieceView, Seat } from "./types.js";

export interface CustomEditorState {
  active: boolean;
  selectedColor: PieceColor;
  activeSeat: Seat;
  pieces: PieceView[];
}

export function createEmptyEditorState(): CustomEditorState {
  const pieces: PieceView[] = [];
  for (let i = 0; i < 19; i++) {
    const color: PieceColor = i < 9 ? "White" : i < 18 ? "Black" : "Queen";
    pieces.push({
      id: i,
      color,
      on_board: false,
      x_cm: 0,
      y_cm: 0,
    });
  }
  return {
    active: false,
    selectedColor: "White",
    activeSeat: "South",
    pieces,
  };
}

export function placeNextAvailablePiece(
  editor: CustomEditorState,
  xCm: number,
  yCm: number
): { ok: boolean; reason: string } {
  if (Math.abs(xCm) > 35.4 || Math.abs(yCm) > 35.4) {
    return { ok: false, reason: "Coordinates outside Carrom playing surface." };
  }
  const minSep = 3.12;
  for (const p of editor.pieces) {
    if (p.on_board && Math.hypot(p.x_cm - xCm, p.y_cm - yCm) < minSep) {
      return { ok: false, reason: `Overlaps piece #${p.id} (${p.color}).` };
    }
  }
  const slot = editor.pieces.find((p) => !p.on_board && p.color === editor.selectedColor);
  if (!slot) {
    return { ok: false, reason: `All ${editor.selectedColor} pieces are already placed.` };
  }
  slot.on_board = true;
  slot.x_cm = Number(xCm.toFixed(2));
  slot.y_cm = Number(yCm.toFixed(2));
  return { ok: true, reason: `Placed ${slot.color} #${slot.id} at (${slot.x_cm}, ${slot.y_cm}).` };
}

export function removeNearestPiece(editor: CustomEditorState, xCm: number, yCm: number): boolean {
  let bestIdx = -1;
  let bestD = 2.2;
  for (let i = 0; i < editor.pieces.length; i++) {
    const p = editor.pieces[i];
    if (!p.on_board) continue;
    const d = Math.hypot(p.x_cm - xCm, p.y_cm - yCm);
    if (d < bestD) {
      bestD = d;
      bestIdx = i;
    }
  }
  if (bestIdx >= 0) {
    editor.pieces[bestIdx].on_board = false;
    return true;
  }
  return false;
}
