export type IndexTabId = "surah" | "juz" | "pages" | "yours";

export interface IndexTab {
  readonly id: IndexTabId;
  readonly label: string;
  readonly href: string;
}
