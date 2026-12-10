import { describe, expect, it } from "vitest";
import { dotAt, follow, gridPoints, NO_LENS, RADIUS, SPACING } from "./dotLens";

describe("grid titik", () => {
  it("mengisi area dengan sisa ruang dibagi rata di tepinya", () => {
    const points = gridPoints(SPACING * 3 + 10, SPACING * 2);
    expect(points).toHaveLength(6);
    expect(points[0]).toEqual({ x: (SPACING * 3 + 10 - SPACING * 2) / 2, y: SPACING / 2 });
  });

  it("tidak mengubah titik di luar jangkauan lensa atau tanpa kursor", () => {
    expect(dotAt(10, 10, NO_LENS)).toEqual({ x: 10, y: 10, lift: 0 });
    expect(dotAt(RADIUS + 1, 0, { x: 0, y: 0, strength: 1 })).toEqual({ x: RADIUS + 1, y: 0, lift: 0 });
  });

  it("membesarkan titik di dekat kursor dan mendorongnya keluar", () => {
    const lens = { x: 100, y: 100, strength: 1 };
    const near = dotAt(110, 100, lens);
    const far = dotAt(200, 100, lens);
    expect(near.lift).toBeGreaterThan(far.lift);
    expect(near.lift).toBeLessThanOrEqual(1);
    expect(near.x).toBeGreaterThan(110);
    expect(near.y).toBe(100);
    expect(dotAt(100, 100, lens)).toEqual({ x: 100, y: 100, lift: 1 });
  });

  it("mengejar kursor lalu diam, dan memudar saat kursor keluar", () => {
    let state = { lens: NO_LENS, settled: false };
    for (let i = 0; i < 200 && !state.settled; i++) {
      state = follow(state.lens, { x: 50, y: 80 }, 16);
    }
    expect(state).toEqual({ lens: { x: 50, y: 80, strength: 1 }, settled: true });
    const leaving = follow(state.lens, null, 16);
    expect(leaving.settled).toBe(false);
    expect(leaving.lens.strength).toBeLessThan(1);
    expect(leaving.lens.x).toBe(50);
  });
});
