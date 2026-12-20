import type { IconSource } from "shadcn-nsh";
import { svgMarkup } from "supernsh-icons/markup";
import { lucideMic, lucideShare2 } from "supernsh-icons-lucide";
import { phArrowRight, phBook, phBookOpen, phBookOpenFill, phBookOpenText, phBookmarkSimple, phBookmarkSimpleFill, phCalendarBlank, phCaretDown, phCaretLeft, phCaretRight, phCaretUp, phCheck, phClockCounterClockwise, phCopy, phDotsThreeVertical, phDownloadSimple, phFastForwardFill, phFiles, phFolder, phFunnelSimple, phGauge, phGearSix, phGearSixFill, phHeart, phHouse, phHouseFill, phInfo, phList, phMagnifyingGlass, phMinus, phPauseFill, phPencilSimple, phPlay, phPlayFill, phPlus, phRepeat, phRewindFill, phSidebarSimple, phSkipBackFill, phSkipForwardFill, phSparkle, phSpeakerHighFill, phStopCircle, phTarget, phTextAlignJustify, phTrash, phX } from "supernsh-icons-ph";

const GLYPHS = {
  book: phBookOpen,
  "book-fill": phBookOpenFill,
  "book-closed": phBook,
  "book-text": phBookOpenText,
  bookmark: phBookmarkSimple,
  "bookmark-fill": phBookmarkSimpleFill,
  search: phMagnifyingGlass,
  note: phPencilSimple,
  rows: phList,
  continuous: phTextAlignJustify,
  "arrow-right": phArrowRight,
  dots: phDotsThreeVertical,
  plus: phPlus,
  minus: phMinus,
  check: phCheck,
  x: phX,
  copy: phCopy,
  share: lucideShare2,
  play: phPlay,
  mic: lucideMic,
  house: phHouse,
  "house-fill": phHouseFill,
  gear: phGearSix,
  "gear-fill": phGearSixFill,
  files: phFiles,
  history: phClockCounterClockwise,
  sparkle: phSparkle,
  download: phDownloadSimple,
  "caret-right": phCaretRight,
  "caret-left": phCaretLeft,
  "caret-down": phCaretDown,
  "caret-up": phCaretUp,
  trash: phTrash,
  sidebar: phSidebarSimple,
  repeat: phRepeat,
  target: phTarget,
  gauge: phGauge,
  funnel: phFunnelSimple,
  "fast-forward": phFastForwardFill,
  "skip-forward": phSkipForwardFill,
  rewind: phRewindFill,
  "skip-back": phSkipBackFill,
  "play-fill": phPlayFill,
  "pause-fill": phPauseFill,
  speaker: phSpeakerHighFill,
  stop: phStopCircle,
  heart: phHeart,
  info: phInfo,
  folder: phFolder,
  calendar: phCalendarBlank,
  "text-smaller": {
    viewBox: [0, 0, 24, 24],
    body: `<path fill="currentColor" d="M4 18 9 6l5 12M6 14h6M15 12h6"/>`,
  },
  "text-larger": {
    viewBox: [0, 0, 24, 24],
    body: `<path fill="currentColor" d="M4 18 9 6l5 12M6 14h6M15 12h6M18 9v6"/>`,
  },
};

export type GlyphName = keyof typeof GLYPHS;

const SYMBOL_GLYPHS = new Map<string, GlyphName>([
  ["magnifyingglass", "search"],
  ["xmark", "x"],
  ["checkmark", "check"],
  ["plus", "plus"],
  ["minus", "minus"],
  ["ellipsis", "dots"],
  ["ellipsis.circle", "dots"],
  ["chevron.left", "caret-left"],
  ["chevron.right", "caret-right"],
  ["chevron.down", "caret-down"],
  ["chevron.up", "caret-up"],
  ["house", "house"],
  ["house.fill", "house-fill"],
  ["book", "book"],
  ["book.fill", "book-fill"],
  ["book.closed", "book-closed"],
  ["character.book.closed", "book-text"],
  ["bookmark", "bookmark"],
  ["bookmark.fill", "bookmark-fill"],
  ["gearshape", "gear"],
  ["gearshape.fill", "gear-fill"],
  ["doc.on.doc", "copy"],
  ["square.and.arrow.up", "share"],
  ["trash", "trash"],
  ["folder", "folder"],
  ["calendar", "calendar"],
  ["heart", "heart"],
  ["info.circle", "info"],
  ["sidebar.left", "sidebar"],
  ["arrow.down.circle", "download"],
  ["line.3.horizontal.decrease.circle", "funnel"],
  ["textformat.size.smaller", "text-smaller"],
  ["textformat.size.larger", "text-larger"],
  ["mic", "mic"],
  ["stop.circle", "stop"],
  ["play.fill", "play-fill"],
  ["pause.fill", "pause-fill"],
  ["speaker.wave.2.fill", "speaker"],
  ["forward.fill", "fast-forward"],
  ["forward.end.fill", "skip-forward"],
  ["backward.fill", "rewind"],
  ["backward.end.fill", "skip-back"],
  ["repeat", "repeat"],
  ["target", "target"],
  ["speedometer", "gauge"],
]);

const FALLBACK_GLYPH: GlyphName = "dots";

const uris = new Map<GlyphName, string>();

export function glyphSvg(name: GlyphName): string {
  return svgMarkup(GLYPHS[name]);
}

export function glyph(name: GlyphName): IconSource {
  const cached = uris.get(name);
  if (cached !== undefined) return cached;
  const uri = `data:image/svg+xml,${encodeURIComponent(glyphSvg(name))}`;
  uris.set(name, uri);
  return uri;
}

export function symbolIcon(symbol: string, override?: IconSource | null): IconSource {
  if (override) return override;
  return glyph(SYMBOL_GLYPHS.get(symbol) ?? FALLBACK_GLYPH);
}
