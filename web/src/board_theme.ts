export interface BoardPalette {
  id: string;
  label: string;
  frameOuter: string;
  frameBorder: string;
  surfaceCenter: string;
  surfaceEdge: string;
  markingStroke: string;
  whiteCoin: string;
  blackCoin: string;
  queenCoin: string;
  strikerFill: string;
}

export const BOARD_PALETTES: BoardPalette[] = [
  {
    id: "birch-rosewood",
    label: "Tournament Birch & Rosewood",
    frameOuter: "#2b1d14",
    frameBorder: "#4d3524",
    surfaceCenter: "#f5e6c8",
    surfaceEdge: "#e2c89b",
    markingStroke: "#221c18",
    whiteCoin: "#f7f1e3",
    blackCoin: "#262b30",
    queenCoin: "#c0322c",
    strikerFill: "#4b6277",
  },
  {
    id: "slate-studio",
    label: "Striker Slate Studio",
    frameOuter: "#172029",
    frameBorder: "#324354",
    surfaceCenter: "#dce3ea",
    surfaceEdge: "#c1cbd6",
    markingStroke: "#1e2730",
    whiteCoin: "#ffffff",
    blackCoin: "#1a2026",
    queenCoin: "#d13b35",
    strikerFill: "#c98526",
  },
  {
    id: "high-contrast",
    label: "High-Contrast Accessible",
    frameOuter: "#0b0e12",
    frameBorder: "#e09f3e",
    surfaceCenter: "#fffdf5",
    surfaceEdge: "#f2ebd4",
    markingStroke: "#000000",
    whiteCoin: "#fffbe6",
    blackCoin: "#000000",
    queenCoin: "#d90429",
    strikerFill: "#005f73",
  },
];
