import { useControls } from "./Controls";
const pages = import.meta.env.MODE === "pages";
import { Local } from "./Local";
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { RadialFillButton as Button } from "@lyco-team/lilyco-ui";
import { DotMatrixLoader } from "@lyco-team/lilyco-ui/openui";
import "@lyco-team/lilyco-ui/styles.css";
import "@lyco-team/lilyco-ui/openui.css";
import "./style.css";
import { parse } from "smol-toml";
import labels from "./labels.toml?raw";
import type { components } from "./api";
type S = components["schemas"];
const dict = parse(labels) as Record<string, Record<string, string>>;
function App() {
  const { lang, controls } = useControls();
  const [task, T] = useState<S["Task"]>(),
    [text, X] = useState(""),
    [report, R] = useState<S["Report"]>(),
    [busy, B] = useState(false),
    [error, E] = useState(false),
    [copied, C] = useState(false);
  const t = dict[lang];
  async function run(sample?: S["Sample"]) {
    B(true);
    E(false);
    C(false);
    try {
      if (pages) {
        const web = await import("./browser");
        if (sample) R(await web.score(sample));
        else {
          T(web.challenge());
          R(undefined);
          X("");
        }
        return;
      }
      const res = await fetch(
        sample ? "/api/score" : "/api/challenge",
        sample
          ? {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify(sample),
            }
          : {},
      );
      if (!res.ok) throw Error();
      if (sample) R(await res.json());
      else {
        T(await res.json());
        R(undefined);
        X("");
      }
    } catch {
      E(true);
    } finally {
      B(false);
    }
  }
  useEffect(() => {
    void run();
  }, []);
  return (
    <main>
      <header>
        <b>◍　LILYCO / FP</b>
        {controls}
      </header>
      <h1>{t.title}</h1>
      {pages ? <p>{t.browser}</p> : <Local lang={lang} />}
      <div className="grid">
        <section>
          <h2>01　{t.prompt}</h2>
          <textarea aria-label={t.prompt} readOnly value={task?.prompt ?? ""} />
          <footer>
            <Button
              disabled={!task || busy}
              onClick={() =>
                navigator.clipboard
                  .writeText(task?.prompt ?? "")
                  .then(() => C(true))
                  .catch(() => E(true))
              }
            >
              {copied ? t.done : t.copy}
            </Button>
            <button disabled={busy} onClick={() => run()}>
              {t.renew}
            </button>
          </footer>
          <h2>
            02　{t.reply} · {task?.expected}
          </h2>
          <textarea
            aria-label={t.reply}
            disabled={busy || !task}
            value={text}
            onChange={(e) => {
              X(e.target.value);
              R(undefined);
              E(false);
            }}
          />
          <Button
            data-primary=""
            disabled={!task || !text.trim() || busy}
            onClick={() => task && run({ text, expected: task.expected })}
          >
            {t.run}
          </Button>
          {error && <p role="alert">{t.error}</p>}
        </section>
        <section aria-live="polite">
          <h2>{t.rank}</h2>
          {busy ? (
            <DotMatrixLoader />
          ) : report ? (
            <article>
              <p>
                {t.count} · {report.numbers}
              </p>
              {report.insufficient && <strong>{t.weak}</strong>}
              {report.ranked.length === 0 ? (
                <p>{t.none}</p>
              ) : (
                report.ranked.map((r, i) => (
                  <div className="row" key={i}>
                    <span>
                      {i + 1}　{r.name}
                    </span>
                    <b>{r.score.toFixed(3)}</b>
                  </div>
                ))
              )}
              <p>{t.note}</p>
              <small>Dubias · {report.bank}</small>
            </article>
          ) : (
            <p>{t.idle}</p>
          )}
        </section>
      </div>
    </main>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
