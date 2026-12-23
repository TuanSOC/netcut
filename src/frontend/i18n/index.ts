import { useMemo } from "react";
import { useApp } from "@/stores/app";
import type { Alert, AppError } from "@/types";
import { en } from "./en";
import { vi } from "./vi";

export type Key = keyof typeof vi;
export type Lang = "vi" | "en";
export type T = (key: Key, params?: Record<string, unknown>) => string;

const dictionaries: Record<Lang, Record<Key, string>> = { vi, en };

export function translate(lang: Lang, key: Key, params?: Record<string, unknown>): string {
  const text = dictionaries[lang][key] ?? key;
  return params ? text.replace(/\{(\w+)\}/g, (_, p: string) => String(params[p] ?? "?")) : text;
}

export function useT(): { t: T; lang: Lang } {
  const lang = useApp((s) => s.settings?.language ?? "vi");
  return useMemo(() => ({ lang, t: (key, params) => translate(lang, key, params) }), [lang]);
}

export function errorText(t: T, e: AppError): string {
  const key = `err.${e.code}` as Key;
  return t(key in vi ? key : "err.internal", { message: e.message });
}

export function alertText(t: T, a: Alert): { title: string; detail: string } {
  const key = `al.${a.kind}` as Key;
  if (!(key in vi)) return { title: a.kind, detail: "" };
  const change = `chg.${String(a.evidence.change)}` as Key;
  const known = Object.entries(a.evidence).map(([k, v]) => [k, v ?? t("common.unknown")]);
  const params = { ...Object.fromEntries(known), change: change in vi ? t(change) : a.evidence.change };
  return { title: t(key), detail: t(`${key}.d` as Key, params) };
}
