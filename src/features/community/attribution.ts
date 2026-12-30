// pattern: Functional Core
import type { TFunction } from "i18next";

/** The backend stores these English sentences verbatim with the license receipt. */
const LICENSE_NOTES: readonly (readonly [RegExp, string])[] = [
  [/The license marks this work as non-commercial \(NC\)\./g, "non_commercial"],
  [/The license restricts derivative works \(ND\)\./g, "no_derivatives"],
  [/The model metadata does not allow redistribution\./g, "no_redistribution"],
  [/VRM metadata commercial usage: (.+?)\.(?=\s|$)/g, "commercial_usage"],
  [/Keep the original author's license; do not redistribute files unless the license allows it\./g, "keep_license"],
  [/See the pack's license file/g, "see_license_file"],
];

export function localizeLicenseNote(note: string, t: TFunction): string {
  return LICENSE_NOTES.reduce(
    (text, [pattern, key]) => text.replace(pattern, (sentence: string, usage: unknown) =>
      t(`communityImport.notes.${key}`, {
        defaultValue: sentence,
        ...(typeof usage === "string" ? { usage } : {}),
      })),
    note,
  );
}

export type CharacterAttribution = Readonly<{
  author: string;
  license: string;
  source_url?: string | null;
  commercial_note?: string | null;
  accepted_at: number;
  terms_sha256: string;
}>;

/** Extracts the permanent community attribution stored in runtime_profile_json. */
export function readCharacterAttribution(raw: string | undefined): CharacterAttribution | null {
  if (!raw) return null;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return null;
    const attribution = (parsed as Record<string, unknown>).attribution;
    if (typeof attribution !== "object" || attribution === null || Array.isArray(attribution)) return null;
    const value = attribution as Record<string, unknown>;
    if (typeof value.author !== "string" || value.author.trim().length === 0) return null;
    if (typeof value.license !== "string" || value.license.trim().length === 0) return null;
    if (typeof value.accepted_at !== "number" || !Number.isFinite(value.accepted_at)) return null;
    if (typeof value.terms_sha256 !== "string" || value.terms_sha256.length !== 64) return null;
    return {
      author: value.author,
      license: value.license,
      ...(typeof value.source_url === "string" ? { source_url: value.source_url } : {}),
      ...(typeof value.commercial_note === "string" ? { commercial_note: value.commercial_note } : {}),
      accepted_at: value.accepted_at,
      terms_sha256: value.terms_sha256,
    };
  } catch {
    return null;
  }
}

