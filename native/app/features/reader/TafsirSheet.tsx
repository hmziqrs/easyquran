import { signal, Text, View } from "nsh";
import { EqQuran } from "eq-native";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "shadcn-nsh/sheet";
import { PlatformPopup } from "../../ui";
import { tr } from "../../stores/app";
import { asRecord, describeError, str, tafsirs } from "./data";
import { languagePriority, prioritized } from "./TranslationSheet";
import type { VerseData } from "./model";

type TafsirText = { state: "loading" } | { state: "ready"; text: string } | { state: "failed"; message: string };

let lastTafsir: string | null = null;

export function TafsirSheet(props: { verse: VerseData; onClose: () => void }) {
  const entries = prioritized(tafsirs(), languagePriority());
  const initial = Math.max(0, entries.findIndex((entry) => entry.id === lastTafsir));
  const selected = signal(initial);
  const body = signal<TafsirText>({ state: "loading" });
  let token = 0;
  const load = (index: number): void => {
    const entry = entries[index];
    if (entry === undefined) return;
    lastTafsir = entry.id;
    token += 1;
    const mine = token;
    body.set({ state: "loading" });
    EqQuran.readAyah(entry.id, props.verse.surah, props.verse.ayah).then(
      (value) => {
        if (mine === token) body.set({ state: "ready", text: str(asRecord(value), "text") });
      },
      (error: unknown) => {
        if (mine === token) body.set({ state: "failed", message: describeError(error) });
      },
    );
  };
  load(initial);
  const message = (): string => {
    const current = body();
    if (current.state === "loading") return tr("reader_share_loading", "Loading…");
    if (current.state === "failed") return tr("reader_network_unavailable", "Couldn't load the commentary.");
    if (current.text === "") return tr("reader_translation_empty_verse", "No commentary for this verse.");
    return current.text;
  };
  return (
    <Sheet
      open
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
    >
      <SheetContent side="bottom" testID="tafsir-sheet">
        <SheetHeader>
          <SheetTitle>{tr("reader_commentary_label", "Commentary")}</SheetTitle>
          <SheetDescription>{props.verse.key}</SheetDescription>
        </SheetHeader>
        <View class="gap-3 p-4">
          <If when={entries.length > 0} else={<Text class="text-sm text-muted-foreground">{tr("reader_translations_no_matches", "No commentary available")}</Text>}>
            <PlatformPopup
              items={entries.map((entry) => entry.name)}
              selected={selected()}
              label={tr("reader_translations_commentary", "Commentary")}
              onChange={(index) => {
                selected.set(index);
                load(index);
              }}
            />
            <View class="pb-6">
              <Text class="text-base leading-relaxed text-foreground" testID="tafsir-text">
                {message()}
              </Text>
            </View>
          </If>
        </View>
      </SheetContent>
    </Sheet>
  );
}
