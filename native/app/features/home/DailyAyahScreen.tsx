import type { JSX } from "nsh";
import { Scroll, signal, Text, View } from "nsh";
import { EqQuran } from "eq-native";

import { PlatformStore, QuranStore, tr } from "../../stores/app";
import { ArabicAyah, PlatformButton, plainSegments } from "../../ui";
import { trArgs } from "../browse/copy";
import { ayahPath, decodeAyah, openPath, verseLabel } from "../browse/data";
import { loadDailyVerse, type DailyVerse } from "./model";

export function DailyAyahScreen(): JSX.Element {
  const verse = signal<DailyVerse | null>(null);
  const meaning = signal<string | null>(null);
  const failed = signal(false);

  async function load(): Promise<void> {
    try {
      const today = await loadDailyVerse();
      verse.set(today);
      if (today === null) return;
      const translated = decodeAyah(await EqQuran.readAyah(QuranStore.bundled(), today.surah, today.ayah));
      meaning.set(translated?.text ?? null);
    } catch (error) {
      PlatformStore.breadcrumb(`daily ayah unavailable: ${String(error)}`);
      failed.set(true);
    }
  }
  void load();

  return (
    <Scroll class="flex-1 bg-background" contentClass="gap-4 p-4 pb-10" testID="daily-ayah">
      <Text class="text-2xl font-semibold text-foreground">{tr("daily_ayah_heading", "Ayah of the day")}</Text>
      <Text class="text-sm text-muted-foreground">
        {tr("daily_ayah_intro", "The same verse for everyone on this UTC date. It changes at 00:00 UTC.")}
      </Text>
      <If when={failed()}>
        <Text class="text-sm text-destructive">
          {tr("daily_ayah_unavailable", "Today's ayah could not be loaded. Reload the page to try again.")}
        </Text>
      </If>
      <If when={verse()}>
        {(today) => (
          <View class="gap-3 rounded-lg border border-border bg-card p-4">
            <Text class="text-xs text-muted-foreground">{trArgs("daily_ayah_date", "{date} (UTC)", { date: today().date })}</Text>
            <If when={today().text}>
              {(text) => <ArabicAyah segments={plainSegments(text())} number={today().ayah} size={28} />}
            </If>
            <If when={meaning()}>
              {(text) => <Text class="text-base text-foreground">{text()}</Text>}
            </If>
            <Text class="text-sm font-medium text-muted-foreground">{verseLabel(today().surah, today().ayah)}</Text>
            <PlatformButton
              title={tr("daily_ayah_open", "Read in context")}
              testID="daily-ayah-open"
              onPress={() => openPath(ayahPath(today().surah, today().ayah))}
            />
          </View>
        )}
      </If>
    </Scroll>
  );
}
