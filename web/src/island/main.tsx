import { createRoot } from "react-dom/client";
import "./styles.css";
import { Island } from "./Island";
import { parseSurface } from "./hosted";

createRoot(document.getElementById("root")!).render(<Island hosted={parseSurface(window.location.search)} />);