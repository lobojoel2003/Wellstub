import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { AppProvider } from "./context";
import { ImportProvider } from "./importer";
import "./styles.css";

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <AppProvider>
      <ImportProvider>
        <App />
      </ImportProvider>
    </AppProvider>
  </StrictMode>,
);
