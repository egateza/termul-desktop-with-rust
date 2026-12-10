import { describe, expect, it } from "vitest";
import { MAX_PARTICLES, remaining, spawn, step } from "./trailParticles";

const half = () => 0.5;

describe("jejak kursor", () => {
  it("menambah lebih banyak partikel kalau kursor bergerak jauh, paling banyak 4", () => {
    expect(spawn([], 10, 10, 0, half)).toHaveLength(1);
    expect(spawn([], 10, 10, 25, half)).toHaveLength(3);
    expect(spawn([], 10, 10, 500, half)).toHaveLength(4);
  });

  it("membatasi jumlah partikel dan membuang yang paling lama", () => {
    let particles = spawn([], 0, 0, 0, half);
    for (let i = 0; i < 100; i++) {
      particles = spawn(particles, i, 0, 500, half);
    }
    expect(particles).toHaveLength(MAX_PARTICLES);
    expect(particles[particles.length - 1]?.x).toBe(99);
  });

  it("memudarkan partikel lalu membuangnya saat umurnya habis", () => {
    const [particle] = spawn([], 0, 0, 0, half);
    expect(particle && remaining(particle)).toBe(1);
    const later = step(spawn([], 0, 0, 0, half), 375);
    expect(later).toHaveLength(1);
    expect(later[0] && remaining(later[0])).toBeCloseTo(0.5);
    expect(step(later, 400)).toEqual([]);
  });
});
