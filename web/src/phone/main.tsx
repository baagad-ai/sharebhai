import { createRoot } from "react-dom/client";
import "./styles.css";
import { App } from "./App";
import { registerApp } from "./registerApp";

registerApp(document, navigator, location);
createRoot(document.getElementById("root")!).render(<App />);
