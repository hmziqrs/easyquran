import { mount, signal, View } from "nsh";
import { EqRoutes } from "eq-native";
import { PlatformButton } from "../../ui";
import { renderScreen } from "../../shell/screenRegistry";
import { bootstrap, BootStore } from "../../stores/app";
import { applyAppearance } from "../../theme";
import { AudioDock } from "../audio";
import { registerReaderScreens } from "./index";

const FIRST_SURAH = EqRoutes.surahPath(1) ?? "/al-fatihah";
const path = signal(FIRST_SURAH);

function Harness() {
  void bootstrap();
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row gap-2 p-2">
        <PlatformButton title="reader" testID="go-reader" onPress={() => path.set(FIRST_SURAH)} />
        <PlatformButton title="downloads" testID="go-downloads" onPress={() => path.set("/downloads")} />
      </View>
      <If when={BootStore.phase() === "ready" || BootStore.phase() === "failed"}>
        <View class="flex-1">{renderScreen(path())}</View>
      </If>
      <AudioDock />
    </View>
  );
}

applyAppearance();
registerReaderScreens();
mount(() => <Harness />);
