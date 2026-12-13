import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { applyAppearance } from "./app/theme";
import { registerBrowseScreens } from "./app/features/browse";
import { registerReaderScreens } from "./app/features/reader";
import { registerLibraryScreens } from "./app/features/bookmarks";
import { registerAccountScreens } from "./app/features/settings";
import { Shell } from "./app/shell/Shell";

applyAppearance();
registerBrowseScreens();
registerReaderScreens();
registerLibraryScreens();
registerAccountScreens();

mount(() => <Window id="main">{Shell}</Window>);
