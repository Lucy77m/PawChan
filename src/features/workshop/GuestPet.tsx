// pattern: Imperative Shell
import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { commands, type GuestPet as Guest } from "@/lib/generated/ipc";
import { AvatarStage, type AvatarModel } from "@/features/avatar/AvatarStage";
import "@/features/pet/pet-surface.css";

/** A second companion on the desktop: drag it around, or send it home with the small button. */
export default function GuestPet() {
    const { t } = useTranslation();
    const [guest, setGuest] = useState<Guest | null>(null);
    const [model, setModel] = useState<AvatarModel>();
    const [hovered, setHovered] = useState(false);

    useEffect(() => {
        let disposed = false;
        void commands.getGuestPet().then((next) => {
            if (disposed || !next) return;
            setGuest(next);
            if (next.langcore_model) setModel({ kind: "langcore", id: next.langcore_model });
            else if (next.vrm_model) setModel({ kind: "vrm", id: next.vrm_model });
        }).catch(console.error);
        return () => { disposed = true; };
    }, []);

    return (
        <div
            data-guest-pet={guest?.character_id}
            onPointerEnter={() => setHovered(true)}
            onPointerLeave={() => setHovered(false)}
            onMouseDown={(event) => {
                if (event.button === 0) void getCurrentWindow().startDragging().catch(console.error);
            }}
            style={{ width: "100vw", height: "100vh", position: "relative", overflow: "hidden", cursor: "grab" }}
        >
            <div style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
                {model && (
                    <AvatarStage model={model} backgroundAlpha={0} displayMode="full" gazeTracking maxFps={30}
                        fixedSize={{ width: window.innerWidth, height: window.innerHeight }} />
                )}
            </div>
            {hovered && guest && (
                <button type="button" className="paw-surface paw-hint" style={{ top: 8, bottom: "auto", display: "flex", alignItems: "center", gap: 4, cursor: "pointer" }}
                    onMouseDown={(event) => event.stopPropagation()}
                    onClick={() => void commands.closeGuestPet().catch(console.error)}
                    aria-label={t("guestPet.leave", { name: guest.name })}>
                    <X size={12} aria-hidden="true" />{guest.name}
                </button>
            )}
        </div>
    );
}
