import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { EqQuran } from "eq-native";

import { tr } from "../../stores/app";
import { ChoiceRow, Intro, Section, SegmentRow, SettingsPage, SliderRow, SwitchRow } from "./kit";
import { ARABIC_FONTS, ARABIC_SIZE, prefs, TRANSLATION_FONTS, TRANSLATION_SIZE, updatePrefs } from "./prefs";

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
            onSelect={(index) => updatePrefs({ script: scripts()[index] ?? null })}
          />
        </If>
        <ChoiceRow
          title={tr("settings_reading_arabic_font", "Arabic font")}
          items={ARABIC_FONTS.map(fontLabel)}
          selected={Math.max(0, ARABIC_FONTS.indexOf(prefs().arabicFont))}
          testID="reading-arabic-font"
          onSelect={(index) => updatePrefs({ arabicFont: ARABIC_FONTS[index] ?? prefs().arabicFont })}
        />
        <SliderRow
          title={tr("reader_arabic_text_size", "Arabic text size")}
          value={prefs().arabicSize}
          min={ARABIC_SIZE.min}
          max={ARABIC_SIZE.max}
          step={ARABIC_SIZE.step}
          testID="reading-arabic-size"
          onChange={(value) => updatePrefs({ arabicSize: value })}
        />
      </Section>
      <Section title={tr("settings_reading_translation_font", "Translation font")}>
        <SegmentRow
          label={tr("settings_reading_translation_font", "Translation font")}
          items={TRANSLATION_FONTS.map(fontLabel)}
          selected={Math.max(0, TRANSLATION_FONTS.indexOf(prefs().translationFont))}
          testID="reading-translation-font"
          onChange={(index) => updatePrefs({ translationFont: TRANSLATION_FONTS[index] ?? prefs().translationFont })}
        />
        <SliderRow
          title={tr("settings_reading_translation_size", "Translation size")}
          value={prefs().translationSize}
          min={TRANSLATION_SIZE.min}
          max={TRANSLATION_SIZE.max}
          step={TRANSLATION_SIZE.step}
          testID="reading-translation-size"
          onChange={(value) => updatePrefs({ translationSize: value })}
        />
      </Section>
      <Section title={tr("settings_reading_preview", "Preview")}>
        <View class="gap-2 px-4 py-4">
          <Text class="text-right text-foreground" style={{ fontSize: prefs().arabicSize }}>
            {tr("landing_bismillah", "")}
          </Text>
          <Text class="text-foreground" style={{ fontSize: prefs().translationSize }}>
            {tr("settings_reading_sample", "Surely, with hardship comes ease.")}
          </Text>
        </View>
      </Section>
      <Section>
        <SwitchRow
          title={tr("settings_reading_resume", "Resume instantly")}
          note={tr("settings_reading_resume_note", "Open straight to your last read verse.")}
          on={prefs().instantResume}
          testID="reading-resume"
          onChange={(on) => updatePrefs({ instantResume: on })}
        />
      </Section>
    </SettingsPage>
  );
}
