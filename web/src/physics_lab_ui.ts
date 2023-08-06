export interface SurfaceMechanicsSpec {
  id: string;
  label: string;
  muStriker: number;
  muCoin: number;
  restitutionRail: number;
  restitutionDisk: number;
  threeHalfRunsSpeedCmS: number;
}

const SURFACE_PRESETS: Record<string, SurfaceMechanicsSpec> = {
  "tournament-powdered": {
    id: "tournament-powdered",
    label: "Tournament Boric Powdered",
    muStriker: 0.142,
    muCoin: 0.185,
    restitutionRail: 0.84,
    restitutionDisk: 0.88,
    threeHalfRunsSpeedCmS: 315.0,
  },
  "club-standard": {
    id: "club-standard",
    label: "Club Standard Plywood",
    muStriker: 0.175,
    muCoin: 0.225,
    restitutionRail: 0.80,
    restitutionDisk: 0.86,
    threeHalfRunsSpeedCmS: 348.0,
  },
  "worn-dry": {
    id: "worn-dry",
    label: "Worn Dry Unpowdered",
    muStriker: 0.235,
    muCoin: 0.295,
    restitutionRail: 0.74,
    restitutionDisk: 0.83,
    threeHalfRunsSpeedCmS: 398.0,
  },
};

/// Computes analytical Coulomb stopping distance `d = v^2 / (2 * mu * g)`
/// and expected ICF 74 cm board runs for a given launch speed `v0_cm_s`.
export function computeCoulombSlideSummary(
  surfaceId: string,
  v0CmS: number
): { stopDistCm: number; expectedBoardRuns: number; stopTimeS: number; spec: SurfaceMechanicsSpec } {
  const spec = SURFACE_PRESETS[surfaceId] ?? SURFACE_PRESETS["tournament-powdered"];
  const g = 981.0;
  const decel = spec.muStriker * g;
  const stopDistCm = (v0CmS * v0CmS) / (2.0 * decel);
  const stopTimeS = v0CmS / decel;
  const expectedBoardRuns = stopDistCm / 74.0;
  return { stopDistCm, expectedBoardRuns, stopTimeS, spec };
}

export function renderPhysicsLabHtml(surfaceId: string, v0CmS: number): string {
  const { stopDistCm, expectedBoardRuns, stopTimeS, spec } = computeCoulombSlideSummary(
    surfaceId,
    v0CmS
  );
  const fillPct = Math.max(4, Math.min(100, (expectedBoardRuns / 4.5) * 100));
  return `
    <div class="physics-lab-card mono">
      <div class="lab-row"><span>Surface:</span><span>${spec.label}</span></div>
      <div class="lab-row"><span>mu_s=${spec.muStriker.toFixed(3)} | mu_c=${spec.muCoin.toFixed(3)}</span><span>e_rail=${spec.restitutionRail.toFixed(2)}</span></div>
      <div class="lab-row"><span>Expected Slide @ ${v0CmS.toFixed(0)} cm/s:</span><span>${stopDistCm.toFixed(1)} cm (${expectedBoardRuns.toFixed(2)} runs, ${stopTimeS.toFixed(2)}s)</span></div>
      <div class="prob-track"><div class="prob-fill-pot" style="width:${fillPct.toFixed(0)}%;background:#78c3ff"></div></div>
    </div>
  `;
}
