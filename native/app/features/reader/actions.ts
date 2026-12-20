import { Clipboard } from "nsh";
import { AlertDialog, type AlertDialogAction } from "nsh/base";
import { EqShare } from "eq-native";
import { Share } from "nsh-share";
import { getSync, PlatformStore, SyncStore, tr } from "../../stores/app";
import { describeError } from "./data";
import { plainText, type LaneData, type VerseData } from "./model";

const share = new Share();

function verseLink(verse: VerseData, sourceId: string | null): string {
  return EqShare.verseLink(verse.surah, verse.ayah, sourceId);
}

function shareBody(verse: VerseData, lanes: readonly LaneData[]): string {
  const parts = [EqShare.plain(plainText(verse))];
  for (const lane of lanes) {
    if (lane.text !== "") parts.push(EqShare.plain(lane.text));
  }
  return parts.join("\n\n");
}

export async function toggleBookmark(verse: VerseData, sourceId: string | null): Promise<string> {
  if (!SyncStore.ready()) return tr("reader_share_unavailable", "Not available yet.");
  try {
    const sync = getSync();
    await sync.toggleBookmark(verse.surah, verse.ayah, sourceId);
    const on = await sync.isBookmarked(verse.surah, verse.ayah);
    if (on) return tr("native_reader_bookmarked", "Bookmarked");
    return tr("native_reader_bookmark_removed", "Bookmark removed");
  } catch (error) {
    PlatformStore.report(error);
    return describeError(error);
  }
}

export async function editNote(verse: VerseData, sourceId: string | null): Promise<string | null> {
  if (!SyncStore.ready()) return tr("reader_share_unavailable", "Not available yet.");
  const sync = getSync();
  const existing = sync.note(verse.surah, verse.ayah) ?? "";
  const actions: AlertDialogAction[] = [{ id: "cancel", label: tr("native_cancel", "Cancel"), role: "cancel" }];
  if (existing !== "") actions.push({ id: "delete", label: tr("native_reader_note_delete", "Delete"), role: "destructive" });
  actions.push({ id: "save", label: tr("native_reader_note_save", "Save"), role: "default" });
  const result = await AlertDialog.show({
    title: `${tr("native_reader_note", "Note")} · ${verse.key}`,
    actions,
    input: { defaultValue: existing, placeholder: tr("native_reader_note_placeholder", "Write a note") },
  });
  if (result.action === "delete") {
    sync.deleteNote(verse.surah, verse.ayah);
    return tr("native_reader_note_deleted", "Note deleted");
  }
  if (result.action !== "save") return null;
  const text = (result.value ?? "").trim();
  if (text === "") {
    sync.deleteNote(verse.surah, verse.ayah);
    return tr("native_reader_note_deleted", "Note deleted");
  }
  sync.setNote(verse.surah, verse.ayah, text, sourceId);
  return tr("native_reader_note_saved", "Note saved");
}

export async function copyVerse(verse: VerseData, lanes: readonly LaneData[], sourceId: string | null): Promise<string> {
  const text = EqShare.verseShareText(shareBody(verse, lanes), verse.surah, verse.ayah, verseLink(verse, sourceId));
  await Clipboard.writeText(text);
  return tr("reader_copied", "Copied");
}

export async function shareVerseText(verse: VerseData, lanes: readonly LaneData[], sourceId: string | null): Promise<string | null> {
  const link = verseLink(verse, sourceId);
  try {
    await share.share({
      title: EqShare.verseRef(verse.surah, verse.ayah),
      text: EqShare.verseShareText(shareBody(verse, lanes), verse.surah, verse.ayah, link),
    });
    return null;
  } catch (error) {
    PlatformStore.breadcrumb(`share text failed: ${describeError(error)}`);
    return copyVerse(verse, lanes, sourceId);
  }
}

export async function shareVerseCard(verse: VerseData, lanes: readonly LaneData[], sourceId: string | null): Promise<string | null> {
  try {
    const reference = EqShare.verseRef(verse.surah, verse.ayah);
    const cardVerses = [{ text: plainText(verse), reference }];
    const lane = lanes.find((entry) => entry.text !== "");
    if (lane !== undefined) cardVerses.push({ text: EqShare.plain(lane.text), reference: lane.name });
    const bytes = await EqShare.verseCard({
      verses: cardVerses,
      includeReference: true,
      link: verseLink(verse, sourceId),
      brand: tr("reader_share_card_brand", "EasyQuran"),
      footer: tr("reader_share_card_footer", "easyquran.fyi"),
      script: verse.script,
    });
    const path = await EqShare.saveCard(bytes, `easyquran-${verse.surah}-${verse.ayah}.png`);
    try {
      await share.share({ title: reference, files: [{ path }] });
      return null;
    } catch (error) {
      PlatformStore.breadcrumb(`share card sheet failed: ${describeError(error)}`);
      return tr("reader_share_image_saved", "Image saved");
    }
  } catch (error) {
    PlatformStore.report(error);
    return tr("reader_share_image_failed", "Couldn't make the image.");
  }
}
