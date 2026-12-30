// pattern: Functional Core
import type { HarnessKind, WorkshopMoment, WorkshopObject } from "@/lib/generated/ipc";
import { harnessKindLabel } from "@/features/harness/harness-state";

type Translate = (key: string, options?: Record<string, unknown>) => string;

/** Harness books are named after the harness; the rest keep the file name they came from. */
export function bookTitle(object: WorkshopObject, t: Translate): string {
    if (object.source === "harness") return harnessKindLabel(object.title as HarnessKind);
    if (object.kind === "dream") return t("workshop.dreamTitle");
    return object.title;
}

/** What a dream is about: another book's title, which may be a harness id. */
function subjectName(title: string): string {
    return harnessKindLabel(title as HarnessKind);
}

export function momentText(moment: WorkshopMoment, t: Translate): string {
    const plain = { escapeValue: false };
    if (moment.kind === "dream") {
        return t(`workshop.dream.d${moment.object.template}`, {
            subject: subjectName(moment.object.title), interpolation: plain,
        });
    }
    return t("workshop.revisit", { title: bookTitle(moment.object, t), interpolation: plain });
}

/** A steady colour per group, so books of one kind stand together visibly. */
export function spineHue(object: WorkshopObject): number {
    let hash = 0;
    for (const char of object.group) hash = (hash * 31 + char.charCodeAt(0)) % 360;
    return hash;
}

/** `YYYY-MM-DD` in the local time zone. */
export function localDate(seconds: number): string {
    const date = new Date(seconds * 1000);
    const two = (value: number) => String(value).padStart(2, "0");
    return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}
