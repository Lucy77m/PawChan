import "./pet-surface.css";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";

interface MenuItem {
    label: string;
    onClick: () => void;
    danger?: boolean;
}

interface PetContextMenuProps {
    visible: boolean;
    x: number;
    y: number;
    onClose: () => void;
    items: MenuItem[];
}

export default function PetContextMenu({ visible, x, y, onClose, items }: PetContextMenuProps) {
    const menuRef = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!visible) return;
        const handleClick = (e: MouseEvent) => {
            if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
                onClose();
            }
        };
        document.addEventListener("mousedown", handleClick);
        return () => document.removeEventListener("mousedown", handleClick);
    }, [visible, onClose]);

    // The menu cannot leave the small pet window, so move it back inside.
    const [position, setPosition] = useState({ left: x, top: y });
    useLayoutEffect(() => {
        const menu = menuRef.current;
        if (!visible || !menu) return;
        setPosition({
            left: Math.max(4, Math.min(x, window.innerWidth - menu.offsetWidth - 4)),
            top: Math.max(4, Math.min(y, window.innerHeight - menu.offsetHeight - 4)),
        });
    }, [visible, x, y, items.length]);

    return (
        <AnimatePresence>
            {visible && (
                <motion.div
                    ref={menuRef}
                    initial={{ opacity: 0, scale: 0.92 }}
                    animate={{ opacity: 1, scale: 1 }}
                    exit={{ opacity: 0, scale: 0.92 }}
                    transition={{ duration: 0.12 }}
                    className="paw-surface paw-menu"
                    style={position}
                >
                    {items.map((item, i) => (
                        <button
                            key={i}
                            onClick={() => { item.onClick(); onClose(); }}
                            type="button"
                            data-danger={item.danger}
                        >
                            {item.label}
                        </button>
                    ))}
                </motion.div>
            )}
        </AnimatePresence>
    );
}
