import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// Guest pet windows share this page with PetWindow but do not inject their own styles,
// so the page itself must beat index.css's dark body background.
describe("pet window surface", () => {
    it("keeps the document transparent even after the global stylesheet loads", () => {
        const html = readFileSync(fileURLToPath(new URL("./pet.html", import.meta.url)), "utf8");
        expect(html).toMatch(/html,\s*body,\s*#root\s*\{[^}]*background:\s*transparent\s*!important/);
    });
});
