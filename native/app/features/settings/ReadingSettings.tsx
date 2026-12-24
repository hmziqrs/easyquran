import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { EqQuran } from "eq-native";

import { tr } from "../../stores/app";
import { ArabicAyah, plainSegments } from "../../ui";
import { ReaderPrefs } from "../reader/prefs";
import { ChoiceRow, Intro, Section, SegmentRow, SettingsPage, SliderRow, SwitchRow } from "./kit";
import { ARABIC_FONTS, ARABIC_SIZE, changePrefs, prefs, TRANSLATION_FONTS, TRANSLATION_SIZE } from "./prefs";
import { FONT_BY_WEB_ID, webFontId } from "./webSettings";

function scripts(): string[] {
  return EqQuran.enabledScripts();
}

function scriptLabel(id: string): string {
  return tr(`settings_reading_script_${id.replaceAll("-", "_")}`, id);
}

function scriptIndex(): number {
  const list = scripts();
  const chosen = prefs().script;
  if (chosen === null) return 0;
  return Math.max(0, list.indexOf(chosen));
}

function fontLabel(id: string): string {
  return tr(`settings_reading_font_${id}`, id);
}

function fontChoices(): string[] {
  const shipped = EqQuran.shippedArabicFonts();
  return ARABIC_FONTS.filter((font) => shipped.includes(webFontId(font) ?? ""));
}

function fontIndex(): number {
  const rendered = EqQuran.renderedArabicFont(webFontId(prefs().arabicFont) ?? "");
  return Math.max(0, fontChoices().indexOf(FONT_BY_WEB_ID[rendered] ?? ""));
}

export function ReadingSettings(): JSX.Element {
  return (
    <SettingsPage testID="settings-reading">
      <Intro text={tr("settings_reading_intro", "Arabic and translation typography.")} />
      <Section title={tr("reader_reading_arabic", "Arabic")}>
        <If when={scripts().length > 1}>
          <ChoiceRow
            title={tr("settings_reading_script", "Arabic script")}
            items={scripts().map(scriptLabel)}
            selected={scriptIndex()}
            testID="reading-script"
            onSelect={(index) => changePrefs({ script: scripts()[index] ?? null })}
          />
        </If>
        <ChoiceRow
          title={tr("settings_reading_arabic_font", "Arabic font")}
          items={fontChoices().map(fontLabel)}
          selected={fontIndex()}
          testID="reading-arabic-font"
          onSelect={(index) => changePrefs({ arabicFont: fontChoices()[index] ?? prefs().arabicFont })}
        />
        <SliderRow
          title={tr("reader_arabic_text_size", "Arabic text size")}
          value={prefs().arabicSize}
          min={ARABIC_SIZE.min}
          max={ARABIC_SIZE.max}
          step={ARABIC_SIZE.step}
          last
          testID="reading-arabic-size"
          onChange={(value) => changePrefs({ arabicSize: value })}
        />
      </Section>
      <Section title={tr("settings_reading_translation_font", "Translation font")} bare>
        <SegmentRow
          label={tr("settings_reading_translation_font", "Translation font")}
          items={TRANSLATION_FONTS.map(fontLabel)}
          selected={Math.max(0, TRANSLATION_FONTS.indexOf(prefs().translationFont))}
          testID="reading-translation-font"
          onChange={(index) => changePrefs({ translationFont: TRANSLATION_FONTS[index] ?? prefs().translationFont })}
        />
      </Section>
      <Section>
        <SliderRow
          title={tr("settings_reading_translation_size", "Translation size")}
          value={prefs().translationSize}
          min={TRANSLATION_SIZE.min}
          max={TRANSLATION_SIZE.max}
          step={TRANSLATION_SIZE.step}
          last
          testID="reading-translation-size"
          onChange={(value) => changePrefs({ translationSize: value })}
        />
      </Section>
      <Section title={tr("settings_reading_preview", "Preview")}>
        <View class="gap-3 px-4 py-4">
          <ArabicAyah
            segments={plainSegments(tr("landing_bismillah", ""))}
            size={prefs().arabicSize}
            font={ReaderPrefs.arabicFont()}
          />
          <Text class="text-foreground" style={{ fontSize: prefs().translationSize, fontFamily: ReaderPrefs.laneFont(false) }}>
            {tr("settings_reading_sample", "Surely, with hardship comes ease.")}
          </Text>
        </View>
      </Section>
      <Section>
        <SwitchRow
          title={tr("settings_reading_resume", "Resume instantly")}
          note={tr("settings_reading_resume_note", "Open straight to your last read verse.")}
          on={prefs().instantResume}
          last
          testID="reading-resume"
          onChange={(on) => changePrefs({ instantResume: on })}
        />
      </Section>
    </SettingsPage>
  );
}
