import { List, Text, View } from "nsh";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "shadcn-nsh/sheet";
import { tr } from "../../stores/app";
import { wordsOf, type VerseData, type WordData } from "./model";

const ROW_HEIGHT = 64;

export function WordsSheet(props: { verse: VerseData; onClose: () => void }) {
  const words: WordData[] = wordsOf(props.verse);
  return (
    <Sheet
      open
      onOpenChange={(open) => {
        if (!open) props.onClose();
      }}
    >
      <SheetContent side="bottom" scroll={false} testID="words-sheet">
        <View class="flex-1 gap-2 p-4" style={{ minHeight: 360 }}>
          <SheetHeader>
            <SheetTitle>{tr("reader_word_transliteration", "Word by word")}</SheetTitle>
            <SheetDescription>{props.verse.key}</SheetDescription>
          </SheetHeader>
          <List each={words} estimatedItemSize={ROW_HEIGHT} class="flex-1" testID="words-list">
            {(word) => (
              <View class="flex-row items-center gap-3 border-b border-border" style={{ height: ROW_HEIGHT }}>
                <Text class="w-28 text-right text-2xl text-foreground" style={{ writingDirection: "rtl" }}>
                  {word().text}
                </Text>
                <View class="flex-1">
                  <Text class="text-sm font-semibold text-foreground">
                    {word().transliteration ?? ""}
                  </Text>
                  <Text class="text-xs text-muted-foreground">
                    {word().meaning ?? ""}
                  </Text>
                </View>
              </View>
            )}
          </List>
          <Text class="text-xs text-muted-foreground">{tr("reader_word_attribution", "Word data: CC0")}</Text>
        </View>
      </SheetContent>
    </Sheet>
  );
}
