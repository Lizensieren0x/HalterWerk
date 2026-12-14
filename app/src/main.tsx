import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Fehlergrenze } from "./Fehlergrenze";
import "./stil.css";

createRoot(document.getElementById("root")!).render(
  <Fehlergrenze>
    <App />
  </Fehlergrenze>,
);
