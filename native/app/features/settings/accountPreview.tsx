import { host, mount, View } from "nsh";

import { currentRoute, openRoute } from "../../shell/router";
import { renderScreen } from "../../shell/screenRegistry";
import { applyAppearance } from "../../theme";
import { registerAccountScreens } from "./index";

function startPath(): string {
  const path = host.params?.path;
  if (typeof path === "string" && path.startsWith("/")) return path;
  return "/settings";
}

registerAccountScreens();
applyAppearance();
openRoute(startPath());
mount(() => <View class="flex-1 bg-background">{renderScreen(currentRoute())}</View>);
