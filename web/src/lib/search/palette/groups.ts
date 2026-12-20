import type { PaletteGroup } from "./types";

export const PaletteGroups = {
  JumpTo: { id: "jump-to", label: "Jump to", order: 10 },
  RecentQueries: { id: "recent-queries", label: "Recent searches", order: 15 },
  QuranText: { id: "quran-text", label: "Quran text", order: 20 },
  TranslationText: { id: "translation-text", label: "Translation", order: 25 },
  Surahs: { id: "surahs", label: "Surahs", order: 30 },
  Ranges: { id: "ranges", label: "Juz & pages", order: 40 },
  Sajdas: { id: "sajdas", label: "Sajdas", order: 45 },
  Settings: { id: "settings", label: "Settings", order: 55 },
  AppPages: { id: "app-pages", label: "Pages", order: 56 },
  Site: { id: "site", label: "Pages", order: 90 },
  Actions: { id: "actions", label: "Actions", order: 100 },
} as const satisfies Record<string, PaletteGroup>;
