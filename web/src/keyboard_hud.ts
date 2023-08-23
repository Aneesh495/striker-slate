export interface PrecisionInputConfig {
  precisionMode: boolean;
  baselineStepCm: number;
  angleStepDeg: number;
  speedStepCmS: number;
}

/// Manages fine/coarse keyboard step sizes and accessible status announcements
/// for desktop & screen-reader Carrom tabletop control.
export class KeyboardHudManager {
  public config: PrecisionInputConfig = {
    precisionMode: false,
    baselineStepCm: 0.5,
    angleStepDeg: 1.5,
    speedStepCmS: 10.0,
  };

  public setPrecisionMode(enabled: boolean): void {
    this.config.precisionMode = enabled;
    if (enabled) {
      this.config.baselineStepCm = 0.1;
      this.config.angleStepDeg = 0.2;
      this.config.speedStepCmS = 2.0;
    } else {
      this.config.baselineStepCm = 0.5;
      this.config.angleStepDeg = 1.5;
      this.config.speedStepCmS = 10.0;
    }
  }

  public describeShortcutSummary(): string {
    const mode = this.config.precisionMode ? "FINE (0.1cm / 0.2deg)" : "COARSE (0.5cm / 1.5deg)";
    return `Keyboard [${mode}]: Left/Right slide, Q/E angle, W/S power, Shift+Strike or Space shoot.`;
  }

  public announceTurnChange(
    liveEl: HTMLElement,
    seat: string,
    team: string,
    boardNum: number,
    scores: [number, number]
  ): void {
    liveEl.textContent = `Board ${boardNum} | ${seat} (${team} Team) to shoot. Score White ${scores[0]} - Black ${scores[1]}.`;
  }
}
