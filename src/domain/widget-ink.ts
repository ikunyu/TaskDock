// Each region retains its current ink on mixed or mid-tone backgrounds.
export class InkFilter {
  private pendingSince: number | undefined;
  private switchedAt = -Infinity;
  private initialized = false;

  get pending() {
    return this.pendingSince !== undefined;
  }

  update(light: boolean, brightness: number | null, now: number): boolean {
    if (brightness === null || !Number.isFinite(brightness)) {
      this.pendingSince = undefined;
      return light;
    }
    if (!this.initialized) {
      this.initialized = true;
      // Choose a legible initial color without waiting for a second sample.
      return brightness < 128;
    }
    const change = light ? brightness > 150 : brightness < 105;
    if (!change) {
      this.pendingSince = undefined;
      return light;
    }
    this.pendingSince ??= now;
    const strong = brightness < 70 || brightness > 185;
    // Count elapsed time, not events. A burst of window events can yield
    // multiple reads of the same frame. Confirm genuine changes quickly.
    if (
      now - this.pendingSince < (strong ? 55 : 135) ||
      now - this.switchedAt < (strong ? 160 : 450)
    )
      return light;
    this.pendingSince = undefined;
    this.switchedAt = now;
    return !light;
  }
}
