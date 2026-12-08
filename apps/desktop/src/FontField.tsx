import { useMessages } from "./i18n";
import { cssFont } from "./theme";

/** Kolom pilihan font. Labelnya dari baris pengaturan yang membungkusnya. */
interface Props {
  id: string;
  /** Teks untuk pilihan kosong. */
  fallback: string;
  /** `null` = daftarnya belum terbaca. */
  installed: ReadonlySet<string> | null;
  choices: string[];
  value: string;
  onChange: (font: string) => void;
}

export function FontField({ id, fallback, installed, choices, value, onChange }: Props) {
  const t = useMessages();
  return (
    <select
      id={id}
      className="field font"
      value={value}
      onChange={(event) => onChange(event.target.value)}
    >
      <option value="">{fallback}</option>
      {/* Pilihan lama tetap terlihat, walaupun font-nya sudah dihapus atau bukan monospace. */}
      {value && !choices.includes(value) && (
        <option value={value}>
          {installed && !installed.has(value) ? t.settings.fontMissing(value) : value}
        </option>
      )}
      {/* Setiap pilihan ditulis dengan font-nya sendiri, sebagai pratinjau. */}
      {choices.map((name) => (
        <option key={name} value={name} style={{ fontFamily: cssFont(name) }}>
          {name}
        </option>
      ))}
    </select>
  );
}
