import type { LanguageMode } from "@/types/ipc";
import { en } from "./en";
import { ko } from "./ko";

export type Dict = typeof ko | typeof en;

export function getDictionary(lang: LanguageMode): Dict {
  return lang === "en-US" ? en : ko;
}
