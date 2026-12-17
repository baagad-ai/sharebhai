import { createRoot } from "react-dom/client";
import { useState } from "react";
import "./styles.css";
import { Tour } from "./Tour";

function Preview() {
  const [step, setStep] = useState("tour-offer");
  const offer = new URLSearchParams(location.search).get("offer") === "1";
  return (
    <>
      <div className={`shade s-setup k-${step}`} aria-hidden />
      <div className={`shell s-setup k-${step}`} data-mode="setup">
        <div className="in" data-stage>
          <Tour offer={offer} onClose={() => (document.body.dataset.closed = "1")} onStep={setStep} />
        </div>
      </div>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<Preview />);
