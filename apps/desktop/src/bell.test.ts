import { expect, test } from "vitest";
import { SHAKE_AMPLITUDE, SHAKE_STEPS, shakeOffset } from "./bell";

// Sama dengan ShakeEffectTest di versi Java.
const offsets = Array.from({ length: SHAKE_STEPS + 1 }, (_, step) => shakeOffset(step));

test("mulai dan berakhir di posisi asal", () => {
  expect(shakeOffset(0)).toBe(0);
  expect(shakeOffset(SHAKE_STEPS)).toBe(0);
});

test("geserannya tidak melebihi amplitudo, tetapi cukup besar untuk terlihat", () => {
  const largest = Math.max(...offsets.map(Math.abs));
  expect(largest).toBeLessThanOrEqual(SHAKE_AMPLITUDE);
  expect(largest).toBeGreaterThanOrEqual(SHAKE_AMPLITUDE / 2);
});

test("bergetar ke dua arah dan meredam", () => {
  expect(offsets.some((offset) => offset > 0)).toBe(true);
  expect(offsets.some((offset) => offset < 0)).toBe(true);
  const early = Math.max(...offsets.slice(1, 7).map(Math.abs));
  const late = Math.max(...offsets.slice(SHAKE_STEPS - 6, SHAKE_STEPS).map(Math.abs));
  expect(late).toBeLessThan(early);
});

test("tidak berbalik arah di setiap langkah, karena itu terlihat seperti kedip", () => {
  let flips = 0;
  for (let step = 2; step < SHAKE_STEPS - 1; step++) {
    if (Math.sign(shakeOffset(step)) * Math.sign(shakeOffset(step - 1)) < 0) {
      flips++;
    }
  }
  expect(flips).toBeLessThan((SHAKE_STEPS - 3) / 2);
});
