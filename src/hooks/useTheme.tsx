import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import type { ThemeMode } from "../types/ipc.ts";
import {
  applyThemeMode,
  loadThemeMode,
  resolveEffectiveTheme,
  saveThemeMode,
} from "../lib/theme.ts";

interface ThemeContextValue {
  themeMode: ThemeMode;
  effectiveTheme: "light" | "dark";
  setThemeMode: (mode: ThemeMode) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [themeMode, setThemeModeState] = useState<ThemeMode>(() => {
    const initial = loadThemeMode();
    if (typeof document !== "undefined") {
      applyThemeMode(initial);
    }
    return initial;
  });

  const [effectiveTheme, setEffectiveTheme] = useState<"light" | "dark">(() =>
    resolveEffectiveTheme(themeMode)
  );

  const setThemeMode = useCallback((mode: ThemeMode) => {
    setThemeModeState(mode);
    saveThemeMode(mode);
    applyThemeMode(mode);
    setEffectiveTheme(resolveEffectiveTheme(mode));
  }, []);

  useEffect(() => {
    applyThemeMode(themeMode);
    setEffectiveTheme(resolveEffectiveTheme(themeMode));

    if (
      themeMode !== "system" ||
      typeof window === "undefined" ||
      typeof window.matchMedia !== "function"
    ) {
      return;
    }

    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => {
      setEffectiveTheme(media.matches ? "dark" : "light");
    };
    media.addEventListener("change", listener);
    return () => media.removeEventListener("change", listener);
  }, [themeMode]);

  const value = useMemo<ThemeContextValue>(
    () => ({ themeMode, effectiveTheme, setThemeMode }),
    [themeMode, effectiveTheme, setThemeMode]
  );

  return (
    <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>
  );
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) {
    throw new Error("useTheme must be used inside ThemeProvider");
  }
  return ctx;
}
