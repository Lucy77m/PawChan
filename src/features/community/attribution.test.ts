import { describe, expect, it } from "vitest";
import { readCharacterAttribution } from "./attribution";

const attribution = {
  author: "Original Artist",
  license: "CC BY-NC-SA 4.0",
  source_url: "https://github.com/example/model",
  commercial_note: "non-commercial",
  accepted_at: 1700000000000,
  terms_sha256: "a".repeat(64),
};

describe("readCharacterAttribution", () => {
  it("reads permanent community attribution from runtime_profile_json", () => {
    expect(readCharacterAttribution(JSON.stringify({ vrm_model: "x", attribution }))).toEqual(attribution);
  });

  it("rejects missing, malformed or incomplete attribution data", () => {
    expect(readCharacterAttribution(undefined)).toBeNull();
    expect(readCharacterAttribution("not-json")).toBeNull();
    expect(readCharacterAttribution("{}")).toBeNull();
    expect(readCharacterAttribution(JSON.stringify({ attribution: { ...attribution, author: " " } }))).toBeNull();
    expect(readCharacterAttribution(JSON.stringify({ attribution: { ...attribution, terms_sha256: "short" } }))).toBeNull();
    expect(readCharacterAttribution(JSON.stringify({ attribution: { ...attribution, accepted_at: "yesterday" } }))).toBeNull();
  });

  it("keeps optional fields optional", () => {
    const minimal = { ...attribution };
    delete (minimal as Partial<typeof attribution>).source_url;
    delete (minimal as Partial<typeof attribution>).commercial_note;
    expect(readCharacterAttribution(JSON.stringify({ attribution: minimal }))).toEqual(minimal);
  });
});
