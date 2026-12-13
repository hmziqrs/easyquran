import { computed, List, locale, localeSettings, signal, Text, View } from "nsh";
import { EqQuran } from "eq-native";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "shadcn-nsh/sheet";
import { PlatformButton, PlatformSearchField } from "../../ui";
import { QuranStore, tr } from "../../stores/app";
import { catalogue, type CatalogueEntry, trArgs } from "./data";

const ROW_HEIGHT = 60;

export function languagePriority(): string[] {
  const settings = localeSettings();
  return EqQuran.languagePriority([locale(), ...settings.languages], settings.timeZone);
}

function rankOf(priority: readonly string[], entry: CatalogueEntry): number {
  const at = priority.indexOf(entry.languageCode.toLowerCase());
  if (at < 0) return priority.length;
  return at;
}

export function prioritized(entries: readonly CatalogueEntry[], priority: readonly string[]): CatalogueEntry[] {
  return [...entries].sort((a, b) => {
    const byRank = rankOf(priority, a) - rankOf(priority, b);
    if (byRank !== 0) return byRank;
    const byProvenance = a.provenanceRank - b.provenanceRank;
    if (byProvenance !== 0) return byProvenance;
    return a.name.localeCompare(b.name);
  });
}

function matches(entry: CatalogueEntry, query: string): boolean {
  if (query === "") return true;
  const needle = query.toLowerCase();
  return [entry.name, entry.translator, entry.language, entry.nativeName, entry.languageCode].some((field) =>
    field.toLowerCase().includes(needle),
  );
}

function subtitle(entry: CatalogueEntry): string {
  const parts = [entry.flag, entry.nativeName || entry.language, entry.translator].filter((part) => part !== "");
  return parts.join(" · ");
}

export function TranslationSheet(props: { current: string | null; onPick: (id: string | null) => void; onClose: () => void }) {
  const query = signal("");
  const ordered = prioritized(
    catalogue().filter((entry) => !entry.isTafsir),
    languagePriority(),
  );
  const visible = computed(() => ordered.filter((entry) => matches(entry, query().trim())));
  const installed = (): ReadonlySet<string> => new Set(QuranStore.installed());
  const countLabel = (): string => {
    const n = visible().length;
    if (n === 1) return tr("reader_translations_results_one", "1 result");
    return trArgs("reader_translations_results", "{count} results", { count: n });
  };
  return (
    <Sheet
      open
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
    >
      <SheetContent side="bottom" scroll={false} testID="translation-sheet">
        <View class="flex-1 gap-2 p-4" style={{ minHeight: 420 }}>
          <SheetHeader>
            <SheetTitle>{tr("reader_translations_open", "Translations")}</SheetTitle>
          </SheetHeader>
          <PlatformSearchField
            text={query()}
            placeholder={tr("reader_stacked_search_placeholder", "Search translations")}
            testID="translation-search"
            onChange={(text) => query.set(text)}
          />
          <View class="flex-row items-center justify-between">
            <Text class="text-xs text-muted-foreground">{countLabel()}</Text>
            <If when={props.current !== null}>
              <PlatformButton
                variant="plain"
                title={tr("reader_stacked_off", "Arabic only")}
                testID="translation-none"
                onPress={() => props.onPick(null)}
              />
            </If>
          </View>
          <List
            each={visible()}
            keyExtractor={(entry) => entry.id}
            estimatedItemSize={ROW_HEIGHT}
            class="flex-1"
            testID="translation-list"
            keyboardDismissMode="interactive"
            empty={<Text class="p-4 text-sm text-muted-foreground">{tr("reader_translations_no_matches", "No matches")}</Text>}
          >
            {(entry) => (
              <View
                class="justify-center border-b border-border px-1"
                style={{ height: ROW_HEIGHT }}
                testID={`translation-${entry().id}`}
                role="button"
                onPress={() => props.onPick(entry().id)}
              >
                <View class="flex-row items-center gap-2">
                  <Text class="flex-1 text-base text-foreground">
                    {entry().name}
                  </Text>
                  <If when={entry().id === props.current}>
                    <Text class="text-sm font-semibold text-primary">✓</Text>
                  </If>
                  <If when={installed().has(entry().id)}>
                    <Text class="text-xs text-muted-foreground">{tr("downloads_state_ready", "On device")}</Text>
                  </If>
                </View>
                <Text class="text-xs text-muted-foreground">
                  {subtitle(entry())}
                </Text>
              </View>
            )}
          </List>
        </View>
      </SheetContent>
    </Sheet>
  );
}
