import React, { useEffect, useRef, useState } from "react";
import { parse } from "smol-toml";
import raw from "./controls.toml?raw";
const copy = parse(raw) as Record<string, Record<string, string>>;
const languages = ["", "zh", "en"];
const themes = ["system", "light", "dark"];
function useChoice(key: string, values: string[]) {
  const [v, set] = useState(() => {
    try {
      const x = localStorage.getItem("lilyco." + key);
      if (x && values.includes(x)) return x;
    } catch {}
    return values[0];
  });
  useEffect(() => {
    try {
      localStorage.setItem("lilyco." + key, v);
    } catch {}
  }, [key, v]);
  return [
    v,
    set,
    () => set(values[(values.indexOf(v) + 1) % values.length]),
  ] as const;
}
export function useControls() {
  const [language, L, cycleLang] = useChoice("language", languages);
  const [theme, T, cycleTheme] = useChoice("theme", themes);
  const [system, S] = useState(navigator.language);
  const lang = language || (system.startsWith("zh") ? "zh" : "en");
  const t = copy[lang];
  const dialog = useRef<HTMLDialogElement>(null);
  const action = () =>
    document.querySelector<HTMLButtonElement>("[data-primary]")?.click();
  const menu = () =>
    dialog.current?.open ? dialog.current.close() : dialog.current?.showModal();
  useEffect(() => {
    const change = () => S(navigator.language);
    const key = (e: KeyboardEvent) => {
      if (e.isComposing || e.repeat || !(e.metaKey || e.ctrlKey) || e.altKey)
        return;
      const k = e.key.toLowerCase();
      if (!e.shiftKey && k === "k") menu();
      else if (e.shiftKey && k === "l") cycleLang();
      else if (e.shiftKey && k === "d") cycleTheme();
      else if (!e.shiftKey && k === "enter" && !dialog.current?.open) action();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    window.addEventListener("languagechange", change);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("languagechange", change);
    };
  });
  useEffect(() => {
    const root = document.documentElement;
    root.lang = lang;
    root.style.colorScheme = theme === "system" ? "light dark" : theme;
  }, [theme, lang]);
  const controls = (
    <nav aria-label={t.menu}>
      <label>
        {t.language}
        <select value={language} onChange={(e) => L(e.target.value)}>
          <option value="">{t.system}</option>
          <option value="zh">中文</option>
          <option value="en">English</option>
        </select>
      </label>
      <label>
        {t.theme}
        <select value={theme} onChange={(e) => T(e.target.value)}>
          {themes.map((x) => (
            <option key={x} value={x}>
              {t[x]}
            </option>
          ))}
        </select>
      </label>
      <button onClick={menu}>{t.menu} · Ctrl/⌘ K</button>
      <dialog ref={dialog} aria-label={t.menu}>
        <h2>{t.menu}</h2>
        <button onClick={cycleLang}>{t.switchLang} · Ctrl/⌘ Shift L</button>
        <button onClick={cycleTheme}>{t.switchTheme} · Ctrl/⌘ Shift D</button>
        <button
          onClick={() => {
            menu();
            action();
          }}
        >
          {t.go} · Ctrl/⌘ Enter
        </button>
        <button onClick={menu}>{t.close} · Esc</button>
      </dialog>
    </nav>
  );
  return { lang, controls };
}
