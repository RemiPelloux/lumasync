import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";
import { installErrorLogging } from "./diagnostics";

import { MobileApp } from "./mobile/MobileApp";

installErrorLogging();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {location.pathname === "/mobile" ? <MobileApp /> : <App />}
  </StrictMode>,
);
