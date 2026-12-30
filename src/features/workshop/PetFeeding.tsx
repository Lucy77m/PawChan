// pattern: Imperative Shell
import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useTranslation } from "react-i18next";
import { commands, events, type FeedingOffer } from "@/lib/generated/ipc";
import { getKokoroErrorMessage } from "@/lib/kokoro-bridge";

const NOTICE_MS = 4000;

/**
 * Files dropped on the pet. Nothing is read or sent before the person says yes, and the original
 * file is never touched.
 */
export default function PetFeeding({
    busy,
    onFeed,
}: {
    busy: boolean;
    onFeed: (text: string, images?: string[]) => Promise<void>;
}) {
    const { t } = useTranslation();
    const [hovering, setHovering] = useState(false);
    const [offer, setOffer] = useState<FeedingOffer | null>(null);
    const [notice, setNotice] = useState<string | null>(null);
    const [working, setWorking] = useState(false);
    const latestDrop = useRef(0);

    useEffect(() => {
        let disposed = false;
        let stop: (() => void) | undefined;
        const accept = async (path: string) => {
            const drop = ++latestDrop.current;
            setNotice(null);
            try {
                const next = await commands.inspectFeeding(path);
                if (disposed || drop !== latestDrop.current) return;
                if (next.kind === "unsupported") {
                    setOffer(null);
                    setNotice(t("feeding.unsupported", { name: next.name }));
                } else {
                    setOffer(next);
                }
            } catch (error) {
                if (!disposed) setNotice(getKokoroErrorMessage(error));
            }
        };
        try {
            void getCurrentWebview().onDragDropEvent(({ payload }) => {
                if (disposed) return;
                setHovering(payload.type === "enter" || payload.type === "over");
                const path = payload.type === "drop" ? payload.paths[0] : undefined;
                if (path) void accept(path);
            }).then((unlisten) => {
                if (disposed) unlisten();
                else stop = unlisten;
            }).catch(() => {});
        } catch {
            // Outside the desktop shell there is nothing to drop onto.
        }
        return () => {
            disposed = true;
            stop?.();
        };
    }, [t]);

    useEffect(() => {
        if (!notice) return;
        const timer = window.setTimeout(() => setNotice(null), NOTICE_MS);
        return () => window.clearTimeout(timer);
    }, [notice]);

    const confirm = async () => {
        if (!offer || working) return;
        setWorking(true);
        const name = offer.name;
        const options = { name, interpolation: { escapeValue: false } };
        try {
            if (offer.kind === "character") {
                await events.showMainWindow.emit();
                await events.communityImportRequested.emit(offer.path);
                setOffer(null);
            } else if (offer.kind === "image") {
                const url = await commands.uploadFeedingImage(offer.path);
                setOffer(null);
                await onFeed(t("feeding.prompt.image", options), [url]);
            } else {
                const document = await commands.readFeedingText(offer.path);
                setOffer(null);
                const note = document.truncated ? `\n\n${t("feeding.prompt.truncated")}` : "";
                await onFeed(`${t("feeding.prompt.text", options)}\n\n${document.content}${note}`);
            }
        } catch (error) {
            setOffer(null);
            setNotice(getKokoroErrorMessage(error));
        } finally {
            setWorking(false);
        }
    };

    return (
        <>
            {hovering && !offer && (
                <div data-feeding-hint className="paw-surface paw-toast" style={{ bottom: "16px", zIndex: 220 }}>
                    {t("feeding.hint")}
                </div>
            )}
            {notice && (
                <div data-feeding-notice role="status" className="paw-surface paw-toast" style={{ bottom: "16px", zIndex: 220 }}>
                    {notice}
                </div>
            )}
            {offer && (
                <div style={{ position: "absolute", left: 8, right: 8, bottom: 12, zIndex: 230, display: "flex", justifyContent: "center" }}>
                    <div data-feeding-card={offer.kind} role="group" className="paw-surface paw-card">
                        <div className="paw-card-body" style={{ paddingTop: 12 }}>
                            <div className="paw-title">{t(`feeding.ask.${offer.kind}`)}</div>
                            <div className="paw-clamp">{offer.name}</div>
                            <div className="paw-meta">{t("feeding.kept")}</div>
                            <div className="paw-choices">
                                <button type="button" data-action="deny" disabled={working} onClick={() => setOffer(null)}>
                                    {t("common.actions.cancel")}
                                </button>
                                <button type="button" data-action="allow"
                                    disabled={working || (busy && offer.kind !== "character")}
                                    onClick={() => void confirm()}>
                                    {t("feeding.confirm")}
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            )}
        </>
    );
}
