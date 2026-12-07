import { useEffect, useState } from "react";
import { type AppInfo, getAppInfo } from "./ipc";

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    getAppInfo().then(setInfo, () => setFailed(true));
  }, []);

  return (
    <main>
      <h1>TermUL</h1>
      {failed && <p role="alert">Gagal membaca info aplikasi.</p>}
      {info && (
        <p>
          Versi {info.version}, folder data: {info.configDir}
        </p>
      )}
    </main>
  );
}
