import type { JSX } from "nsh";
import { computed, List, Text, View } from "nsh";
import { EqRoutes } from "eq-native";
import { Pressable } from "shadcn-nsh/pressable";

import { activeTabHidesBar, isDesktopLayout } from "../../shell/router";
import { tr } from "../../stores/app";
import { tabBarBottomInset } from "../../ui";
import { openPath } from "../browse/data";
import { snippetKindCopy, snippetList, type Snippet } from "./snippets";

const ROW_HEIGHT = 72;

function SnippetRow(props: { snippet: () => Snippet }): JSX.Element {
  const kind = computed(() => {
    const copy = snippetKindCopy(props.snippet().kind);
    return tr(copy.key, copy.fallback);
  });
  return (
    <Pressable
      class="justify-center rounded-lg border border-border bg-card px-4"
      style={{ height: ROW_HEIGHT }}
      accessibilityLabel={props.snippet().title}
      testID={`azkar-row-${props.snippet().slug}`}
      onPress={() => openPath(EqRoutes.snippetPath(props.snippet().slug))}
    >
      <View class="gap-0.5">
        <Text class="text-xs uppercase text-muted-foreground line-clamp-1">{kind()}</Text>
        <Text class="text-sm font-medium text-foreground line-clamp-1">{props.snippet().title}</Text>
        <Text class="text-xs text-muted-foreground line-clamp-1">{props.snippet().description}</Text>
      </View>
    </Pressable>
  );
}

export function AzkarIndex(): JSX.Element {
  const snippets = computed(() => snippetList());
  return (
    <List
      each={snippets()}
      keyExtractor={(snippet) => snippet.slug}
      class="flex-1 bg-background"
      contentClass="gap-2 px-4 pt-3"
      footer={<View style={{ height: tabBarBottomInset(activeTabHidesBar(), isDesktopLayout()) }} />}
      testID="azkar-list"
    >
      {(snippet) => <SnippetRow snippet={snippet} />}
    </List>
  );
}
