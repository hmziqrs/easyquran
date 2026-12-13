import { registerScreen, type ScreenContext } from "../../shell/screenRegistry";
import { tr } from "../../stores/app";
import { HistoryScreen } from "../history/HistoryScreen";
import { NotesScreen } from "../notes/NotesScreen";
import { BOOKMARKS_PATH, BookmarksScreen, HISTORY_PATH, NOTES_PATH } from "./BookmarksScreen";

export { BOOKMARKS_PATH, HISTORY_PATH, NOTES_PATH } from "./BookmarksScreen";

function at(path: string): (ctx: ScreenContext) => boolean {
  return (ctx) => ctx.path === path;
}

export function registerLibraryScreens(): () => void {
  const undo = [
    registerScreen({ id: "library-bookmarks", match: at(BOOKMARKS_PATH), title: () => tr("reader_bookmarks_title", "Bookmarks"), render: () => <BookmarksScreen /> }),
    registerScreen({ id: "library-notes", match: at(NOTES_PATH), title: () => tr("reader_widget_notes_title", "Notes"), render: () => <NotesScreen /> }),
    registerScreen({ id: "library-history", match: at(HISTORY_PATH), title: () => tr("reader_threads_history", "History"), render: () => <HistoryScreen /> }),
  ];
  return () => {
    for (const drop of undo) drop();
  };
}
