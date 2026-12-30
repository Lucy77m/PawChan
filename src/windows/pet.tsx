import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "../index.css";
import "../ui/i18n";
import PetWindow from "./PetWindow";
import GuestPet from "../features/workshop/GuestPet";

// Guest windows share this page and draw only their character.
const guest = getCurrentWindow().label.startsWith("guest-");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
        {guest ? <GuestPet /> : <PetWindow />}
    </React.StrictMode>
);
