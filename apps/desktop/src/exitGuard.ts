/**
 * Konfirmasi keluar dari shell, seperti `ExitGuard` versi Java: mengenali prompt shell di baris kursor (misalnya
 * `user@host:~$ `, `[root@host ~]# `, `bash-5.1$ `, `$ `) dan perintah sesudahnya. Prompt program interaktif lain tidak
 * dianggap shell, misalnya psql (`postgres=# `, `db=> `, `db-# `), supaya Ctrl+D dan `exit` di sana tetap langsung
 * dikirim. Prompt bisa dikustom, jadi ini hanya untuk konfirmasi, bukan keamanan.
 */

/** Prompt: satu token berakhiran `$` atau `#`, atau bentuk `[..]$`/`[..]#`, lalu satu spasi. */
const PROMPT = /^(\S*[$#]|\[[^\]]*\][$#])(?: (.*))?$/s;
/**
 * Penanda status psql tepat sebelum `#` (PROMPT1 bawaan `%/%R%x%#`): `%R` = `= - ^ ! * ' " ( $`, `%x` = `* ! ?`. Shell
 * tidak menaruh karakter ini tepat sebelum `#`.
 */
const PSQL_STATUS = "=-^!*'\"($?";
const EXIT_COMMANDS = ["exit", "logout"];

/** Token prompt shell; prompt psql (`postgres=#`, `db-#`, `db=*#`) bukan. */
function isShellPrompt(token: string): boolean {
  // psql superuser diakhiri `#`, user biasa `>` (tidak cocok PROMPT); prompt berakhiran `$` selalu shell.
  return token.length === 1 || token.startsWith("[") || !token.endsWith("#") || !PSQL_STATUS.includes(token.at(-2) ?? "");
}

/** Perintah setelah prompt di baris kursor, atau `null` kalau barisnya bukan prompt shell. */
export function commandAfterPrompt(cursorLine: string | null | undefined): string | null {
  if (cursorLine == null) {
    return null;
  }
  const match = PROMPT.exec(cursorLine.trimEnd());
  const token = match?.[1];
  if (!match || !token || !isShellPrompt(token)) {
    return null;
  }
  return (match[2] ?? "").trim();
}

/** Ctrl+D di prompt kosong berarti logout. */
export function isEmptyPrompt(cursorLine: string | null | undefined): boolean {
  return commandAfterPrompt(cursorLine) === "";
}

/** Baris kursor berisi `exit` atau `logout` (boleh dengan kode keluar) setelah prompt. */
export function isExitCommand(cursorLine: string | null | undefined): boolean {
  const command = commandAfterPrompt(cursorLine);
  return command !== null && EXIT_COMMANDS.includes(command.split(/\s+/)[0] ?? "");
}
