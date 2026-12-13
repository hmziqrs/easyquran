import type { JSX } from "nsh";
import { signal } from "nsh";
import { Button } from "shadcn-nsh/button";

import { replaceRoute } from "../../shell/router";
import { getAuth, tr } from "../../stores/app";
import { StatusLine } from "../settings/kit";
import { AuthField, AuthInput, AuthPage } from "./kit";
import { appealStatementRule, appealTokenFromInput, APPEAL_STATEMENT_MAX } from "./rules";
import { AUTH_ROUTES } from "./session";

export function appealTokenFromPath(path: string): string | null {
  const prefix = `${AUTH_ROUTES.appeal}/`;
  if (!path.startsWith(prefix)) return null;
  return appealTokenFromInput(path.slice(prefix.length));
}

function AppealEntry(): JSX.Element {
  const entry = signal("");
  const invalid = signal(false);
  const submit = () => {
    const token = appealTokenFromInput(entry());
    if (token === null) {
      invalid.set(true);
      return;
    }
    invalid.set(false);
    replaceRoute(`${AUTH_ROUTES.appeal}/${token}`);
  };
  return (
    <AuthPage title={tr("appeal_page_title", "Appeal a moderation decision")} subtitle={tr("appeal_intro", "")} testID="auth-appeal-entry">
      <AuthField
        label={tr("appeal_entry_label", "Appeal link or code")}
        hint={tr("appeal_entry_help", "Paste the full link from the notice email.")}
        error={invalid() ? tr("appeal_invalid_link", "That does not look like an appeal link.") : null}
      >
        <AuthInput
          value={entry()}
          keyboardType="url"
          accessibilityLabel={tr("appeal_entry_label", "Appeal link or code")}
          testID="appeal-entry"
          onChange={(event) => entry.set(event.value)}
          onSubmit={submit}
        />
      </AuthField>
      <Button testID="appeal-entry-submit" onPress={submit}>
        {tr("appeal_entry_submit", "Continue")}
      </Button>
    </AuthPage>
  );
}

type AppealPhase = "editing" | "sending" | "received" | "failed";

function AppealForm(props: { token: string }): JSX.Element {
  const statement = signal("");
  const invalid = signal<string | null>(null);
  const phase = signal<AppealPhase>("editing");
  const submit = async () => {
    const problem = appealStatementRule(statement());
    invalid.set(problem ?? null);
    if (problem !== undefined) return;
    phase.set("sending");
    try {
      await getAuth().request("POST", "/appeal/v1/submit", { token: props.token, statement: statement().trim() });
      statement.set("");
      phase.set("received");
    } catch {
      phase.set("failed");
    }
  };
  return (
    <AuthPage title={tr("appeal_page_title", "Appeal a moderation decision")} subtitle={tr("appeal_intro", "")} testID="auth-appeal">
      <If
        when={phase() === "received"}
        else={
          <AuthField
            label={tr("appeal_statement_label", "Your statement")}
            hint={tr("appeal_statement_help", "Up to 2000 characters.")}
            error={invalid()}
          >
            <AuthInput
              value={statement()}
              multiline
              grow={8}
              maxLength={APPEAL_STATEMENT_MAX * 2}
              autoCapitalize="sentences"
              autoCorrect
              accessibilityLabel={tr("appeal_statement_label", "Your statement")}
              testID="appeal-statement"
              onChange={(event) => statement.set(event.value)}
            />
          </AuthField>
        }
      >
        <StatusLine text={tr("appeal_received", "Your appeal was received.")} tone="success" testID="appeal-received" />
      </If>
      <StatusLine
        text={phase() === "failed" ? tr("appeal_error", "We could not send your appeal. Try again shortly.") : null}
        tone="error"
        testID="appeal-error"
      />
      <If when={phase() !== "received"}>
        <Button disabled={phase() === "sending"} testID="appeal-submit" onPress={() => void submit()}>
          {phase() === "sending" ? tr("appeal_sending", "Sending…") : tr("appeal_submit", "Send appeal")}
        </Button>
      </If>
    </AuthPage>
  );
}

export function AppealScreen(props: { path: string }): JSX.Element {
  const token = appealTokenFromPath(props.path);
  if (token === null) return <AppealEntry />;
  return <AppealForm token={token} />;
}
