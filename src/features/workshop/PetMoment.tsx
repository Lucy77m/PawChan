// pattern: Imperative Shell
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type WorkshopMoment } from "@/lib/generated/ipc";
import { momentText } from "./workshop-core";

const FIRST_CHECK_MS = 60_000;
const CHECK_MS = 10 * 60_000;
const SHOW_MS = 15_000;

/** Now and then the pet mentions a dream or an old book. The backend decides how rarely. */
export default function PetMoment({ quiet }: { quiet: boolean }) {
    const { t } = useTranslation();
    const [moment, setMoment] = useState<WorkshopMoment | null>(null);
    const quietRef = useRef(quiet);
    useEffect(() => { quietRef.current = quiet; }, [quiet]);

    useEffect(() => {
        let disposed = false;
        const check = () => {
            if (quietRef.current) return;
            void commands.takeWorkshopMoment()
                .then((next) => { if (!disposed && next?.object) setMoment(next); })
                .catch(() => {});
        };
        const first = window.setTimeout(check, FIRST_CHECK_MS);
        const every = window.setInterval(check, CHECK_MS);
        return () => {
            disposed = true;
            window.clearTimeout(first);
            window.clearInterval(every);
        };
    }, []);

    useEffect(() => {
        if (!moment) return;
        const timer = window.setTimeout(() => setMoment(null), SHOW_MS);
        return () => window.clearTimeout(timer);
    }, [moment]);

    if (!moment || quiet) return null;
    return (
        <button type="button" data-workshop-moment={moment.kind} className="paw-surface paw-toast"
            style={{ top: "16px", zIndex: 180, whiteSpace: "normal" }} onClick={() => setMoment(null)}>
            {momentText(moment, t)}
        </button>
    );
}
