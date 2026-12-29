import { events, commands } from "@/lib/generated/ipc";
import { useState, useEffect, useRef, useCallback } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { createEventSubscriptions } from "@/lib/event-subscriptions";
import { HarnessApprovalCard, HarnessStatusCard } from "@/features/harness/HarnessBubbleCards";
import { isHarnessSnapshot, type HarnessSnapshot } from "@/features/harness/harness-state";
import type { PendingApproval } from "@/lib/generated/ipc";

function LoadingDots() {
    const [count, setCount] = useState(1);
    useEffect(() => {
        const id = setInterval(() => setCount(c => c >= 3 ? 1 : c + 1), 500);
        return () => clearInterval(id);
    }, []);
    return (
        <span>
            {".".repeat(count)}
            <span style={{ opacity: 0 }}>{".".repeat(3 - count)}</span>
        </span>
    );
}

export default function BubbleWindow() {
    const [text, setText] = useState("");
    const [chatVisible, setChatVisible] = useState(false);
    const [source, setSource] = useState<"chat" | "harness">("chat");
    const [harness, setHarness] = useState<HarnessSnapshot | null>(null);
    const [approval, setApproval] = useState<PendingApproval | null>(null);
    const [resolving, setResolving] = useState(false);
    const scrollRef = useRef<HTMLDivElement>(null);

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
    const cardMotion = {
        initial: { opacity: 0, y: 8, scale: 0.95 },
        animate: { opacity: 1, y: 0, scale: 1 },
        exit: { opacity: 0, y: 8, scale: 0.95 },
        transition: { duration: 0.2 },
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
                ) : harnessStatus ? (
                    <motion.div
                        key="harness-status"
                        {...cardMotion}
                        style={{ width: "100%", display: "flex", justifyContent: "center" }}
                    >
                        <HarnessStatusCard snapshot={harnessStatus} />
                    </motion.div>
                ) : showChat && (
                    <motion.div
                        key="chat-bubble"
                        initial={{ opacity: 0, y: 8, scale: 0.95 }}
                        animate={{ opacity: 1, y: 0, scale: 1 }}
                        exit={{ opacity: 0, y: 8, scale: 0.95 }}
                        transition={{ duration: 0.2 }}
                        style={{
                            position: "relative",
                            maxWidth: "290px",
                            width: "100%",
                            background: "rgba(15, 15, 25, 0.92)",
                            color: "#fff",
                            borderRadius: "16px",
                            fontSize: "13px",
                            lineHeight: "1.6",
                            backdropFilter: "blur(12px)",
                            border: "1px solid rgba(255,255,255,0.15)",
                            // 去掉 boxShadow，避免透明窗口上出现多余阴影
                            overflow: "visible",
                            pointerEvents: "auto",
                        }}
                    >
                        {/* Header */}
                        <div style={{
                            padding: "8px 14px 4px",
                            fontSize: "11px",
                            color: "rgba(255,255,255,0.4)",
                            borderBottom: "1px solid rgba(255,255,255,0.08)",
                            borderRadius: "16px 16px 0 0",
                        }}>
                            Kokoro
                        </div>

                        {/* Scrollable content */}
                        <div
                            ref={scrollRef}
                            style={{
                                padding: "8px 14px 12px",
                                maxHeight: "160px",
                                overflowY: text === "..." ? "hidden" : "auto",
                                wordBreak: "break-word",
                                borderRadius: "0 0 16px 16px",
                                scrollbarWidth: "thin",
                                scrollbarColor: "rgba(255,255,255,0.2) transparent",
                            }}
                        >
                            {text === "..." ? <LoadingDots /> : text}
                        </div>

                        {/* Tail pointing down toward pet window */}
                        <div style={{
                            position: "absolute",
                            bottom: "-8px",
                            left: "50%",
                            transform: "translateX(-50%)",
                            width: 0,
                            height: 0,
                            borderLeft: "8px solid transparent",
                            borderRight: "8px solid transparent",
                            borderTop: "8px solid rgba(15, 15, 25, 0.92)",
                            // 确保 tail 在气泡圆角之外渲染
                            zIndex: 1,
                        }} />
                    </motion.div>
                )}
            </AnimatePresence>
        </div>
    );
}
