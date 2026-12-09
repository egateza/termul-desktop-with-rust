import { expect, test } from "vitest";
import { isEmptyPrompt, isExitCommand } from "./exitGuard";

// Disalin dari ExitGuardTest versi Java.

test("prompt kosong", () => {
  for (const line of [
    "user@server01:~$ ",
    "user@server01:~$",
    "root@server01:/home/user# ",
    "[root@centos ~]# ",
    "$ ",
    "~$ ",
    "bash-5.1$ ", // bash tanpa PS1, misalnya di container
    "sh-4.2# ",
    "server01$ ", // PS1='\h$ '
    "$$ ",
  ]) {
    expect(isEmptyPrompt(line), line).toBe(true);
  }
});

test("prompt psql bukan shell", () => {
  for (const line of [
    "postgres=# ",
    "mydb=> ",
    "mydb-# ", // baris lanjutan
    "mydb=*# ", // di dalam transaksi
    "mydb=!# ", // transaksi gagal
    "mydb(# ", // kurung belum ditutup
    "postgres@db:5432/app=# ", // PROMPT1 kustom
  ]) {
    expect(isEmptyPrompt(line), line).toBe(false);
  }
  expect(isExitCommand("postgres=# exit")).toBe(false);
  expect(isExitCommand("postgres=# \q")).toBe(false);
});

test("prompt program lain bukan shell", () => {
  expect(isEmptyPrompt("mysql> ")).toBe(false);
  expect(isEmptyPrompt("sqlite> ")).toBe(false);
  expect(isEmptyPrompt("127.0.0.1:6379> ")).toBe(false); // redis-cli
});

test("bukan prompt kosong", () => {
  expect(isEmptyPrompt("user@server01:~$ ls")).toBe(false);
  expect(isEmptyPrompt(">>> ")).toBe(false); // python REPL
  expect(isEmptyPrompt("[sudo] password for user: ")).toBe(false);
  expect(isEmptyPrompt("")).toBe(false);
  expect(isEmptyPrompt(null)).toBe(false);
});

test("perintah exit dan logout", () => {
  expect(isExitCommand("user@server01:~$ logout")).toBe(true);
  expect(isExitCommand("user@server01:~$ exit   ")).toBe(true);
  expect(isExitCommand("root@server01:~# exit 0")).toBe(true);
  expect(isExitCommand("user@server01:~$ exitcode")).toBe(false);
  expect(isExitCommand("user@server01:~$ echo exit")).toBe(false);
  expect(isExitCommand("exit")).toBe(false); // tanpa prompt, misalnya di dalam program
});
