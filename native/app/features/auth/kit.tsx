import type { JSX } from "nsh";
import { signal, split, Text, View } from "nsh";
import { Button } from "shadcn-nsh/button";
import { Input, type InputProps } from "shadcn-nsh/input";

import { openRoute, replaceRoute } from "../../shell/router";
import { tr } from "../../stores/app";
import { SettingsPage, StatusLine } from "../settings/kit";
import { trArgs } from "../settings/text";
import { oauthProviders, passkeysAvailable, providerName, signInHandlers, type OAuthProvider } from "./providers";
import { authErrorMessage } from "./errors";

export interface FieldLike {
  (): {
    state: { value: unknown; meta: { errors: unknown[]; isTouched: boolean } };
  };
}

export function fieldError(field: FieldLike, attempted: boolean): string | null {
  const state = field().state.meta;
  if (!attempted && !state.isTouched) return null;
  const first = state.errors.find((entry) => typeof entry === "string" && entry !== "");
  if (typeof first !== "string") return null;
  return first;
}

export function AuthPage(props: { title: string; subtitle?: string | null; testID?: string; children?: JSX.Element }): JSX.Element {
  return (
    <SettingsPage testID={props.testID}>
      <View class="gap-2 pt-2">
        <Text role="header" class="text-2xl font-semibold text-foreground">
          {props.title}
        </Text>
        <If when={props.subtitle}>
          <Text class="text-sm text-muted-foreground">{props.subtitle}</Text>
        </If>
      </View>
      <View class="gap-4">{props.children}</View>
    </SettingsPage>
  );
}

export function AuthField(props: {
  label: string;
  hint?: string | null;
  error: string | null;
  children?: JSX.Element;
}): JSX.Element {
  return (
    <View class="gap-1.5">
      <Text class="text-sm font-medium text-foreground">{props.label}</Text>
      {props.children}
      <If when={props.hint}>
        <Text class="text-xs text-muted-foreground">{props.hint}</Text>
      </If>
      <StatusLine text={props.error} tone="error" />
    </View>
  );
}

type FormInputProps = InputProps & { onChange?: (event: { value: string }) => void };

export function AuthInput(props: FormInputProps): JSX.Element {
  const [own, rest] = split(props, ["onChange"]);
  return <Input autoCapitalize="none" autoCorrect={false} {...rest} onValueChange={(value) => own.onChange?.({ value })} />;
}

export function SubmitButton(props: { title: string; pending: boolean; testID?: string; onPress: () => void }): JSX.Element {
  const label = () => (props.pending ? tr("auth_please_wait", "Please wait…") : props.title);
  return (
    <Button disabled={props.pending} testID={props.testID} onPress={() => props.onPress()}>
      {label()}
    </Button>
  );
}

export function FooterLink(props: {
  prompt?: string;
  link: string;
  to: string;
  replace?: boolean;
  testID?: string;
  onPress?: () => void;
}): JSX.Element {
  return (
    <View class="flex-row flex-wrap items-center justify-center gap-1">
      <If when={props.prompt}>
        <Text class="text-sm text-muted-foreground">{props.prompt}</Text>
      </If>
      <Button
        variant="ghost"
        testID={props.testID}
        onPress={() => {
          if (props.onPress !== undefined) {
            props.onPress();
            return;
          }
          if (props.replace === true) {
            replaceRoute(props.to);
            return;
          }
          openRoute(props.to);
        }}
      >
        {props.link}
      </Button>
    </View>
  );
}

export function FormMessage(props: { error: string | null; notice?: string | null }): JSX.Element {
  return (
    <View class="gap-1">
      <StatusLine text={props.error} tone="error" testID="auth-error" />
      <StatusLine text={props.notice ?? null} tone="success" testID="auth-notice" />
    </View>
  );
}

export function SocialSignIn(props: { onError: (message: string) => void }): JSX.Element {
  const providers = oauthProviders();
  const passkey = signal(false);
  const busy = signal(false);
  void passkeysAvailable().then((available) => passkey.set(available));
  async function run(task: () => Promise<void>): Promise<void> {
    if (busy()) return;
    busy.set(true);
    try {
      await task();
    } catch (error) {
      props.onError(authErrorMessage(error));
    } finally {
      busy.set(false);
    }
  }
  function startOAuth(provider: OAuthProvider): void {
    const handler = signInHandlers().oauth;
    if (handler === undefined) {
      props.onError(tr("auth_oauth_error", "Couldn't start sign-in. Please try again."));
      return;
    }
    void run(() => handler(provider));
  }
  function startPasskey(): void {
    const handler = signInHandlers().passkey;
    if (handler === undefined) return;
    void run(handler);
  }
  return (
    <If when={providers.length > 0 || passkey()}>
      <View class="gap-2" testID="auth-social">
        <Text class="text-center text-xs uppercase text-muted-foreground">
          {tr("auth_or_continue_with", "Or continue with")}
        </Text>
        <If when={passkey()}>
          <Button variant="outline" disabled={busy()} testID="auth-passkey" onPress={startPasskey}>
            {tr("auth_continue_with_passkey", "Continue with passkey")}
          </Button>
        </If>
        <Each of={providers}>
          {(provider) => (
            <Button
              variant="outline"
              disabled={busy()}
              testID={`auth-oauth-${provider()}`}
              onPress={() => startOAuth(provider())}
            >
              {trArgs("auth_continue_with_provider", "Continue with {provider}", { provider: providerName(provider()) })}
            </Button>
          )}
        </Each>
      </View>
    </If>
  );
}
