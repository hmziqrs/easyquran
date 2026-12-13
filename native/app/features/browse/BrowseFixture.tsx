import { mount, Text, View } from "nsh";

import { stackDepth } from "../../shell/router";
import { BrowseIndex } from "./BrowseIndex";

mount(() => (
  <View class="flex-1 bg-background">
    <Text testID="stack-depth">{`depth:${stackDepth()}`}</Text>
    <BrowseIndex />
  </View>
));
