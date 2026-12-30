import { events, commands } from "@/lib/generated/ipc";
import "@/features/pet/pet-surface.css";
import { useState, useEffect, useRef, useCallback } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { createEventSubscriptions } from "@/lib/event-subscriptions";
import { HarnessApprovalCard, HarnessStatusCard } from "@/features/harness/HarnessBubbleCards";
import { isHarnessSnapshot, type HarnessSnapshot } from "@/features/harness/harness-state";
import { DesktopConfirmCard, useDesktopConfirmation } from "@/features/desktop-control/DesktopConfirmCard";
import type { PendingApproval } from "@/lib/generated/ipc";

function LoadingDots() {
    return <span className="paw-dots" aria-hidden="true"><i /><i /><i /></span>;
}

export default function BubbleWindow() {
    const [text, setText] = useState("");
    const [chatVisible, setChatVisible] = useState(false);
    const [source, setSource] = useState<"chat" | "harness">("chat");
    const [harness, setHarness] = useState<HarnessSnapshot | null>(null);
    const [approval, setApproval] = useState<PendingApproval | null>(null);
    const [resolving, setResolving] = useState(false);
    const scrollRef = useRef<HTMLDivElement>(null);
    const desktop = useDesktopConfirmation();

    useEffect(() => {
        const subscriptions = createEventSubscriptions();
        let disposed = false;
        let harnessRevision = 0;
        let approvalRevision = 0;
        let chatRevision = 0;

        void subscriptions.listen(events.bubbleTextUpdate.listen, (event) => {
            if (disposed) return;
            chatRevision++;
            setText(event.payload);
            setChatVisible(true);
            setSource("chat");
        });
        void subscriptions.listen(events.harnessStateUpdated.listen, ({ payload }) => {
            if (disposed || !isHarnessSnapshot(payload)) return;
            harnessRevision++;
            setHarness(payload);
            setSource("harness");
        });
        void subscriptions.listen(events.harnessApprovalRequested.listen, ({ payload }) => {
            if (disposed || !payload) return;
            approvalRevision++;
            setApproval(payload);
            setResolving(false);
        });
        void subscriptions.listen(events.harnessApprovalResolved.listen, ({ payload }) => {
            if (disposed || !payload) return;
            setApproval((current) => (current && current.id === payload.id ? null : current));
            setResolving(false);
        });

        void commands.getHarnessState()
            .then((snapshot) => {
                if (disposed || harnessRevision > 0 || chatRevision > 0
                    || !isHarnessSnapshot(snapshot) || snapshot.state === "idle") return;
                setHarness(snapshot);
                setSource("harness");
            })
            .catch(() => {});
        void commands.getPendingHarnessApprovals()
            .then((approvals) => {
                if (disposed || approvalRevision > 0 || !Array.isArray(approvals) || approvals.length === 0) return;
                setApproval(approvals[0]);
            })
            .catch(() => {});

        return () => {
            disposed = true;
            subscriptions.dispose();
        };
    }, []);

    const handleResolve = useCallback(async (allow: boolean) => {
        const current = approval;
        if (!current || resolving) return;
        setResolving(true);
        try {
            await commands.resolveHarnessApproval(current.id, allow, allow ? null : "Denied in PawChan");
            setApproval((prev) => (prev && prev.id === current.id ? null : prev));
        } catch (error) {
            console.error("[BubbleWindow] Failed to resolve harness approval:", error);
        } finally {
            setResolving(false);
        }
    }, [approval, resolving]);

    // Auto-scroll to bottom as text streams in
    useEffect(() => {
        if (scrollRef.current) {
            scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
        }
    }, [text]);

    const harnessStatus = source === "harness" && harness && harness.state !== "idle" ? harness : null;
    const showChat = chatVisible && Boolean(text);
    // A window raised only for a confirmation goes away again, so it cannot cover what is clicked next.
    const hadCard = useRef(false);
    const otherContent = Boolean(approval || harnessStatus || showChat);
    useEffect(() => {
        if (desktop.card) {
            hadCard.current = true;
        } else if (hadCard.current) {
            hadCard.current = false;
            if (!otherContent) void commands.hideBubbleWindow().catch(() => {});
        }
    }, [desktop.card, otherContent]);

    const cardMotion = {
        initial: { opacity: 0, y: 6, scale: 0.97 },
        animate: { opacity: 1, y: 0, scale: 1 },
        exit: { opacity: 0, y: 6, scale: 0.97 },
        transition: { duration: 0.18 },
    };

    return (
        <div style={{
            width: "100vw",
            height: "100vh",
            display: "flex",
            alignItems: "flex-end",
            justifyContent: "center",
            // 底部留出 tail 高度 + 间距，避免 tail 被裁切
            paddingBottom: "20px",
            background: "transparent",
            pointerEvents: "none",
        }}>
            <AnimatePresence>
                {approval ? (
                    <motion.div
                        key={`approval-${approval.id}`}
                        {...cardMotion}
                        style={{ width: "100%", display: "flex", justifyContent: "center" }}
                    >
                        <HarnessApprovalCard
                            approval={approval}
                            resolving={resolving}
                            onResolve={(allow) => { void handleResolve(allow); }}
                        />
                    </motion.div>
                ) : desktop.card ? (
                    <motion.div
                        key={`desktop-${desktop.card.approval_request_id}`}
                        {...cardMotion}
                        style={{ width: "100%", display: "flex", justifyContent: "center" }}
                    >
                        <DesktopConfirmCard card={desktop.card} onAnswer={desktop.answer} />
                    </motion.div>
                ) : harnessStatus ? (
                    <motion.div
                        key="harness-status"
                        {...cardMotion}
                        style={{ width: "100%", display: "flex", justifyContent: "center" }}
                    >
                        <HarnessStatusCard snapshot={harnessStatus} />
                    </motion.div>
                ) : showChat && (
                    <motion.div key="chat-bubble" {...cardMotion} className="paw-surface paw-card">
                        <div ref={scrollRef} className="paw-speech">
                            {text === "..." ? <LoadingDots /> : text}
                        </div>
                    </motion.div>
                )}
            </AnimatePresence>
        </div>
    );
}
