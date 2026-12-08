import { useEffect, useState } from "react";

interface Props {
  id: string;
  label: string;
  min: number;
  max: number;
  value: number;
  onChange: (value: number) => void;
}

/** Angka yang baru setengah diketik dibiarkan di kolomnya, dan hanya yang masuk batas yang diteruskan. */
export function NumberField({ id, label, min, max, value, onChange }: Props) {
  const [text, setText] = useState(String(value));

  useEffect(() => setText(String(value)), [value]);

  return (
    <label>
      {label}
      <input
        id={id}
        className="field number"
        type="number"
        min={min}
        max={max}
        value={text}
        onChange={({ target }) => {
          setText(target.value);
          if (target.value !== "" && target.validity.valid) {
            onChange(target.valueAsNumber);
          }
        }}
        onBlur={() => setText(String(value))}
      />
    </label>
  );
}
