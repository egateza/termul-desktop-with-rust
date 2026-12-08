import { describe, expect, it } from "vitest";
import { placeTooltip, TOOLTIP_GAP } from "./tooltipPlace";

const viewport = { width: 800, height: 600 };
const tip = { width: 100, height: 24 };

describe("placeTooltip", () => {
  it("di bawah elemen, di tengahnya", () => {
    const target = { left: 200, top: 100, width: 40, height: 30 };
    expect(placeTooltip(target, tip, viewport)).toEqual({ left: 170, top: 130 + TOOLTIP_GAP });
  });

  it("pindah ke atas kalau di bawah tidak cukup tempat", () => {
    const target = { left: 200, top: 560, width: 40, height: 30 };
    expect(placeTooltip(target, tip, viewport).top).toBe(560 - TOOLTIP_GAP - 24);
  });

  it("tidak keluar dari tepi kiri dan kanan", () => {
    expect(placeTooltip({ left: 0, top: 10, width: 20, height: 20 }, tip, viewport).left).toBe(TOOLTIP_GAP);
    expect(placeTooltip({ left: 790, top: 10, width: 10, height: 20 }, tip, viewport).left).toBe(
      800 - TOOLTIP_GAP - 100,
    );
  });

  it("window yang terlalu pendek: tetap di dalam window", () => {
    const top = placeTooltip({ left: 10, top: 5, width: 20, height: 20 }, tip, { width: 800, height: 40 }).top;
    expect(top).toBeGreaterThanOrEqual(TOOLTIP_GAP);
  });
});
