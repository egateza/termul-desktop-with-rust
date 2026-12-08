import { describe, expect, it } from "vitest";
import { DEFAULT_LANGUAGE, LANGUAGES, messagesFor } from ".";

/** Path semua teks, misalnya `form.name`. */
function paths(value: object, prefix = ""): string[] {
  return Object.entries(value).flatMap(([key, child]: [string, unknown]) =>
    typeof child === "object" && child !== null
      ? paths(child, `${prefix}${key}.`)
      : [`${prefix}${key}`],
  );
}

function texts(value: object): string[] {
  return Object.values(value).flatMap((child: unknown) =>
    typeof child === "string"
      ? [child]
      : typeof child === "object" && child
        ? texts(child)
        : [],
  );
}

describe.each(LANGUAGES)("$name", ({ tag, messages }) => {
  it("punya teks yang sama dengan bahasa acuan, dan tidak ada yang kosong", () => {
    expect(paths(messages).sort()).toEqual(
      paths(messagesFor(DEFAULT_LANGUAGE)).sort(),
    );
    expect(texts(messages).filter((text) => !text.trim())).toEqual([]);
  });

  it("memakai locale yang dikenal", () => {
    expect(new Intl.Locale(messages.locale).language).toBe(tag);
    expect(
      Intl.DateTimeFormat.supportedLocalesOf(messages.locale),
    ).toHaveLength(1);
  });
});

it("tag yang tidak dikenal memakai bahasa acuan", () => {
  expect(messagesFor("xx")).toBe(messagesFor(DEFAULT_LANGUAGE));
  expect(messagesFor("en")).not.toBe(messagesFor(DEFAULT_LANGUAGE));
});

it("bentuk jamak mengikuti bahasanya", () => {
  expect(messagesFor("en").groups.hosts(1)).toBe("1 host");
  expect(messagesFor("en").groups.hosts(2)).toBe("2 hosts");
  expect(messagesFor("id").groups.hosts(2)).toBe("2 host");
});
