import type { JSX } from "nsh";
import { computed, effect, Keyboard, List, signal, Text, View } from "nsh";

import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";
import { getSync, SyncStore, tr } from "../../stores/app";
import { Button, Input, NativeActionMenu, PlatformSegmented, tabBarBottomInset, type ActionMenuChoice } from "../../ui";
import { bumpLibrary, libraryVersion, offerUndo, reference, saveFailed, shortDate, trf, versePath } from "../bookmarks/library";

export interface Note {
  key: string;
  surah: number;
  ayah: number;
  text: string;
  updatedAt: number;
  sourceId: string | null;
}

type SortOrder = "verse" | "newest" | "oldest";

const SORTS: readonly SortOrder[] = ["verse", "newest", "oldest"];
const ROW_HEIGHT = 84;

function record(value: unknown): Record<string, unknown> {
  if (typeof value === "object" && value !== null && !Array.isArray(value)) return value as Record<string, unknown>;
  return {};
}

function parseKey(key: string): { surah: number; ayah: number } | null {
  const [surahText, ayahText] = key.split(":");
  const surah = Number(surahText);
  const ayah = Number(ayahText);
  if (!Number.isInteger(surah) || !Number.isInteger(ayah) || surah < 1 || ayah < 1) return null;
  return { surah, ayah };
}

export function parseNotes(envelope: unknown): Note[] {
  const root = record(envelope);
  const notes = record(root.notes);
  const meta = record(root.meta);
  const out: Note[] = [];
  for (const [key, value] of Object.entries(notes)) {
    const at = parseKey(key);
    if (at === null || typeof value !== "string" || value.trim() === "") continue;
    const info = record(meta[key]);
    const updatedAt = typeof info.updatedAt === "number" ? info.updatedAt : 0;
    const sourceId = typeof info.sourceId === "string" ? info.sourceId : null;
    out.push({ key, surah: at.surah, ayah: at.ayah, text: value, updatedAt, sourceId });
  }
  return out;
}

function byVerse(a: Note, b: Note): number {
  return a.surah - b.surah || a.ayah - b.ayah;
}

export function sortNotes(notes: readonly Note[], order: SortOrder): Note[] {
  const out = [...notes];
  if (order === "verse") return out.sort(byVerse);
  if (order === "newest") return out.sort((a, b) => b.updatedAt - a.updatedAt || byVerse(a, b));
  return out.sort((a, b) => a.updatedAt - b.updatedAt || byVerse(a, b));
}

export function matchNote(note: Note, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (needle === "") return true;
  if (note.text.toLowerCase().includes(needle)) return true;
  return reference(note.surah, note.ayah).toLowerCase().includes(needle);
}

function sortLabel(order: SortOrder): string {
  if (order === "verse") return tr("reader_notes_sort_verse", "Verse order");
  if (order === "newest") return tr("reader_notes_sort_newest", "Recently edited");
  return tr("reader_notes_sort_oldest", "Least recently edited");
}

function readNotes(): Note[] {
  libraryVersion();
  try {
    return parseNotes(getSync().notes());
  } catch (error) {
    saveFailed(error);
    return [];
  }
}

function deleteNote(note: Note): void {
  try {
    getSync().deleteNote(note.surah, note.ayah);
  } catch (error) {
    saveFailed(error);
    return;
  } finally {
    bumpLibrary();
  }
  offerUndo(tr("reader_notes_removed", "Note deleted."), async () => {
    getSync().setNote(note.surah, note.ayah, note.text, note.sourceId);
  });
}

function saveNote(note: Note, text: string): boolean {
  const next = text.trim();
  if (next === "") {
    deleteNote(note);
    return true;
  }
  try {
    getSync().setNote(note.surah, note.ayah, next, note.sourceId);
    return true;
  } catch (error) {
    saveFailed(error);
    return false;
  } finally {
    bumpLibrary();
  }
}

function edited(note: Note): string {
  const date = shortDate(note.updatedAt);
  if (date === "") return tr("reader_notes_device", "Notes stay on this device.");
  return trf("reader_notes_edited", "Edited {date}", { date });
}

function NoteEditor(props: { note: Note; onClose: () => void }): JSX.Element {
  const draft = signal(props.note.text);
  const save = (): void => {
    if (saveNote(props.note, draft())) props.onClose();
  };
  const remove = (): void => {
    deleteNote(props.note);
    props.onClose();
  };
  return (
    <View class="gap-2 rounded-lg border border-border bg-card p-3" testID="note-editor">
      <Text class="text-sm font-semibold text-foreground">{reference(props.note.surah, props.note.ayah)}</Text>
      <Input
        multiline
        grow={8}
        autoFocus
        value={draft()}
        placeholder={tr("reader_note_placeholder", "Write a reflection…")}
        onValueChange={(value) => draft.set(value)}
        testID="note-input"
      />
      <View class="flex-row items-center justify-end gap-2">
        <Button size="sm" variant="ghost" onPress={remove} testID="note-delete">
          {tr("reader_notes_delete", "Delete")}
        </Button>
        <Button size="sm" variant="outline" onPress={props.onClose} testID="note-cancel">
          {tr("reader_notes_cancel", "Cancel")}
        </Button>
        <Button size="sm" onPress={save} testID="note-save">
          {tr("reader_notes_save", "Save")}
        </Button>
      </View>
    </View>
  );
}

function NoteRow(props: { note: () => Note; onEdit: (note: Note) => void }): JSX.Element {
  const onChoice = (choice: ActionMenuChoice): void => {
    const note = props.note();
    if (choice.index === 0) props.onEdit(note);
    if (choice.index === 1) openRoute(versePath(note.surah, note.ayah, note.sourceId));
    // why: the delete is synchronous and unmounts this row, so it waits until the menu has closed.
    if (choice.index === 2) setTimeout(() => deleteNote(note), 0);
  };
  return (
    <View class="flex-row items-center gap-3 border-b border-border px-4" style={{ height: ROW_HEIGHT }} role="button" onPress={() => props.onEdit(props.note())}>
      <View class="flex-1 gap-0.5">
        <Text class="text-sm font-medium text-foreground line-clamp-1">{reference(props.note().surah, props.note().ayah)}</Text>
        <Text class="text-sm text-foreground line-clamp-2">{props.note().text}</Text>
        <Text class="text-xs text-muted-foreground line-clamp-1">{edited(props.note())}</Text>
      </View>
      <NativeActionMenu
        label={tr("native_menu_more", "More")}
        items={[
          { title: tr("reader_notes_edit", "Edit") },
          { title: tr("reader_notes_open_verse", "Open verse") },
          { title: tr("reader_notes_delete", "Delete"), destructive: true },
        ]}
        testID={`note-menu-${props.note().key}`}
        onSelect={onChoice}
      />
    </View>
  );
}

export function NotesScreen(): JSX.Element {
  const query = signal("");
  const order = signal<SortOrder>("newest");
  const editing = signal<string | null>(null);
  const notes = computed(readNotes);
  const visible = computed((): Note[] => sortNotes(notes().filter((note) => matchNote(note, query())), order()));
  const editingNote = computed((): Note | null => notes().find((note) => note.key === editing()) ?? null);
  const close = (): void => {
    editing.set(null);
    Keyboard.dismiss();
  };
  effect(() => {
    SyncStore.account();
    editing.set(null);
  });
  const emptyText = (): string => {
    if (notes().length > 0) return tr("reader_notes_empty_search", "No notes match your search.");
    return tr("reader_widget_notes_empty", "No notes yet. Open a verse and write a note — it stays on this device.");
  };
  const header = (
    <View class="gap-3 px-4 pb-2 pt-3">
      <Input
        value={query()}
        placeholder={tr("reader_notes_search_placeholder", "Search your notes")}
        accessibilityLabel={tr("reader_notes_search_label", "Search notes")}
        onValueChange={(value) => query.set(value)}
        returnKeyType="search"
        testID="notes-search"
      />
      <PlatformSegmented
        items={SORTS.map(sortLabel)}
        selected={SORTS.indexOf(order())}
        label={tr("reader_notes_sort_label", "Sort notes")}
        onChange={(index) => order.set(SORTS[index] ?? "newest")}
      />
      <If when={editingNote()}>{(note) => <NoteEditor note={note()} onClose={close} />}</If>
      <Text class="text-xs text-muted-foreground">{tr("reader_notes_device", "Notes stay on this device.")}</Text>
    </View>
  );
  return (
    <View class="flex-1 bg-background" onPress={() => Keyboard.dismiss()}>
      <List
        class="flex-1"
        each={visible()}
        keyExtractor={(note) => note.key}
        estimatedItemSize={ROW_HEIGHT}
        keyboardDismissMode="interactive"
        header={header}
        footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
        empty={<Text class="px-6 py-10 text-center text-sm text-muted-foreground">{emptyText()}</Text>}
        testID="notes-list"
      >
        {(note) => <NoteRow note={note} onEdit={(target) => editing.set(target.key)} />}
      </List>
    </View>
  );
}
