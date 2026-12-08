import { useMessages } from "./i18n";

interface Props {
  id: string;
  label: string;
  /** Teks untuk pilihan kosong. */
  fallback: string;
  /** `null` = daftarnya belum terbaca. */
  installed: ReadonlySet<string> | null;
  choices: string[];
  value: string;
  onChange: (font: string) => void;
}

export function FontField({ id, label, fallback, installed, choices, value, onChange }: Props) {
  const t = useMessages();
  return (
    <label>
      {label}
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
        {choices.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}
