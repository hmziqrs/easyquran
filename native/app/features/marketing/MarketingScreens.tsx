import type { JSX } from "nsh";
import { openUrl, Text, View } from "nsh";
import { Button } from "shadcn-nsh/button";

import { openRoute, popToRoot } from "../../shell/router";
import { PlatformStore, tr } from "../../stores/app";
import { LinkRow, PressRow, Section, SettingsPage } from "../settings/kit";
import { describeError } from "../settings/shape";
import { trArgs } from "../settings/text";

export const MARKETING_ROUTES = {
  about: "/about",
  faq: "/faq",
  contact: "/contact",
  privacy: "/privacy",
  terms: "/terms",
} as const;

const CONTACT_EMAIL = "support@easyquran.fyi";
const ABUSE_EMAIL = "abuse@easyquran.fyi";

const FAQ_TOPICS: readonly string[] = ["free", "account", "script", "offline", "translations", "backup", "next"];

const PRIVACY_SECTIONS: readonly string[] = [
  "collect",
  "accounts",
  "device",
  "hosting",
  "notifications",
  "children",
  "choices",
  "changes",
];

const TERMS_SECTIONS: readonly string[] = [
  "acceptance",
  "service",
  "accuracy",
  "content",
  "use",
  "third_party",
  "liability",
  "contact",
];

function mail(address: string): void {
  openUrl(`mailto:${address}`).catch((error: unknown) => PlatformStore.breadcrumb(`mailto failed: ${describeError(error)}`));
}

function Heading(props: { eyebrow?: string; title: string; intro?: string | null }): JSX.Element {
  return (
    <View class="gap-2 pt-2">
      <If when={props.eyebrow}>
        <Text class="text-xs font-semibold uppercase text-primary">{props.eyebrow}</Text>
      </If>
      <Text role="header" class="text-2xl font-semibold text-foreground">
        {props.title}
      </Text>
      <If when={props.intro}>
        <Text class="text-base text-muted-foreground">{props.intro}</Text>
      </If>
    </View>
  );
}

function Paragraph(props: { heading?: string; body: string }): JSX.Element {
  return (
    <View class="gap-1.5">
      <If when={props.heading}>
        <Text role="header" class="text-base font-semibold text-foreground">
          {props.heading}
        </Text>
      </If>
      <Text class="text-sm leading-6 text-foreground">{props.body}</Text>
    </View>
  );
}

export function AboutScreen(): JSX.Element {
  return (
    <SettingsPage testID="marketing-about">
      <Heading title={tr("about_heading", "About easyquran")} intro={tr("about_intro", "")} />
      <View class="gap-3">
        <Paragraph body={tr("about_feature_scripts", "")} />
        <Paragraph body={tr("about_feature_tools", "")} />
      </View>
      <Section title={tr("about_sources_heading", "Sources")} note={tr("about_sources_note", "")}>
        <PressRow title={tr("about_sources_arabic", "Arabic text")} onPress={() => openRoute(MARKETING_ROUTES.faq)} />
        <PressRow title={tr("about_sources_translations", "Translations")} onPress={() => openRoute(MARKETING_ROUTES.faq)} />
      </Section>
      <Button testID="about-contact" onPress={() => openRoute(MARKETING_ROUTES.contact)}>
        {tr("about_cta", "Contact")}
      </Button>
    </SettingsPage>
  );
}

export function FaqScreen(): JSX.Element {
  return (
    <SettingsPage testID="marketing-faq">
      <Heading eyebrow={tr("faq_eyebrow", "FAQ")} title={tr("faq_heading", "Questions, answered plainly.")} />
      <Each of={FAQ_TOPICS}>
        {(topic) => <Paragraph heading={tr(`faq_${topic()}_question`, "")} body={tr(`faq_${topic()}_answer`, "")} />}
      </Each>
      <View class="flex-row flex-wrap items-center gap-1">
        <Text class="text-sm text-muted-foreground">{tr("faq_missing_prompt", "Didn't find it?")}</Text>
        <Button variant="ghost" testID="faq-contact" onPress={() => openRoute(MARKETING_ROUTES.contact)}>
          {tr("faq_missing_link", "Send us a question")}
        </Button>
      </View>
    </SettingsPage>
  );
}

export function ContactScreen(): JSX.Element {
  return (
    <SettingsPage testID="marketing-contact">
      <Heading title={tr("contact_heading", "Contact")} intro={tr("contact_intro", "")} />
      <Section>
        <PressRow
          title={tr("contact_email_title", "Email")}
          note={CONTACT_EMAIL}
          role="link"
          testID="contact-email"
          onPress={() => mail(CONTACT_EMAIL)}
        />
        <PressRow
          title={tr("contact_abuse_title", "Report abuse")}
          note={ABUSE_EMAIL}
          role="link"
          testID="contact-abuse"
          onPress={() => mail(ABUSE_EMAIL)}
        />
      </Section>
    </SettingsPage>
  );
}

function LegalPage(props: {
  testID: string;
  title: string;
  summary?: string | null;
  prefix: string;
  sections: readonly string[];
  footer: JSX.Element;
}): JSX.Element {
  return (
    <SettingsPage testID={props.testID}>
      <Heading
        eyebrow={tr("legal_eyebrow", "Legal")}
        title={props.title}
        intro={trArgs("legal_updated", "Last updated {date}", { date: tr("legal_updated_date", "") })}
      />
      <If when={props.summary}>
        <Paragraph body={props.summary ?? ""} />
      </If>
      <Each of={props.sections}>
        {(section) => (
          <Paragraph
            heading={tr(`${props.prefix}_${section()}_heading`, "")}
            body={tr(`${props.prefix}_${section()}_body`, "")}
          />
        )}
      </Each>
      {props.footer}
    </SettingsPage>
  );
}

export function PrivacyPolicyScreen(): JSX.Element {
  return (
    <LegalPage
      testID="legal-privacy"
      title={tr("legal_privacy_heading", "Privacy Policy")}
      summary={tr("legal_privacy_summary", "")}
      prefix="legal_privacy"
      sections={PRIVACY_SECTIONS}
      footer={
        <Section note={tr("legal_privacy_questions_prompt", "")}>
          <LinkRow title={tr("legal_privacy_questions_link", "Contact us")} to={MARKETING_ROUTES.contact} />
        </Section>
      }
    />
  );
}

export function TermsScreen(): JSX.Element {
  return (
    <LegalPage
      testID="legal-terms"
      title={tr("legal_terms_heading", "Terms of Service")}
      prefix="legal_terms"
      sections={TERMS_SECTIONS}
      footer={
        <Section note={tr("legal_terms_privacy_prompt", "See also our")}>
          <LinkRow title={tr("legal_terms_privacy_link", "Privacy Policy")} to={MARKETING_ROUTES.privacy} />
        </Section>
      }
    />
  );
}

export function NotFoundScreen(props: { path: string }): JSX.Element {
  return (
    <View class="flex-1 items-center justify-center gap-3 bg-background p-6" testID="not-found">
      <Text role="header" class="text-xl font-semibold text-foreground">
        {tr("native_route_not_found", "Not found")}
      </Text>
      <Text class="text-center text-sm text-muted-foreground">{props.path}</Text>
      <Button testID="not-found-home" onPress={() => popToRoot()}>
        {tr("reader_seo_home", "Home")}
      </Button>
    </View>
  );
}
