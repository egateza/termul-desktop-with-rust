import { expect, test } from "vitest";
import { passwordPrompt } from "./passwordPrompt";

// Sebagian disalin dari PromptResponderTest versi Java.

test("prompt sudo", () => {
  for (const line of [
    "[sudo] password for user: ",
    "[sudo] password for user:",
    "[sudo] kata sandi untuk deploy:",
    "[sudo: authenticate] Password: ",
    "[sudo: authenticate] Password for user: ",
    "[sudo: authenticate as root] Password: ",
  ]) {
    expect(passwordPrompt(line), line).toBe("sudo");
  }
});

test("prompt su", () => {
  expect(passwordPrompt("Password: ")).toBe("root");
  expect(passwordPrompt("Kata sandi:")).toBe("root");
});

test("bukan prompt sudo atau su", () => {
  for (const line of [
    "",
    null,
    undefined,
    "user@server01:~$ sudo apt update",
    "isi log: [sudo] password for user: ",
    "[sudo] password for user: rahasia",
    "Enter passphrase for key: ",
    "user@server02's password: ",
    "Enter password: ",
    "Password: x",
  ]) {
    expect(passwordPrompt(line), String(line)).toBeNull();
  }
});
