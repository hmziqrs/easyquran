import type { JSX } from "nsh";
import { Text, View } from "nsh";
import { Button } from "shadcn-nsh/button";

import { openRoute } from "../../shell/router";
import { tr } from "../../stores/app";
import { trArgs } from "../settings/text";
import { appealRoute, type BanInfo } from "./session";

export function BannedNotice(props: { ban: BanInfo }): JSX.Element {
  const appeal = () => appealRoute(props.ban.appealPath);
  return (
    <View class="gap-2 rounded-xl border border-destructive p-4" role="alert" testID="auth-banned">
      <Text class="text-base font-semibold text-destructive">{tr("auth_banned_heading", "This account can't sign in")}</Text>
      <Text class="text-sm text-foreground">{tr("auth_banned_body", "This account has been banned.")}</Text>
      <If when={props.ban.reasonCode}>
        {(code) => (
          <Text class="text-xs text-muted-foreground">
            {trArgs("auth_banned_reason_code", "Reason code: {code}", { code: code() })}
          </Text>
        )}
      </If>
      <If when={appeal()}>
        {(route) => (
          <Button variant="outline" testID="auth-banned-appeal" onPress={() => openRoute(route())}>
            {tr("auth_banned_appeal_link", "Appeal this decision")}
          </Button>
        )}
      </If>
    </View>
  );
}
