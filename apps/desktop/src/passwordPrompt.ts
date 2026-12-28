import type { PromptKind } from "./ipc";

/**
 * Prompt password sudo dan su, seperti `PromptResponder.passwordPrompt` versi Java. Teksnya dari server dan bisa dipalsukan,
 * jadi hanya untuk menawarkan tombol yang diklik user (ADR 0022), tidak pernah untuk mengirim password sendiri.
 */

const SUDO_PROMPTS = [
  /^\[sudo\] (?:password for|kata sandi untuk) \S+:$/,
  // sudo-rs, bawaan sejak Ubuntu 25.10; nama user-nya opsional.
  /^\[sudo: authenticate(?: as \S+)?\] (?:Password|Kata sandi)(?: for \S+)?:$/,
];
const SU_PROMPT = /^(?:Password|Kata sandi):$/;

/** Password yang diminta di baris kursor, atau `null` kalau barisnya bukan prompt password. */
export function passwordPrompt(cursorLine: string | null | undefined): PromptKind | null {
  const line = cursorLine?.trim() ?? "";
  if (SUDO_PROMPTS.some((prompt) => prompt.test(line))) {
    return "sudo";
  }
  return SU_PROMPT.test(line) ? "root" : null;
}
