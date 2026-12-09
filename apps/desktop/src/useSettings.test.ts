import { expect, test } from "vitest";
import { withDefaults } from "./useSettings";

test("field yang tidak dikirim binary lama diisi bawaan, yang dikirim tidak diubah", () => {
  const settings = withDefaults({ fontSize: 18, shortcuts: { copy: "" } });
  expect(settings.disabledShortcuts).toEqual([]);
  expect(settings.fontSize).toBe(18);
  expect(settings.shortcuts).toEqual({ copy: "" });
});
