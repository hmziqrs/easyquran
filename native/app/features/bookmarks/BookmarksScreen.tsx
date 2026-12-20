import type { JSX } from "nsh";
import { computed, List, Scroll, signal, Text, View } from "nsh";

import { activeTabHidesBar, isDesktopLayout, openRoute } from "../../shell/router";
import { getSync, tr } from "../../stores/app";
import { Badge, Button, NativeActionMenu, tabBarBottomInset, toast, type ActionMenuChoice, type ActionMenuItem } from "../../ui";
import {
  attempt,
  type Bookmark,
  confirmAction,
  EMPTY_LIBRARY,
  type Folder,
  type Library,
  loader,
  offerUndo,
  parseFolder,
  parseLibrary,
  promptName,
  reference,
  shortDate,
  trf,
  versePath,
} from "./library";
import { SyncStatusBar } from "./SyncStatus";

export const BOOKMARKS_PATH = "/bookmarks";
export const NOTES_PATH = "/bookmarks/notes";
export const HISTORY_PATH = "/bookmarks/history";

const ALL = "";
const ROW_HEIGHT = 64;

type FolderAction = "rename" | "up" | "down" | "delete";

function folderName(library: Library, id: string): string {
  return library.folders.find((folder) => folder.id === id)?.name ?? "";
}

function folderCount(library: Library, id: string): number {
  return library.bookmarks.filter((mark) => mark.folderId === id).length;
}

function deleteQuestion(folder: Folder, count: number): string {
  if (count === 0) return trf("reader_bookmarks_delete_folder_confirm_empty", "Delete “{name}”?", { name: folder.name });
  if (count === 1) return trf("reader_bookmarks_delete_folder_confirm_one", "Delete “{name}” and its bookmark?", { name: folder.name });
  return trf("reader_bookmarks_delete_folder_confirm", "Delete “{name}” and its {count} bookmarks?", { name: folder.name, count });
}

async function createFolder(onCreated: (id: string) => void): Promise<void> {
  const name = await promptName(tr("reader_bookmarks_new_folder", "New folder"), "", tr("reader_bookmarks_create_folder", "Add folder"));
  if (name === null) return;
  await attempt(async () => {
    const folder = parseFolder(await getSync().createFolder(name));
    if (folder.id !== "") onCreated(folder.id);
  });
}

async function renameFolder(folder: Folder): Promise<void> {
  const name = await promptName(tr("reader_bookmarks_rename", "Rename"), folder.name, tr("reader_bookmarks_save", "Save"));
  if (name === null || name === folder.name) return;
  await attempt(() => getSync().renameFolder(folder.id, name));
}

async function moveFolder(library: Library, folder: Folder, step: number): Promise<void> {
  const order = [...library.folders];
  const from = order.findIndex((entry) => entry.id === folder.id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= order.length) return;
  order.splice(from, 1);
  order.splice(to, 0, folder);
  await attempt(async () => {
    for (const [index, entry] of order.entries()) {
      if (entry.position !== index) await getSync().setFolderPosition(entry.id, index);
    }
  });
}

async function deleteFolder(library: Library, folder: Folder, onDeleted: () => void): Promise<void> {
  const sure = await confirmAction(
    deleteQuestion(folder, folderCount(library, folder.id)),
    tr("reader_bookmarks_delete_folder_body", "This deletes it on all your devices. You can undo right after."),
    tr("reader_bookmarks_delete_folder", "Delete folder"),
  );
  if (!sure) return;
  let deleted = false;
  const ok = await attempt(async () => {
    deleted = await getSync().deleteFolder(folder.id);
  });
  if (!ok || !deleted) return;
  onDeleted();
  offerUndo(tr("reader_bookmarks_folder_deleted", "Folder deleted."), () => getSync().undoDeleteFolder());
}

async function removeBookmark(mark: Bookmark): Promise<void> {
  let removed = 0;
  const ok = await attempt(async () => {
    removed = await getSync().removeBookmarks([mark.id]);
  });
  if (!ok || removed === 0) return;
  offerUndo(tr("reader_bookmarks_removed", "Bookmark removed."), () => getSync().undoRemoveBookmarks());
}

async function moveBookmark(mark: Bookmark, folder: Folder): Promise<void> {
  if (mark.folderId === folder.id) return;
  let moved = 0;
  const ok = await attempt(async () => {
    moved = await getSync().moveBookmarks([mark.id], folder.id);
  });
  if (ok && moved > 0) toast(trf("reader_bookmarks_moved_many", "Moved {count} to {folder}.", { count: moved, folder: folder.name }));
}

function folderMenu(library: Library, folder: Folder): { items: ActionMenuItem[]; actions: FolderAction[] } {
  const at = library.folders.findIndex((entry) => entry.id === folder.id);
  const items: ActionMenuItem[] = [{ title: tr("reader_bookmarks_rename", "Rename") }];
  const actions: FolderAction[] = ["rename"];
  if (at > 0) {
    items.push({ title: trf("reader_bookmarks_move_up", "Move {name} up", { name: folder.name }) });
    actions.push("up");
  }
  if (at >= 0 && at < library.folders.length - 1) {
    items.push({ title: trf("reader_bookmarks_move_down", "Move {name} down", { name: folder.name }) });
    actions.push("down");
  }
  if (!folder.isDefault) {
    items.push({ title: tr("reader_bookmarks_delete_folder", "Delete folder"), destructive: true });
    actions.push("delete");
  }
  return { items, actions };
}

function rowMenu(library: Library, mark: Bookmark): ActionMenuItem[] {
  return [
    { title: tr("reader_jump", "Jump") },
    {
      title: tr("reader_bookmarks_move_to", "Move to…"),
      children: library.folders.map((folder) => ({ title: folder.name, checked: folder.id === mark.folderId })),
    },
    { title: tr("reader_bookmarks_remove", "Remove"), destructive: true },
  ];
}

function onRowChoice(library: Library, mark: Bookmark, choice: ActionMenuChoice): void {
  if (choice.index === 0) {
    openRoute(versePath(mark.surah, mark.ayah, mark.sourceId));
    return;
  }
  if (choice.index === 1) {
    const target = library.folders[choice.child ?? -1];
    if (target !== undefined) void moveBookmark(mark, target);
    return;
  }
  if (choice.index === 2) void removeBookmark(mark);
}

function FolderChip(props: { label: string; selected: boolean; onPress: () => void; testID: string }): JSX.Element {
  return (
    <Button
      size="sm"
      variant={props.selected ? "secondary" : "outline"}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
      testID={props.testID}
    >
      {props.label}
    </Button>
  );
}

function subtitle(library: Library, mark: Bookmark, showFolder: boolean): string {
  const date = shortDate(mark.createdAt);
  if (!showFolder) return date;
  const name = folderName(library, mark.folderId);
  if (date === "") return name;
  return `${name} · ${date}`;
}

function BookmarkRow(props: { mark: () => Bookmark; library: () => Library; showFolder: () => boolean }): JSX.Element {
  return (
    <View
      class="flex-row items-center gap-3 border-b border-border px-4"
      style={{ height: ROW_HEIGHT }}
      onPress={() => openRoute(versePath(props.mark().surah, props.mark().ayah, props.mark().sourceId))}
      role="button"
    >
      <View class="flex-1 gap-0.5">
        <Text class="text-base font-medium text-foreground line-clamp-1">
          {reference(props.mark().surah, props.mark().ayah)}
        </Text>
        <Text class="text-xs text-muted-foreground line-clamp-1">
          {subtitle(props.library(), props.mark(), props.showFolder())}
        </Text>
      </View>
      <NativeActionMenu
        label={tr("native_menu_more", "More")}
        items={rowMenu(props.library(), props.mark())}
        testID={`bookmark-menu-${props.mark().surah}-${props.mark().ayah}`}
        onSelect={(choice) => onRowChoice(props.library(), props.mark(), choice)}
      />
    </View>
  );
}

function LibraryLinks(): JSX.Element {
  return (
    <View class="flex-row gap-2">
      <Button size="sm" variant="outline" onPress={() => openRoute(NOTES_PATH)} testID="library-notes">
        {tr("reader_widget_notes_title", "Notes")}
      </Button>
      <Button size="sm" variant="outline" onPress={() => openRoute(HISTORY_PATH)} testID="library-history">
        {tr("reader_threads_history", "History")}
      </Button>
    </View>
  );
}

export function BookmarksScreen(): JSX.Element {
  const data = loader(async () => parseLibrary(await getSync().bookmarks()), EMPTY_LIBRARY);
  const filter = signal<string>(ALL);
  const library = (): Library => data.value();
  const selectedFolder = computed((): Folder | null => library().folders.find((folder) => folder.id === filter()) ?? null);
  const visible = computed((): Bookmark[] => {
    const id = filter();
    if (id === ALL || selectedFolder() === null) return library().bookmarks;
    return library().bookmarks.filter((mark) => mark.folderId === id);
  });
  const emptyText = (): string => {
    if (data.loading()) return tr("reader_bookmarks_loading", "Loading your bookmarks…");
    if (selectedFolder() !== null) return tr("reader_bookmarks_folder_empty", "No bookmarks in this folder yet.");
    return tr("reader_bookmarks_empty_page", "Nothing saved yet. Bookmark any verse while reading and it will show up here.");
  };
  const onFolderChoice = (folder: Folder, actions: FolderAction[], choice: ActionMenuChoice): void => {
    const action = actions[choice.index];
    if (action === "rename") void renameFolder(folder);
    if (action === "up") void moveFolder(library(), folder, -1);
    if (action === "down") void moveFolder(library(), folder, 1);
    if (action === "delete") void deleteFolder(library(), folder, () => filter.set(ALL));
  };
  const header = (
    <View class="gap-3 px-4 pb-2 pt-3">
      <View class="flex-row items-center justify-between gap-2">
        <LibraryLinks />
        <Button size="sm" variant="ghost" onPress={() => void createFolder((id) => filter.set(id))} testID="folder-create">
          {tr("reader_bookmarks_create_folder", "Add folder")}
        </Button>
      </View>
      <Scroll horizontal scrollbar={false}>
        <View class="flex-row gap-2">
          <FolderChip label={tr("reader_bookmarks_filter_all", "All folders")} selected={filter() === ALL} onPress={() => filter.set(ALL)} testID="folder-all" />
          <Each of={library().folders} key={(folder) => folder.id}>
            {(folder) => (
              <FolderChip label={folder().name} selected={filter() === folder().id} onPress={() => filter.set(folder().id)} testID={`folder-${folder().id}`} />
            )}
          </Each>
        </View>
      </Scroll>
      <If when={selectedFolder()}>
        {(folder) => {
          const menu = (): { items: ActionMenuItem[]; actions: FolderAction[] } => folderMenu(library(), folder());
          return (
            <View class="flex-row items-center gap-2">
              <Text class="flex-1 text-sm font-semibold text-foreground line-clamp-1">
                {folder().name}
              </Text>
              <If when={folder().isDefault}>
                <Badge>{tr("reader_bookmarks_default_badge", "Default")}</Badge>
              </If>
              <NativeActionMenu
                label={tr("reader_bookmarks_folders_heading", "Folders")}
                items={menu().items}
                testID="folder-menu"
                onSelect={(choice) => onFolderChoice(folder(), menu().actions, choice)}
              />
            </View>
          );
        }}
      </If>
      <SyncStatusBar domain="bookmarks" />
    </View>
  );
  return (
    <View class="flex-1 bg-background" testID="bookmarks-screen">
      <List
        class="flex-1"
        each={visible()}
        keyExtractor={(mark) => mark.id}
        estimatedItemSize={ROW_HEIGHT}
        header={header}
        footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
        empty={<Text class="px-6 py-10 text-center text-sm text-muted-foreground">{emptyText()}</Text>}
        testID="bookmarks-list"
      >
        {(mark) => <BookmarkRow mark={mark} library={library} showFolder={() => filter() === ALL} />}
      </List>
    </View>
  );
}
