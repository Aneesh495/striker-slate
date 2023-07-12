export interface IcfRuleGuideItem {
  clause: string;
  title: string;
  summary: string;
}

export const ICF_GUIDE_ITEMS: IcfRuleGuideItem[] = [
  {
    clause: "ICF-L19",
    title: "Baseline Moon-Cut Rule",
    summary:
      "Striker must cover both parallel baseline lines and must either fully cover the 3.18 cm red base circle or clear it cleanly inside the baseline interior.",
  },
  {
    clause: "ICF-L40",
    title: "Break Attempts",
    summary:
      "White opens Board 1 and gets up to 3 break attempts if no piece is disturbed and no striker fault occurs.",
  },
  {
    clause: "ICF-L61",
    title: "Queen Eligibility & Cover",
    summary:
      "Queen requires at least one own coin pocketed previously (or covered on the same stroke), and must be covered on the same or immediate subsequent stroke.",
  },
  {
    clause: "ICF-L63",
    title: "Last Coin Forfeit Trap",
    summary:
      "Pocketing your final carromman while the Queen remains uncovered on the board forfeits the board to the opponent.",
  },
  {
    clause: "ICF-L92",
    title: "22-Point Queen Cap",
    summary:
      "Once a team reaches 22 points or higher, the Queen carries 0 bonus points toward the 29-point match target.",
  },
];
