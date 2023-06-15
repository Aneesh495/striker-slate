import { BotSuggestResp, RoomSnapshotView, ShotFrameView } from "./types.js";

/** Renders crisp inline SVG telemetry summarizing shot kinetic energy, contact counts,
 *  and bot noise-aware probability gauges. */
export function renderShotTelemetrySvg(
  container: HTMLElement,
  snap: RoomSnapshotView | null,
  botSug: BotSuggestResp | null
): void {
  if (!snap) {
    container.textContent = "Awaiting match state.";
    return;
  }
  const frames: ShotFrameView[] = snap.last_frames;
  const duration = frames.length > 0 ? frames[frames.length - 1].time_s : 0;
  const pPocket = botSug?.pocketing_probability ?? 0;
  const pFoul = botSug?.foul_probability ?? 0;
  const expU = botSug?.expected_utility ?? 0;

  const pocketWidth = Math.max(2, Math.min(180, Math.round(pPocket * 180)));
  const foulWidth = Math.max(2, Math.min(180, Math.round(pFoul * 180)));

  container.innerHTML = `
    <div class="telemetry-row">
      <span>Last Arc: <strong class="mono">${frames.length}</strong> frames (${duration.toFixed(2)}s)</span>
      <span>Plies: <strong class="mono">${snap.ply_count}</strong></span>
    </div>
    <svg viewBox="0 0 260 66" width="100%" height="66" aria-label="Shot Probability Telemetry">
      <text x="4" y="14" fill="#98a8b8" font-size="10">Bot Pocket Prob (${(pPocket * 100).toFixed(0)}%)</text>
      <rect x="4" y="19" width="180" height="8" rx="4" fill="#131920"/>
      <rect x="4" y="19" width="${pocketWidth}" height="8" rx="4" fill="#37b26c"/>
      <text x="4" y="42" fill="#98a8b8" font-size="10">Bot Foul Risk (${(pFoul * 100).toFixed(0)}%) | E[U]=${expU.toFixed(2)}</text>
      <rect x="4" y="47" width="180" height="8" rx="4" fill="#131920"/>
      <rect x="4" y="47" width="${foulWidth}" height="8" rx="4" fill="#e05a47"/>
    </svg>
  `;
}
