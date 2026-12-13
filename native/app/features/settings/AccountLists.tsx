import type { JSX } from "nsh";
import { List, resource, Text, View } from "nsh";

import { getAuth, tr } from "../../stores/app";
import { ActionButton, Intro, StatusLine } from "./kit";
import { asList, flag, str, type Json } from "./shape";
import { trArgs } from "./text";

interface Entry {
  id: string;
  title: string;
  detail: string | null;
  current: boolean;
}

function lastSeen(value: string | null): string | null {
  if (value === null) return null;
  return trArgs("account_session_last_seen", "Last seen {date}", { date: value.slice(0, 10) });
}

function sessionEntry(item: Json, index: number): Entry {
  return {
    id: str(item, "id") ?? String(index),
    title: str(item, "device") ?? tr("account_device_unknown", "Unknown device"),
    detail: lastSeen(str(item, "lastSeen")),
    current: flag(item, "isCurrent"),
  };
}

function deviceEntry(item: Json, index: number): Entry {
  const kind = [str(item, "platform"), str(item, "client"), str(item, "appVersion")].filter((part) => part !== null);
  const seen = lastSeen(str(item, "lastSeenAt"));
  const detail = [kind.join(" · "), seen].filter((part) => part !== null && part !== "").join(" — ");
  return {
    id: str(item, "id") ?? String(index),
    title: str(item, "displayName") ?? tr("account_device_unknown", "Unknown device"),
    detail: detail === "" ? null : detail,
    current: flag(item, "isCurrent"),
  };
}

function EntryRow(props: { entry: Entry; currentLabel: string }): JSX.Element {
  return (
    <View class="mx-4 h-16 justify-center gap-0.5 border-b border-border">
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 text-base text-foreground">
          {props.entry.title}
        </Text>
        <If when={props.entry.current}>
          <Text class="text-xs font-semibold text-primary">{props.currentLabel}</Text>
        </If>
      </View>
      <If when={props.entry.detail}>
        <Text class="text-xs text-muted-foreground">
          {props.entry.detail}
        </Text>
      </If>
    </View>
  );
}

function AccountList(props: {
  testID: string;
  intro: string;
  currentLabel: string;
  load: () => Promise<Entry[]>;
}): JSX.Element {
  const data = resource(() => props.load());
  const failed = () => data.state() === "errored";
  return (
    <List
      class="flex-1 bg-background"
      testID={props.testID}
      each={data() ?? []}
      keyExtractor={(entry) => entry.id}
      header={
        <View class="gap-3 px-4 pb-2 pt-4">
          <Intro text={props.intro} />
          <StatusLine text={failed() ? tr("account_generic_error", "Something went wrong. Please try again.") : null} tone="error" />
          <If when={failed()}>
            <ActionButton title={tr("account_retry", "Retry")} variant="outline" onPress={() => data.refetch()} />
          </If>
        </View>
      }
      empty={
        <View class="px-4 py-6">
          <Intro text={data.loading() ? tr("account_devices_loading", "Loading devices…") : tr("account_sessions_empty", "No sessions found.")} />
        </View>
      }
    >
      {(entry) => <EntryRow entry={entry()} currentLabel={props.currentLabel} />}
    </List>
  );
}

export function SessionsScreen(): JSX.Element {
  return (
    <AccountList
      testID="settings-sessions"
      intro={tr("account_signed_in_body", "Manage your profile, sessions, and security.")}
      currentLabel={tr("account_session_this", "This session")}
      load={async () => asList(await getAuth().sessions()).map(sessionEntry)}
    />
  );
}

export function DevicesScreen(): JSX.Element {
  return (
    <AccountList
      testID="settings-devices"
      intro={tr("account_devices_description", "Where you're signed in.")}
      currentLabel={tr("account_device_this", "This device")}
      load={async () => asList(await getAuth().devices()).map(deviceEntry)}
    />
  );
}
