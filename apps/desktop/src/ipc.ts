import { invoke } from "@tauri-apps/api/core";

// Satu-satunya pintu ke Rust. Tipe di sini harus sama dengan src-tauri/src/commands.rs.

export interface AppInfo {
  version: string;
  configDir: string;
}

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}
