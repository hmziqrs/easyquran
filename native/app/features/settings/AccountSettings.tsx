import type { JSX } from "nsh";
import { signal, Text, View } from "nsh";
import { Input } from "shadcn-nsh/input";

import { AuthStore, getAuth, getSync, PlatformStore, tr } from "../../stores/app";
import { openRoute, popToRoot } from "../../shell/router";
import { confirmAction } from "./confirm";
import { ActionButton, Intro, LinkRow, PressRow, Section, SettingsPage, StatusLine, ValueRow } from "./kit";
import { SETTINGS_ROUTES } from "./SettingsHub";
import { asRecord, num, str } from "./shape";
import { trArgs } from "./text";

const signingOut = signal(false);
const signOutError = signal<string | null>(null);
const deleteEmail = signal("");
const deleting = signal(false);
const deleteError = signal<string | null>(null);

function user() {
  return asRecord(AuthStore.user());
}

async function signOut(): Promise<void> {
  const ok = await confirmAction({
    title: tr("account_sign_out", "Sign out"),
    description: tr("settings_account_device_note", ""),
    confirm: tr("account_sign_out", "Sign out"),
    cancel: tr("account_device_rename_cancel", "Cancel"),
  });
  if (!ok) return;
  signingOut.set(true);
  signOutError.set(null);
  try {
    await getAuth().logOut(null);
    await getSync().signOut();
    popToRoot();
  } catch (error) {
    PlatformStore.report(error);
    signOutError.set(tr("settings_privacy_sign_out_error", "Sign out failed. Please try again."));
  } finally {
    signingOut.set(false);
  }
}

function emailMatches(): boolean {
  const email = str(user(), "email");
  return email !== null && deleteEmail().trim().toLowerCase() === email.toLowerCase();
}

async function deleteAccount(): Promise<void> {
  if (!emailMatches()) {
    deleteError.set(tr("account_delete_mismatch", "Type the email on this account to confirm."));
    return;
  }
  const ok = await confirmAction({
    title: tr("account_delete_heading", "Delete account"),
    description: tr("account_delete_description", ""),
    confirm: tr("account_delete_submit", "Delete account"),
    cancel: tr("account_device_rename_cancel", "Cancel"),
    destructive: true,
  });
  if (!ok) return;
  deleting.set(true);
  deleteError.set(null);
  try {
    const receipt = asRecord(await getAuth().deleteAccount(deleteEmail().trim()));
    const userId = num(receipt, "userId");
    if (userId !== null) await getSync().purge(userId);
    deleteEmail.set("");
    popToRoot();
  } catch (error) {
    PlatformStore.report(error);
    deleteError.set(tr("account_generic_error", "Something went wrong. Please try again."));
  } finally {
    deleting.set(false);
  }
}

function SignedOut(): JSX.Element {
  return (
    <View class="gap-4">
      <Intro text={tr("settings_account_signed_out_note", "Sign in to sync your bookmarks across devices.")} />
      <View class="gap-2">
        <ActionButton title={tr("account_sign_in", "Sign in")} testID="account-sign-in" onPress={() => openRoute("/login")} />
        <ActionButton
          title={tr("account_create_account", "Create account")}
          variant="outline"
          testID="account-create"
          onPress={() => openRoute("/register")}
        />
      </View>
    </View>
  );
}

function SignedIn(): JSX.Element {
  return (
    <View class="gap-6">
      <Section title={tr("account_profile_heading", "Profile")}>
        <ValueRow title={tr("account_field_name", "Name")} value={str(user(), "name") ?? ""} />
        <ValueRow title={tr("account_field_email", "Email")} value={str(user(), "email") ?? ""} />
      </Section>
      <Section title={tr("account_security_heading", "Security")}>
        <LinkRow
          title={tr("native_account_sessions", "Sessions")}
          to={SETTINGS_ROUTES.sessions}
          testID="account-sessions"
        />
        <LinkRow
          title={tr("account_devices_heading", "Devices")}
          note={tr("account_devices_description", "")}
          to={SETTINGS_ROUTES.devices}
          testID="account-devices"
        />
      </Section>
      <Section note={tr("settings_account_device_note", "")}>
        <PressRow
          title={signingOut() ? tr("account_signing_out", "Signing out…") : tr("account_sign_out", "Sign out")}
          disabled={signingOut()}
          testID="account-sign-out"
          onPress={() => void signOut()}
        />
      </Section>
      <StatusLine text={signOutError()} tone="error" />
      <Section title={tr("account_delete_heading", "Delete account")} note={tr("account_delete_description", "")}>
        <View class="gap-3 px-4 py-3">
          <Text class="text-sm text-muted-foreground">{tr("account_delete_field_email", "Type your email to confirm")}</Text>
          <Input
            value={deleteEmail()}
            placeholder={str(user(), "email") ?? ""}
            keyboardType="email-address"
            autoCapitalize="none"
            autoCorrect={false}
            accessibilityLabel={tr("account_delete_field_email", "Type your email to confirm")}
            testID="account-delete-email"
            onChange={(event) => {
              deleteEmail.set(event.value);
              deleteError.set(null);
            }}
          />
          <ActionButton
            title={tr("account_delete_submit", "Delete account")}
            busyTitle={tr("account_delete_deleting", "Deleting…")}
            busy={deleting()}
            variant="destructive"
            testID="account-delete"
            onPress={() => void deleteAccount()}
          />
          <StatusLine text={deleteError()} tone="error" testID="account-delete-error" />
        </View>
      </Section>
    </View>
  );
}

export function AccountSettings(): JSX.Element {
  return (
    <SettingsPage testID="settings-account">
      <Intro text={tr("settings_account_intro", "Your account and what stays on this device.")} />
      <If when={AuthStore.signedIn()} else={<SignedOut />}>
        <Text class="px-1 text-base font-semibold text-foreground">
          {trArgs("settings_account_signed_in_as", "Signed in as {name}", { name: str(user(), "name") ?? "" })}
        </Text>
        <SignedIn />
      </If>
    </SettingsPage>
  );
}
