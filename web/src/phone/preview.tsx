import { createRoot } from "react-dom/client";
import "./styles.css";
import { PHONE_STATES } from "./states";

const id = new URLSearchParams(location.search).get("state");
const found = PHONE_STATES.find((s) => s.id === id);

if (found?.trust === "hang") window.fetch = () => new Promise<Response>(() => undefined);
if (found?.trust === "fail") window.fetch = () => Promise.reject(new TypeError("Failed to fetch"));

function Index() {
  return (
    <ul style={{ font: "16px system-ui", lineHeight: 2 }}>
      {PHONE_STATES.map((s) => (
        <li key={s.id}>
          <a href={`?state=${s.id}`}>
            {s.row}: {s.title}
          </a>
        </li>
      ))}
    </ul>
  );
}

createRoot(document.getElementById("root")!).render(found ? found.node : <Index />);
