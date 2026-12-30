// pattern: Imperative Shell
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type DesktopConfirmation } from "@/lib/generated/ipc";
import { createEventSubscriptions } from "@/lib/event-subscriptions";

/** The desktop operation waiting for a click, if any, and how to answer it. */
export function useDesktopConfirmation() {
    const [cards, setCards] = useState<DesktopConfirmation[]>([]);
    const [answered, setAnswered] = useState<string | null>(null);

    useEffect(() => {
        const subscriptions = createEventSubscriptions();
        let disposed = false;
        let revision = 0;
        const read = () => {
            const current = ++revision;
            void commands.listDesktopConfirmations()
                .then((list) => {
                    if (!disposed && current === revision && Array.isArray(list)) setCards(list);
                })
                .catch(() => {});
        };
        read();
        void subscriptions.listen(events.chatTurnTool.listen, ({ payload }) => {
            if (payload?.approval_status) read();
        });
        // A cancelled turn ends without a tool result.
        void subscriptions.listen(events.chatTurnFinish.listen, read);
        return () => {
            disposed = true;
            subscriptions.dispose();
        };
    }, []);

    const card = cards.find((entry) => entry.approval_request_id !== answered) ?? null;

    const answer = useCallback((allow: boolean) => {
        const id = card?.approval_request_id;
        if (!id) return;
        setAnswered(id);
        const sent = allow
            ? commands.approveToolApproval(id)
            : commands.rejectToolApproval(id, "Denied in PawChan");
        void sent.catch((error) => {
            console.error("[DesktopConfirm] Failed to answer:", error);
            setCards((list) => list.filter((entry) => entry.approval_request_id !== id));
        });
    }, [card?.approval_request_id]);

    return { card, answer };
}

export function DesktopConfirmCard({
    card,
    onAnswer,
}: {
    card: DesktopConfirmation;
    onAnswer: (allow: boolean) => void;
}) {
    const { t } = useTranslation();
    return (
        <div data-desktop-confirm-card={card.approval_request_id} role="group"
            aria-label={t("desktopControl.confirm.title")} className="paw-surface paw-card">
            <div className="paw-card-head"><span>{card.server_name}</span></div>
            <div className="paw-card-body">
                <div>
                    <span className="paw-title">{t("desktopControl.confirm.title")}</span>{" "}
                    <span className="paw-tool">{card.tool}</span>
                </div>
                {card.arguments && <pre className="paw-detail" tabIndex={0}>{card.arguments}</pre>}
                <div className="paw-choices">
                    <button type="button" data-action="deny" onClick={() => onAnswer(false)}>
                        {t("petStatus.approval.deny")}
                    </button>
                    <button type="button" data-action="allow" onClick={() => onAnswer(true)}>
                        {t("petStatus.approval.allow")}
                    </button>
                </div>
            </div>
        </div>
    );
}
