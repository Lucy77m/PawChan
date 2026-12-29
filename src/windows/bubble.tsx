import React from "react";
import ReactDOM from "react-dom/client";
import "../ui/i18n";
import BubbleWindow from "./BubbleWindow";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
        <BubbleWindow />
    </React.StrictMode>
);
