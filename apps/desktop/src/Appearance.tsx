import { type Backdrop, setBackdrop, type Theme } from "./ipc";

const BACKDROPS: { value: Backdrop; label: string }[] = [
  { value: "none", label: "Tanpa blur" },
  { value: "blur", label: "Blur" },
  { value: "acrylic", label: "Acrylic" },
  { value: "mica", label: "Mica" },
];

interface Props {
  theme: Theme | undefined;
  themes: Theme[];
  onTheme: (id: string) => void;
  onCopyTheme: () => void;
  backdrop: Backdrop;
  onBackdrop: (backdrop: Backdrop) => void;
  opacity: number;
  onOpacity: (opacity: number) => void;
  onError: (reason: unknown) => void;
}

export function Appearance(props: Props) {
  const { theme, themes, backdrop, opacity } = props;
  return (
    <section className="toolbar">
      <label>
        Tema
        <select
          id="theme"
          className="field"
          value={theme?.id ?? ""}
          onChange={(event) => props.onTheme(event.target.value)}
        >
          {[true, false].map((custom) => {
            const group = themes.filter((item) => item.custom === custom);
            return (
              group.length > 0 && (
                <optgroup key={String(custom)} label={custom ? "Tema saya" : "Bawaan"}>
                  {group.map(({ id, name }) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))}
                </optgroup>
              )
            );
          })}
        </select>
      </label>
      <button type="button" id="copy-theme" className="button" onClick={props.onCopyTheme}>
        Salin tema
      </button>
      <label>
        Latar
        <select
          id="backdrop"
          className="field"
          value={backdrop}
          onChange={(event) => {
            const choice = event.target.value as Backdrop;
            props.onBackdrop(choice);
            setBackdrop(choice).catch(props.onError);
          }}
        >
          {BACKDROPS.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label>
        Opasitas terminal
        <input
          id="opacity"
          type="range"
          min={0}
          max={100}
          value={opacity}
          onChange={(event) => props.onOpacity(Number(event.target.value))}
        />
        {opacity}%
      </label>
    </section>
  );
}
