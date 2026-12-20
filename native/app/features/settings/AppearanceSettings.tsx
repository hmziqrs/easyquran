import type { JSX, ScreenAnimation } from "nsh";
import { View } from "nsh";
import { Pressable } from "shadcn-nsh";
import { Text } from "nsh";

import { I18nStore, tr } from "../../stores/app";
import {
  activeMode,
  activePalette,
  activeThemePreset,
  MODE_PREFERENCES,
  palettes,
  paletteSwatch,
  THEME_PRESETS,
  type PaletteInfo,
  type ThemePresetInfo,
} from "../../theme";
import { ChoiceRow, Intro, Section, SegmentRow, SettingsPage } from "./kit";
import { modeLabel, paletteLabel } from "./SettingsHub";
import {
  PAGE_TRANSITIONS,
  pageTransition,
  prefs,
  setMode,
  setPageTransition,
  setPalette,
  setThemePreset,
  updatePrefs,
} from "./prefs";

const TRANSITION_COPY: Record<ScreenAnimation, { key: string; fallback: string }> = {
  fade: { key: "settings_transition_fade", fallback: "Fade" },
  slide: { key: "settings_transition_slide", fallback: "Slide" },
  default: { key: "settings_transition_system", fallback: "System" },
  none: { key: "settings_transition_none", fallback: "None" },
  shared: { key: "settings_transition_shared", fallback: "Shared" },
};

function transitionLabel(animation: ScreenAnimation): string {
  const copy = TRANSITION_COPY[animation];
  return tr(copy.key, copy.fallback);
}

function ThemePresetRow(props: { preset: ThemePresetInfo; last: boolean }): JSX.Element {
  const selected = () => activeThemePreset() === props.preset.id;
  return (
    <Pressable
      role="radio"
      accessibilityState={{ selected: selected() }}
      accessibilityLabel={props.preset.label}
      testID={`theme-preset-${props.preset.id}`}
      onPress={() => setThemePreset(props.preset.id)}
    >
      <View class={props.last ? "min-h-14 flex-row items-center gap-3 px-4 py-3" : "min-h-14 flex-row items-center gap-3 border-b border-border px-4 py-3"}>
        <View class="flex-1 gap-0.5">
          <Text class="text-base text-foreground">{props.preset.label}</Text>
          <Text class="text-xs text-muted-foreground">{props.preset.note}</Text>
        </View>
        <If when={selected()}>
          <Text class="text-base font-semibold text-primary">✓</Text>
        </If>
      </View>
    </Pressable>
  );
}

function PaletteRow(props: { palette: PaletteInfo; last: boolean }): JSX.Element {
  const selected = () => activePalette() === props.palette.id;
  return (
    <Pressable
      role="radio"
      accessibilityState={{ selected: selected() }}
      accessibilityLabel={paletteLabel(props.palette.id)}
      testID={`palette-${props.palette.id}`}
      onPress={() => setPalette(props.palette.id)}
    >
      <View class={props.last ? "min-h-14 flex-row items-center gap-3 px-4 py-3" : "min-h-14 flex-row items-center gap-3 border-b border-border px-4 py-3"}>
        <View class="h-7 w-7 rounded-full border border-border" style={{ backgroundColor: paletteSwatch(props.palette.id) }} />
        <View class="flex-1 gap-0.5">
          <Text class="text-base text-foreground">{paletteLabel(props.palette.id)}</Text>
          <Text class="text-xs text-muted-foreground">
            {tr(`settings_palette_${props.palette.id}_note`, "")}
          </Text>
        </View>
        <If when={selected()}>
          <Text class="text-base font-semibold text-primary">✓</Text>
        </If>
      </View>
    </Pressable>
  );
}

function localeItems(): string[] {
  return [tr("theme_system", "System"), ...I18nStore.locales().map((info) => info.endonym)];
}

function localeIndex(): number {
  const chosen = prefs().locale;
  if (chosen === null) return 0;
  const at = I18nStore.locales().findIndex((info) => info.code === chosen);
  return at + 1;
}

function selectLocale(index: number): void {
  const info = I18nStore.locales()[index - 1];
  const code = info?.code ?? null;
  updatePrefs({ locale: code });
  I18nStore.setLocale(code);
}

export function AppearanceSettings(): JSX.Element {
  const allPalettes = palettes();
  return (
    <SettingsPage testID="settings-appearance">
      <Intro text={tr("settings_appearance_intro", "Language, theme style, palette and light or dark appearance.")} />
      <Section title="Theme Style">
        <Each of={THEME_PRESETS}>
          {(preset, index) => <ThemePresetRow preset={preset()} last={index() === THEME_PRESETS.length - 1} />}
        </Each>
      </Section>
      <Section title={tr("settings_palette", "Palette")}>
        <Each of={allPalettes}>
          {(palette, index) => <PaletteRow palette={palette()} last={index() === allPalettes.length - 1} />}
        </Each>
      </Section>
      <Section title={tr("reader_mode", "Mode")} bare>
        <SegmentRow
          label={tr("reader_mode", "Mode")}
          items={MODE_PREFERENCES.map(modeLabel)}
          selected={MODE_PREFERENCES.indexOf(activeMode())}
          testID="appearance-mode"
          onChange={(index) => {
            const mode = MODE_PREFERENCES[index];
            if (mode !== undefined) setMode(mode);
          }}
        />
      </Section>
      <Section
        title={tr("settings_page_transition", "Page Transition")}
        note={tr("settings_page_transition_note", "How pages enter and leave. The sidebar and tab bar always stay put.")}
        bare
      >
        <SegmentRow
          label={tr("settings_page_transition", "Page Transition")}
          items={PAGE_TRANSITIONS.map(transitionLabel)}
          selected={PAGE_TRANSITIONS.indexOf(pageTransition())}
          testID="appearance-transition"
          onChange={(index) => {
            const animation = PAGE_TRANSITIONS[index];
            if (animation !== undefined) setPageTransition(animation);
          }}
        />
      </Section>
      <Section>
        <ChoiceRow
          title={tr("settings_language", "Language")}
          items={localeItems()}
          selected={localeIndex()}
          last
          testID="appearance-language"
          onSelect={selectLocale}
        />
      </Section>
    </SettingsPage>
  );
}
