import { expect, test } from "vitest";
import { testView } from "./hostTestSteps";
import { messagesFor } from "./i18n";
import type { HostTestResult } from "./ipc";

const t = messagesFor("id").test;
const hops = ["dev@bastion", "dev@db"];
const bastion = { address: "dev@bastion", millis: 8 };
const db = { address: "dev@db", millis: 12 };
const marks = (view: ReturnType<typeof testView>) => view.steps.map(({ mark }) => mark);
const base = { hops, reached: [], result: null, username: "dev", hasSudo: false };

test("selama berjalan, langkah pertama yang belum selesai ditandai sedang berjalan", () => {
  expect(marks(testView(t, base))).toEqual(["running", "pending", "pending", "pending"]);
  const halfway = testView(t, { ...base, reached: [bastion] });
  expect(marks(halfway)).toEqual(["ok", "running", "pending", "pending"]);
  expect(halfway.title).toBeNull();
  const atLogin = testView(t, { ...base, reached: [bastion, db] });
  expect(marks(atLogin)).toEqual(["ok", "ok", "running", "pending"]);
  expect(atLogin.steps[2]?.text).toBe(t.loggingIn("dev"));
});

test("sebelum rute diterima, login sudah tampil sebagai langkah berikutnya", () => {
  expect(marks(testView(t, { ...base, hops: [] }))).toEqual(["running", "pending"]);
});

test("berhasil: semua langkah selesai, lalu catatan sudo kalau ada", () => {
  const result: HostTestResult = { reached: [bastion, db], outcome: { kind: "signedIn", password: true } };
  const view = testView(t, { ...base, reached: [bastion, db], result, hasSudo: true });
  expect(view.title).toEqual({ mark: "ok", text: t.works });
  expect(marks(view)).toEqual(["ok", "ok", "ok", "ok", "warn"]);
});

test("gagal: langkah yang tidak sempat dikerjakan tidak ditampilkan", () => {
  const result: HostTestResult = {
    reached: [bastion],
    outcome: { kind: "failed", stage: "connect", message: "Tidak bisa tersambung ke dev@db" },
  };
  const view = testView(t, { ...base, reached: [bastion], result });
  expect(view.title?.mark).toBe("fail");
  expect(view.steps.map(({ text }) => text)).toEqual([
    t.reached("dev@bastion", 8),
    "Tidak bisa tersambung ke dev@db",
    t.hints.connect,
  ]);
});
