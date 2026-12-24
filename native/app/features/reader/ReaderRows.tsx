import { Text, View } from "nsh";
import { ArabicAyah, NativeActionMenu, NativeIconButton, plainSegments, type ActionMenuItem } from "../../ui";
import { tr } from "../../stores/app";
import { surahInfo, trArgs } from "./data";
import {
  flowSegments,
  transliterationLine,
  verseSegments,
  type FlowRow,
  type HeaderRow,
  type LaneData,
  type ReaderRow,
  type VerseData,
  type VerseRow,
} from "./model";

export interface VerseAction {
  title: string;
  destructive?: boolean;
  run: () => void;
}

export interface RowContext {
  tajweed: () => boolean;
  words: () => boolean;
  arabicSize: () => number;
  laneSize: () => number;
  arabicFont: () => string | undefined;
  laneFont: (rtl: boolean) => string | undefined;
  playing: () => string | null;
  audio: () => boolean;
  play: (verse: VerseData) => void;
  actions: (verse: VerseData, lanes: readonly LaneData[]) => VerseAction[];
}

export const READING_COLUMN = { maxWidth: 740, alignSelf: "center", width: "100%" } as const;

function menuItems(actions: readonly VerseAction[]): ActionMenuItem[] {
  return actions.map((action) => ({ title: action.title, destructive: action.destructive }));
}

function VerseActions(props: { verse: VerseData; lanes: readonly LaneData[]; ctx: RowContext }) {
  const actions = (): VerseAction[] => props.ctx.actions(props.verse, props.lanes);
  return (
    <View class="flex-row items-center gap-0.5 opacity-80">
      <If when={props.ctx.audio()}>
        <NativeIconButton
          variant="ghost"
          size="sm"
          symbol={props.ctx.playing() === props.verse.key ? "speaker.wave.2.fill" : "play.fill"}
          label={tr("audio_play_from_here", "Play from here")}
          testID={`play-${props.verse.key}`}
          onPress={() => props.ctx.play(props.verse)}
        />
      </If>
      <NativeActionMenu
        variant="ghost"
        symbol="ellipsis"
        label={tr("native_menu_more", "More")}
        title={props.verse.key}
        items={menuItems(actions())}
        testID={`menu-${props.verse.key}`}
        onSelect={(choice) => actions()[choice.index]?.run()}
      />
    </View>
  );
}

function AyahBadge(props: { label: string }) {
  return (
    <View class="rounded-full bg-muted px-3 py-1">
      <Text class="text-xs font-medium text-muted-foreground">{props.label}</Text>
    </View>
  );
}

function HeaderView(props: { row: HeaderRow; ctx: RowContext }) {
  const info = (): ReturnType<typeof surahInfo> => surahInfo(props.row.surah);
  return (
    <View class="items-center gap-1.5 px-5 pb-6 pt-10" style={READING_COLUMN} testID={`surah-header-${props.row.surah}`}>
      <Text class="text-3xl text-foreground" style={{ writingDirection: "rtl" }}>
        {info()?.arabic ?? ""}
      </Text>
      <Text class="text-lg font-semibold tracking-wide text-foreground">{info()?.transliteration ?? ""}</Text>
      <Text class="text-xs uppercase tracking-widest text-muted-foreground">
        {trArgs("reader_index_ayah_count", "{count} ayahs", { count: info()?.ayahCount ?? 0 })}
      </Text>
      <If when={props.row.opener}>
        {(opener) => (
          <ArabicAyah
            class="pt-5"
            segments={plainSegments(opener())}
            size={28}
            font={props.ctx.arabicFont()}
            label={opener()}
          />
        )}
      </If>
    </View>
  );
}

function LaneView(props: { lane: LaneData; size: number; family: string | undefined }) {
  return (
    <View class="gap-1.5">
      <Text class="text-xs font-medium uppercase tracking-wide text-muted-foreground">
        {props.lane.name}
      </Text>
      <Text
        class="text-foreground"
        style={{
          fontSize: props.size,
          lineHeight: props.size * 1.65,
          fontFamily: props.family,
          writingDirection: props.lane.rtl ? "rtl" : "ltr",
        }}
      >
        {props.lane.text === "" ? tr("reader_translation_empty_verse", "—") : props.lane.text}
      </Text>
    </View>
  );
}

function VerseView(props: { row: VerseRow; ctx: RowContext }) {
  return (
    <View
      class={`gap-4 border-b border-border px-5 py-5 ${props.ctx.playing() === props.row.key ? "bg-accent" : ""}`}
      style={READING_COLUMN}
      testID={`verse-${props.row.key}`}
    >
      <View class="flex-row items-center justify-between">
        <AyahBadge label={props.row.key} />
        <VerseActions verse={props.row.verse} lanes={props.row.lanes} ctx={props.ctx} />
      </View>
      <ArabicAyah
        segments={verseSegments(props.row.verse, props.ctx.tajweed())}
        number={props.row.verse.ayah}
        size={props.ctx.arabicSize()}
        font={props.ctx.arabicFont()}
        script={props.row.verse.script}
        label={props.row.key}
        testID={`ayah-${props.row.key}`}
      />
      <If when={props.ctx.words()}>
        <Text class="text-sm italic leading-relaxed text-muted-foreground" testID={`translit-${props.row.key}`}>
          {transliterationLine(props.row.verse)}
        </Text>
      </If>
      <Each of={props.row.lanes} key={(lane) => lane.sourceId}>
        {(lane) => <LaneView lane={lane()} size={props.ctx.laneSize()} family={props.ctx.laneFont(lane().rtl)} />}
      </Each>
    </View>
  );
}

function FlowView(props: { row: FlowRow; ctx: RowContext }) {
  const first = (): VerseData | undefined => props.row.verses[0];
  return (
    <View class="gap-3 border-b border-border px-5 py-5" style={READING_COLUMN} testID={`flow-${props.row.key}`}>
      <View class="flex-row items-center justify-between">
        <AyahBadge label={trArgs("reader_position_page", "Page {page}", { page: props.row.page, n: props.row.page })} />
        <If when={first()}>{(verse) => <VerseActions verse={verse()} lanes={[]} ctx={props.ctx} />}</If>
      </View>
      <ArabicAyah
        segments={flowSegments(props.row.verses, props.ctx.tajweed())}
        size={props.ctx.arabicSize()}
        font={props.ctx.arabicFont()}
        lineHeight={2.15}
        script={first()?.script}
      />
    </View>
  );
}

export function renderRow(row: ReaderRow, ctx: RowContext) {
  if (row.kind === "header") return <HeaderView row={row} ctx={ctx} />;
  if (row.kind === "verse") return <VerseView row={row} ctx={ctx} />;
  return <FlowView row={row} ctx={ctx} />;
}
