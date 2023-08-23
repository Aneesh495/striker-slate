export interface ParsedAuditBadge {
  label: string;
  detail: string;
  tone: "ok" | "warn" | "info" | "queen";
}

/// Decodes structured Rust `RuleAuditEvent` JSON variants into human-readable badges.
export function parseRuleAuditEvent(ev: unknown): ParsedAuditBadge {
  if (!ev || typeof ev !== "object") {
    return { label: "Event", detail: String(ev), tone: "info" };
  }
  const obj = ev as Record<string, Record<string, unknown> | undefined>;

  if (obj.PiecePocketed) {
    const e = obj.PiecePocketed;
    return {
      label: `Pocketed ${String(e.color ?? "Piece")}`,
      detail: `By ${String(e.by_seat ?? "?")} (#${String(e.piece_id ?? "?")})`,
      tone: String(e.color) === "Queen" ? "queen" : "ok",
    };
  }
  if (obj.QueenPocketedPendingCover) {
    return {
      label: "Queen Pending Cover",
      detail: `Held by ${String(obj.QueenPocketedPendingCover.by_team ?? "?")} - cover required next stroke`,
      tone: "queen",
    };
  }
  if (obj.QueenCovered) {
    return {
      label: "Queen Covered",
      detail: `Confirmed for ${String(obj.QueenCovered.by_team ?? "?")} (+3 bonus if < 22 pts)`,
      tone: "queen",
    };
  }
  if (obj.QueenReturned) {
    return {
      label: "Queen Returned",
      detail: String(obj.QueenReturned.reason ?? "Uncovered queen placed back at center"),
      tone: "warn",
    };
  }
  if (obj.StrikerFaultDue) {
    return {
      label: "Striker Due / Fault",
      detail: `${String(obj.StrikerFaultDue.team ?? "?")} owes ${String(obj.StrikerFaultDue.dues_added ?? 1)} penalty piece(s)`,
      tone: "warn",
    };
  }
  if (obj.DuePaidToCenter) {
    return {
      label: "Due Repaid",
      detail: `Returned coin #${String(obj.DuePaidToCenter.piece_id ?? "?")} for ${String(obj.DuePaidToCenter.team ?? "?")}`,
      tone: "info",
    };
  }
  if (obj.BoardScored) {
    const b = obj.BoardScored;
    return {
      label: `Board #${String(b.board_number ?? "?")} Won`,
      detail: `${String(b.winner ?? "?")} +${String(b.points ?? 0)} pts (${String(b.reason ?? "")})`,
      tone: "ok",
    };
  }
  if (obj.TurnContinues) {
    return {
      label: "Turn Retained",
      detail: `${String(obj.TurnContinues.seat ?? "?")} continues break/streak`,
      tone: "ok",
    };
  }
  if (obj.TurnPassed) {
    return {
      label: "Turn Passed",
      detail: `${String(obj.TurnPassed.from ?? "?")} -> ${String(obj.TurnPassed.to ?? "?")}`,
      tone: "info",
    };
  }
  return {
    label: Object.keys(obj)[0] ?? "Rule Event",
    detail: JSON.stringify(ev),
    tone: "info",
  };
}

export function renderAuditBadgeList(listEl: HTMLUListElement, events: unknown[]): void {
  listEl.innerHTML = "";
  for (const ev of events) {
    const b = parseRuleAuditEvent(ev);
    const li = document.createElement("li");
    li.className = `audit-item audit-${b.tone}`;
    li.innerHTML = `<span class="audit-chip audit-${b.tone}">${escapeHtml(b.label)}</span> <span class="audit-detail">${escapeHtml(b.detail)}</span>`;
    listEl.appendChild(li);
  }
}

function escapeHtml(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
