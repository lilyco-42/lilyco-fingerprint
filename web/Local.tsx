import React, { useState, useEffect, useRef } from "react";
import { RadialFillButton as Button } from "@lyco-team/lilyco-ui";
import { DotMatrixLoader } from "@lyco-team/lilyco-ui/openui";
import type { components } from "./api";
import labels from "./local.toml?raw";
import { parse } from "smol-toml";
type S = components["schemas"];
type Row = { target: S["Target"]; data?: S["ResultRow"]; error?: number };
const words = parse(labels) as Record<string, Record<string, string>>;
const headers = { "X-Lilyco": "local", "Content-Type": "application/json" };
async function get<T>(path: string): Promise<T> {
  const res = await fetch("/api/" + path, { headers, cache: "no-store" });
  if (!res.ok) throw Error();
  return res.json();
}
export function Local({ lang }: { lang: string }) {
  const t = words[lang || (navigator.language.startsWith("zh") ? "zh" : "en")];
  const [catalog, set] = useState<S["Catalog"]>(),
    [entries, H] = useState<S["Entry"][]>([]),
    [targets, P] = useState<S["Target"][]>([]),
    [rounds, N] = useState(1),
    [rows, R] = useState<Row[]>([]),
    [busy, B] = useState(false),
    [error, E] = useState(false);
  const [occupied, setOccupied] = useState(false);
  useEffect(() => {
    let active = true;
    let timer: number;
    async function poll() {
      try {
        const value = await get<boolean>("probe/status");
        if (active) setOccupied(value);
      } catch {
        if (active) setOccupied(false);
      } finally {
        if (active) timer = window.setTimeout(poll, 2500);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, []);
  const cancel = useRef(false);
  const name = (x: S["Target"]) => x.agent + " · " + (x.model ?? t.default);
  const reason = (code: number) =>
    (
      ({
        429: t.busy,
        503: t.scorer,
        401: t.login,
        403: t.policy,
        404: t.model,
        502: t.cli,
        504: t.timeout,
        422: t.invalid,
      }) as Record<number, string>
    )[code] ?? t.fail;
  async function refresh() {
    B(true);
    E(false);
    try {
      set(await get<S["Catalog"]>("agents"));
      P([]);
      N(1);
      H(await get<S["Entry"][]>("history"));
    } catch {
      E(true);
    } finally {
      B(false);
    }
  }
  useEffect(() => {
    void refresh();
  }, []);
  const count = rounds * targets.length;
  async function run() {
    if (!count || !window.confirm(t.confirm + " " + count)) return;
    B(true);
    R([]);
    E(false);
    cancel.current = false;
    try {
      for (let i = 0; i < count && !cancel.current; i++) {
        const target = targets[i % targets.length];
        const r = await fetch("/api/probe", {
          method: "POST",
          headers,
          body: JSON.stringify(target),
        });
        const row: Row = r.ok
          ? { target, data: await r.json() }
          : { target, error: r.status };
        R((old) => [...old, row]);
        if (!r.ok) break;
      }
      H(await get<S["Entry"][]>("history"));
    } catch {
      E(true);
    } finally {
      B(false);
    }
  }
  return (
    <>
      <p>{t.summary}</p>
      <section className="local">
        <header>
          <h2>
            {t.title} · {catalog?.choices.length ?? "—"}
          </h2>
          <button disabled={busy} onClick={refresh}>
            {t.refresh}
          </button>
        </header>
        <p>{t.notice}</p>
        {catalog?.warnings.map((w) => (
          <strong key={w}>
            {t.warning}: {w}{" "}
          </strong>
        ))}
        <div className="choices">
          {catalog?.choices.map((c) => (
            <label key={name(c.target)}>
              <input
                type="checkbox"
                checked={targets.includes(c.target)}
                disabled={busy || !c.installed}
                onChange={(e) =>
                  P(
                    e.target.checked
                      ? [...targets, c.target]
                      : targets.filter((x) => x !== c.target),
                  )
                }
              />
              <span>
                {name(c.target)}
                <small>
                  {[
                    !c.installed && t.missing,
                    c.cached && t.cache,
                    c.historical && t.history,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </small>
              </span>
            </label>
          ))}
        </div>
        <footer>
          <label>
            {t.rounds}　
            <input
              type="number"
              min={1}
              max={catalog?.max_rounds ?? 1}
              value={rounds}
              disabled={busy}
              onChange={(e) =>
                N(
                  Math.max(
                    1,
                    Math.min(
                      catalog?.max_rounds ?? 1,
                      Math.floor(Number(e.target.value) || 1),
                    ),
                  ),
                )
              }
            />
          </label>
          <Button disabled={busy || occupied || !count} onClick={run}>
            {t.run} · {count}
          </Button>
          {busy && (
            <>
              <DotMatrixLoader />
              {count > 0 && (
                <button onClick={() => (cancel.current = true)}>
                  {t.stop} · {rows.length}/{count}
                </button>
              )}
            </>
          )}
        </footer>
        {occupied && !busy && <p role="status">{t.occupied}</p>}
        {error && <strong role="alert">{t.fail}</strong>}
        <div aria-live="polite">
          {rows.map(({ target, data, error }, i) => (
            <article key={i}>
              <b>
                {name(target)}　{data && data.ms + " ms"}
              </b>
              {error && <strong> · {reason(error)}</strong>}
              {data && (
                <>
                  <p>
                    {!data.saved && t.save}{" "}
                    {data.report.insufficient && <strong>{t.weak} · </strong>}
                    {t.rank}
                  </p>
                  {data.report.ranked.map((m) => (
                    <div className="row" key={m.name}>
                      {m.name}
                      <b>{m.score.toFixed(3)}</b>
                    </div>
                  ))}
                </>
              )}
            </article>
          ))}
        </div>
        {entries.length > 0 && (
          <details>
            <summary>
              {t.recent} · {entries.length}
            </summary>
            {entries.map((e, i) => (
              <div key={i} className="row">
                <span>
                  {name(e.target)} ·{" "}
                  {new Date(e.at * 1000).toLocaleString(lang || undefined)}
                </span>
                <b>
                  {e.outcome === "?"
                    ? t.weak
                    : /^E[0-9]{3}$/.test(e.outcome)
                      ? e.outcome + " · " + reason(Number(e.outcome.slice(1)))
                      : e.outcome}{" "}
                  · {e.ms} ms
                </b>
              </div>
            ))}
          </details>
        )}
      </section>
    </>
  );
}
