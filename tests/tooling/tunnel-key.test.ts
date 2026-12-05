import { describe, expect, test } from "bun:test";
import { randomBytes } from "node:crypto";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { ensureKey } from "../../training/tooling/src/tunnel-install";
import { scratchDir } from "./scratch";

// A tunnelled service's key on the operations machine (docs/gguf-llm.md, 「The tunnel and the key」): made once in
// the form a secret-shape sweep finds by its prefix, and read back in that form or the bare one made before it.

const root = scratchDir("bmo-gate-tunnel-key-");

function kept(name: string, text: string): string {
  const path = join(root, name);

  writeFileSync(path, text, { mode: 0o600 });

  return path;
}

describe("a service key", () => {
  test("made where none stands opens with the prefix and is written readable by its owner alone", () => {
    const path = join(root, "made", "tester.token");
    const made = ensureKey(path);

    expect(made).toEqual({ key: expect.stringMatching(/^sk-bmo-[0-9a-f]{64}$/), made: true });

    const key = (made as { key: string }).key;

    expect(key).toMatch(/^sk-[A-Za-z0-9_-]{20,}$/);
    expect(readFileSync(path, "utf8")).toBe(`${key}\n`);
    expect(statSync(path).mode & 0o777).toBe(0o600);
    expect(ensureKey(path)).toEqual({ key, made: false });
  });

  test("standing as the bare hex made before the prefix is still read", () => {
    const bare = randomBytes(32).toString("hex");

    expect(ensureKey(kept("bare.token", `${bare}\n`))).toEqual({ key: bare, made: false });
  });

  test("standing in any other shape is refused", () => {
    const path = kept("short.token", `sk-bmo-${randomBytes(8).toString("hex")}\n`);

    expect(ensureKey(path)).toBe(`${path} is not a service key`);
  });
});
