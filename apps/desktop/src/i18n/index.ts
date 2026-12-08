import { createContext, useContext } from "react";
import { en } from "./en";
import { id, type Messages } from "./id";

export type { Messages };

/**
 * Menambah bahasa: buat file seperti `en.ts`, lalu daftarkan di sini. Teks yang belum diterjemahkan menjadi error
 * TypeScript. Namanya ditulis dalam bahasanya sendiri, supaya tetap terbaca kalau user salah pilih.
 */
export const LANGUAGES: { tag: string; name: string; messages: Messages }[] = [
  { tag: "id", name: "Bahasa Indonesia", messages: id },
  { tag: "en", name: "English", messages: en },
];

export const DEFAULT_LANGUAGE = "id";

/** Tag yang tidak dikenal, misalnya dari versi aplikasi lain, memakai bahasa acuan. */
export function messagesFor(tag: string): Messages {
  return LANGUAGES.find((language) => language.tag === tag)?.messages ?? id;
}

export const MessagesContext = createContext<Messages>(id);

export function useMessages(): Messages {
  return useContext(MessagesContext);
}
