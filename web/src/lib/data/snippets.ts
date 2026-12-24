export type SnippetKind = "essential" | "azkar" | "dua";

export type SnippetTiming =
  | "morning-evening"
  | "morning"
  | "evening"
  | "after-prayer"
  | "before-sleep"
  | "upon-waking"
  | "friday"
  | "distress"
  | "travel"
  | "anytime";

export interface SnippetRef {
  readonly surah: number;
  readonly ayahStart: number;
  readonly ayahEnd: number;
}

export interface SnippetText {
  readonly en: string;
  readonly ar: string;
}

export interface Snippet {
  readonly slug: string;
  readonly kind: SnippetKind;
  readonly title: SnippetText;
  readonly description: SnippetText;
  readonly refs: readonly SnippetRef[];
  readonly timing?: readonly SnippetTiming[];
  readonly count?: number;
  readonly countNote?: SnippetText;
  readonly source?: SnippetText;
  readonly isCombo?: boolean;
  readonly featured?: boolean;
}

export const SNIPPET_KIND_LABELS = {
  essential: { en: "Essential verses", ar: "آيات أساسية" },
  azkar: { en: "Azkar & combos", ar: "أذكار ومجموعات" },
  dua: { en: "Qur'anic duas", ar: "أدعية قرآنية" },
} satisfies Readonly<Record<SnippetKind, SnippetText>>;

export const SNIPPET_TIMING_LABELS = {
  "morning-evening": { en: "Morning & Evening", ar: "الصباح والمساء" },
  morning: { en: "Morning", ar: "الصباح" },
  evening: { en: "Evening", ar: "المساء" },
  "after-prayer": { en: "After prayer", ar: "بعد الصلاة" },
  "before-sleep": { en: "Before sleep", ar: "قبل النوم" },
  "upon-waking": { en: "Upon waking", ar: "عند الاستيقاظ" },
  friday: { en: "Friday", ar: "يوم الجمعة" },
  distress: { en: "Distress & relief", ar: "الكرب والفرج" },
  travel: { en: "Travel", ar: "السفر" },
  anytime: { en: "Anytime", ar: "كل وقت" },
} satisfies Readonly<Record<SnippetTiming, SnippetText>>;

export const SNIPPET_INDEX_TITLE = {
  en: "Azkar & essential verses",
  ar: "أذكار وآيات مختارة",
} satisfies SnippetText;

export const SNIPPET_INDEX_DESCRIPTION = {
  en: "Curated Qur'anic passages, protective combos, Rabbana duas, and authentic Prophetic azkar with timings, counts, and sources.",
  ar: "آيات وأذكار ومجموعات وقائية وأدعية قرآنية وأذكار نبوية صحيحة مع أوقاتها وأعدادها ومصادرها.",
} satisfies SnippetText;

export const SNIPPET_KIND_ORDER: readonly SnippetKind[] = ["essential", "azkar", "dua"];

export const SNIPPETS: readonly Snippet[] = [
  {
    slug: "ayat-al-kursi",
    kind: "essential",
    title: { en: "Ayat al-Kursi (The Throne Verse)", ar: "آية الكرسي" },
    description: {
      en: "The greatest verse of the Qur'an, affirming Allah's sovereignty, knowledge, and protection.",
      ar: "أعظم آية في القرآن الكريم، تُثبت وحدانية الله وعلمه وحفظه.",
    },
    refs: [{ surah: 2, ayahStart: 255, ayahEnd: 255 }],
    timing: ["morning-evening", "after-prayer", "before-sleep"],
    count: 1,
    source: {
      en: "Sahih Muslim 810 · Bukhari 2311 · Nasa'i al-Kubra 9848",
      ar: "صحيح مسلم ٨١٠ · البخاري ٢٣١١ · النسائي الكبرى ٩٨٤٨",
    },
    featured: true,
  },
  {
    slug: "baqarah-last-two",
    kind: "essential",
    title: { en: "The last two verses of Al-Baqarah", ar: "خواتيم سورة البقرة" },
    description: {
      en: "Closing verses of faith and supplication that suffice the reciter through the night.",
      ar: "الآيتان الأخيرتان من سورة البقرة، تكفيان من قرأهما في ليلته.",
    },
    refs: [{ surah: 2, ayahStart: 285, ayahEnd: 286 }],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Sahih al-Bukhari 5009 · Sahih Muslim 807",
      ar: "صحيح البخاري ٥٠٠٩ · صحيح مسلم ٨٠٧",
    },
    featured: true,
  },
  {
    slug: "al-fatihah",
    kind: "essential",
    title: { en: "Al-Fatihah — The Opening", ar: "سورة الفاتحة" },
    description: {
      en: "The greatest surah of the Qur'an, recited for guidance, healing (ruqyah), and blessing.",
      ar: "أعظم سورة في القرآن الكريم، تُقرأ للهداية والرقية والاستشفاء.",
    },
    refs: [{ surah: 1, ayahStart: 1, ayahEnd: 7 }],
    timing: ["anytime", "distress"],
    count: 1,
    source: {
      en: "Sahih al-Bukhari 5006 · Bukhari 2276 · Muslim 2201",
      ar: "صحيح البخاري ٥٠٠٦ · البخاري ٢٢٧٦ · مسلم ٢٢٠١",
    },
    featured: true,
  },
  {
    slug: "al-ikhlas",
    kind: "essential",
    title: { en: "Al-Ikhlas — Sincerity", ar: "سورة الإخلاص" },
    description: {
      en: "A concise declaration of Allah's absolute oneness, equal in reward to a third of the Qur'an.",
      ar: "سورة التوحيد الخالص، تعدل في الأجر ثلث القرآن الكريم.",
    },
    refs: [{ surah: 112, ayahStart: 1, ayahEnd: 4 }],
    timing: ["anytime", "morning-evening", "before-sleep"],
    count: 1,
    countNote: {
      en: "3x in morning, evening, and bedtime sets",
      ar: "٣ مرات في أذكار الصباح والمساء والنوم",
    },
    source: {
      en: "Sahih al-Bukhari 5013",
      ar: "صحيح البخاري ٥٠١٣",
    },
  },
  {
    slug: "al-kafirun",
    kind: "essential",
    title: { en: "Al-Kafirun — Disbelievers", ar: "سورة الكافرون" },
    description: {
      en: "A declaration of pure monotheism and freedom from shirk, recited just before sleeping.",
      ar: "سورة البراءة من الشرك وإخلاص العبادة لله، تُقرأ عند النوم.",
    },
    refs: [{ surah: 109, ayahStart: 1, ayahEnd: 6 }],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Sunan Abi Dawud 5055 · Tirmidhi 3403",
      ar: "سنن أبي داود ٥٠٥٥ · الترمذي ٣٤٠٣",
    },
  },
  {
    slug: "al-kahf",
    kind: "essential",
    title: { en: "Al-Kahf — The Cave", ar: "سورة الكهف" },
    description: {
      en: "Recited on Friday for spiritual light between the two Fridays.",
      ar: "تُقرأ يوم الجمعة أو ليلتها، وتكون نورًا لقارئها ما بين الجمعتين.",
    },
    refs: [{ surah: 18, ayahStart: 1, ayahEnd: 110 }],
    timing: ["friday"],
    count: 1,
    source: {
      en: "Sunan ad-Darimi 3407 · Sahih al-Jami' 6470",
      ar: "سنن الدارمي ٣٤٠٧ · صحيح الجامع ٦٤٧٠",
    },
    featured: true,
  },
  {
    slug: "al-kahf-first-last-ten",
    kind: "essential",
    title: { en: "Al-Kahf — First & last ten verses", ar: "أول وآخر عشر آيات من الكهف" },
    description: {
      en: "Memorizing and reciting the opening or closing ten verses protects against the trial of the Dajjal.",
      ar: "حفظ وقراءة أول عشر أو آخر عشر آيات من سورة الكهف عصمة من فتنة الدجال.",
    },
    refs: [
      { surah: 18, ayahStart: 1, ayahEnd: 10 },
      { surah: 18, ayahStart: 101, ayahEnd: 110 },
    ],
    timing: ["friday", "anytime"],
    count: 1,
    source: {
      en: "Sahih Muslim 809a · 809b",
      ar: "صحيح مسلم ٨٠٩",
    },
    isCombo: true,
  },
  {
    slug: "al-mulk",
    kind: "essential",
    title: { en: "Al-Mulk — The Sovereignty", ar: "سورة الملك" },
    description: {
      en: "Thirty verses affirming Allah's dominion that intercede for their reciter; a nightly Sunnah.",
      ar: "ثلاثون آية تشفع لصاحبها حتى يُغفر له، ويُستحب قراءتها كل ليلة قبل النوم.",
    },
    refs: [{ surah: 67, ayahStart: 1, ayahEnd: 30 }],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Sunan Abi Dawud 1400 · Tirmidhi 2891",
      ar: "سنن أبي داود ١٤٠٠ · الترمذي ٢٨٩١",
    },
    featured: true,
  },
  {
    slug: "as-sajdah",
    kind: "essential",
    title: { en: "As-Sajdah — The Prostration", ar: "سورة السجدة" },
    description: {
      en: "Recited by the Prophet ﷺ before sleep alongside Surah Al-Mulk.",
      ar: "كان النبي ﷺ لا ينام حتى يقرأ سورة السجدة وسورة الملك.",
    },
    refs: [{ surah: 32, ayahStart: 1, ayahEnd: 30 }],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Jami' at-Tirmidhi 2892 · 3404",
      ar: "جامع الترمذي ٢٨٩٢ · ٣٤٠٤",
    },
  },
  {
    slug: "aal-i-imran-closing",
    kind: "essential",
    title: { en: "Closing of Aal-i-Imran", ar: "أواخر سورة آل عمران" },
    description: {
      en: "Verses of reflection on creation and humble supplication, recited upon waking for night prayer.",
      ar: "آيات التفكر في خلق الله والدعاء، كان النبي ﷺ يقرؤها عند قيامه من الليل.",
    },
    refs: [{ surah: 3, ayahStart: 190, ayahEnd: 200 }],
    timing: ["upon-waking", "before-sleep"],
    count: 1,
    source: {
      en: "Sahih al-Bukhari 4569 · Sahih Muslim 763",
      ar: "صحيح البخاري ٤٥٦٩ · صحيح مسلم ٧٦٣",
    },
  },
  {
    slug: "al-isra-and-az-zumar",
    kind: "essential",
    title: { en: "Al-Isra & Az-Zumar combo", ar: "سورتا الإسراء والزمر" },
    description: {
      en: "Two surahs the Prophet ﷺ regularly recited before going to sleep.",
      ar: "سورتان كان النبي ﷺ يقرؤهما قبل أن ينام.",
    },
    refs: [
      { surah: 17, ayahStart: 1, ayahEnd: 111 },
      { surah: 39, ayahStart: 1, ayahEnd: 75 },
    ],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Jami' at-Tirmidhi 2920 · 3405",
      ar: "جامع الترمذي ٢٩٢٠ · ٣٤٠٥",
    },
    isCombo: true,
  },
  {
    slug: "ad-duha",
    kind: "essential",
    title: { en: "Ad-Duha — The Morning Hours", ar: "سورة الضحى" },
    description: {
      en: "A surah of reassurance affirming Allah's care, promise of better to come, and call to gratitude.",
      ar: "سورة الطمأنينة والرجاء، تؤكّد عناية الله وبشارته بالعطاء وتذكّر بشكر النعم.",
    },
    refs: [{ surah: 93, ayahStart: 1, ayahEnd: 11 }],
    timing: ["anytime", "distress"],
    count: 1,
  },
  {
    slug: "ash-sharh",
    kind: "essential",
    title: { en: "Ash-Sharh — The Relief", ar: "سورة الشرح" },
    description: {
      en: "A concise surah reminding the heart that with every hardship comes ease.",
      ar: "سورة وجيزة تُبشّر بانشراح الصدر وأن مع العسر يُسرًا.",
    },
    refs: [{ surah: 94, ayahStart: 1, ayahEnd: 8 }],
    timing: ["anytime", "distress"],
    count: 1,
  },
  {
    slug: "al-qadr",
    kind: "essential",
    title: { en: "Al-Qadr — The Night of Decree", ar: "سورة القدر" },
    description: {
      en: "Five verses honoring the revelation of the Qur'an and the night better than a thousand months.",
      ar: "خمس آيات تُعظّم ليلة نزول القرآن، التي هي خير من ألف شهر.",
    },
    refs: [{ surah: 97, ayahStart: 1, ayahEnd: 5 }],
    timing: ["anytime"],
    count: 1,
  },
  {
    slug: "al-asr",
    kind: "essential",
    title: { en: "Al-Asr — The Declining Day", ar: "سورة العصر" },
    description: {
      en: "Three verses summarizing salvation: faith, righteous deeds, truth, and patience.",
      ar: "ثلاث آيات جامعة لسبل النجاة: الإيمان والعمل الصالح والتواصي بالحق والصبر.",
    },
    refs: [{ surah: 103, ayahStart: 1, ayahEnd: 3 }],
    timing: ["anytime"],
    count: 1,
  },
  {
    slug: "al-kawthar",
    kind: "essential",
    title: { en: "Al-Kawthar — Abundance", ar: "سورة الكوثر" },
    description: {
      en: "The shortest surah of the Qur'an, promising abundant good and calling to prayer and sacrifice.",
      ar: "أقصر سورة في القرآن الكريم، فيها بشارة الخير الكثير والأمر بالصلاة والنحر.",
    },
    refs: [{ surah: 108, ayahStart: 1, ayahEnd: 3 }],
    timing: ["anytime"],
    count: 1,
  },
  {
    slug: "an-nasr",
    kind: "essential",
    title: { en: "An-Nasr — Divine Help", ar: "سورة النصر" },
    description: {
      en: "The final complete surah revealed, directing the believer to praise and seek forgiveness in victory.",
      ar: "آخر سورة نزلت كاملة، تُوجّه العبد إلى التسبيح والحمد والاستغفار عند النصر والفتح.",
    },
    refs: [{ surah: 110, ayahStart: 1, ayahEnd: 3 }],
    timing: ["anytime"],
    count: 1,
    source: {
      en: "Sahih al-Bukhari 4968 · 817",
      ar: "صحيح البخاري ٤٩٦٨ · ٨١٧",
    },
  },
  {
    slug: "al-baqarah-full",
    kind: "essential",
    title: { en: "Al-Baqarah — The Cow", ar: "سورة البقرة" },
    description: {
      en: "Reciting Al-Baqarah brings blessing into the home and drives away Shaytan.",
      ar: "قراءة سورة البقرة في البيت بركة، ولا يستطيع الشيطان البقاء في بيت تُقرأ فيه.",
    },
    refs: [{ surah: 2, ayahStart: 1, ayahEnd: 286 }],
    timing: ["anytime"],
    count: 1,
    source: {
      en: "Sahih Muslim 780",
      ar: "صحيح مسلم ٧٨٠",
    },
  },
  {
    slug: "three-quls",
    kind: "azkar",
    title: { en: "The Three Quls", ar: "المعوّذات الثلاث" },
    description: {
      en: "Al-Ikhlas, Al-Falaq, and An-Nas together for comprehensive protection morning, evening, and night.",
      ar: "الإخلاص والفلق والناس مجتمعةً للتحصين الشامل صباحًا ومساءً وعند النوم.",
    },
    refs: [
      { surah: 112, ayahStart: 1, ayahEnd: 4 },
      { surah: 113, ayahStart: 1, ayahEnd: 5 },
      { surah: 114, ayahStart: 1, ayahEnd: 6 },
    ],
    timing: ["morning-evening", "before-sleep", "after-prayer"],
    count: 3,
    countNote: {
      en: "3x morning, evening & sleep (cup palms, blow, wipe body) · 1x after Dhuhr, Asr, Isha",
      ar: "٣ مرات صباحًا ومساءً وعند النوم (النفث في الكفين والمسح) · مرة بعد الظهر والعصر والعشاء",
    },
    source: {
      en: "Bukhari 5017 · Abu Dawud 5082 · Tirmidhi 3575",
      ar: "البخاري ٥٠١٧ · أبو داود ٥٠٨٢ · الترمذي ٣٥٧٥",
    },
    isCombo: true,
    featured: true,
  },
  {
    slug: "al-muawwidhatayn",
    kind: "azkar",
    title: { en: "Al-Mu'awwidhatayn — The two refuges", ar: "المعوذتان" },
    description: {
      en: "Al-Falaq and An-Nas, dedicated surahs for seeking refuge from all visible and hidden harm.",
      ar: "سورتا الفلق والناس للاستعاذة بالله من كل شر ظاهر وباطن.",
    },
    refs: [
      { surah: 113, ayahStart: 1, ayahEnd: 5 },
      { surah: 114, ayahStart: 1, ayahEnd: 6 },
    ],
    timing: ["after-prayer", "morning-evening", "before-sleep", "distress"],
    count: 1,
    countNote: {
      en: "1x after every prayer · 3x morning, evening & sleep",
      ar: "مرة بعد كل صلاة · ٣ مرات صباحًا ومساءً وعند النوم",
    },
    source: {
      en: "Sahih Muslim 814 · Sunan Abi Dawud 1523",
      ar: "صحيح مسلم ٨١٤ · سنن أبي داود ١٥٢٣",
    },
    isCombo: true,
  },
  {
    slug: "nightly-protection-combo",
    kind: "azkar",
    title: { en: "Nightly protection set", ar: "مجموعة الحرز قبل النوم" },
    description: {
      en: "All core bedtime Qur'anic passages in order: Ayat al-Kursi, closing of Al-Baqarah, Al-Kafirun, and the Three Quls.",
      ar: "أبرز ما يُقرأ قبل النوم مرتبًا: آية الكرسي وخواتيم البقرة والكافرون والمعوّذات الثلاث.",
    },
    refs: [
      { surah: 2, ayahStart: 255, ayahEnd: 255 },
      { surah: 2, ayahStart: 285, ayahEnd: 286 },
      { surah: 109, ayahStart: 1, ayahEnd: 6 },
      { surah: 112, ayahStart: 1, ayahEnd: 4 },
      { surah: 113, ayahStart: 1, ayahEnd: 5 },
      { surah: 114, ayahStart: 1, ayahEnd: 6 },
    ],
    timing: ["before-sleep"],
    count: 1,
    countNote: {
      en: "1x for 2:255, 2:285-286, 109 · 3x for the Three Quls",
      ar: "مرة للكرسي وخواتيم البقرة والكافرون · ٣ مرات للمعوّذات الثلاث",
    },
    source: {
      en: "Bukhari 2311 · 5009 · 5017 · Abu Dawud 5055",
      ar: "البخاري ٢٣١١ · ٥٠٠٩ · ٥٠١٧ · أبو داود ٥٠٥٥",
    },
    isCombo: true,
    featured: true,
  },
  {
    slug: "after-prayer-quran",
    kind: "azkar",
    title: { en: "After-prayer Qur'an set", ar: "مجموعة القرآن بعد الصلاة" },
    description: {
      en: "Ayat al-Kursi followed by Al-Ikhlas, Al-Falaq, and An-Nas after obligatory prayers.",
      ar: "آية الكرسي ثم الإخلاص والفلق والناس بعد الصلوات المكتوبة.",
    },
    refs: [
      { surah: 2, ayahStart: 255, ayahEnd: 255 },
      { surah: 112, ayahStart: 1, ayahEnd: 4 },
      { surah: 113, ayahStart: 1, ayahEnd: 5 },
      { surah: 114, ayahStart: 1, ayahEnd: 6 },
    ],
    timing: ["after-prayer"],
    count: 1,
    countNote: {
      en: "1x after Dhuhr, Asr, Isha · 3x Quls after Fajr & Maghrib",
      ar: "مرة بعد الظهر والعصر والعشاء · ٣ مرات للمعوّذات بعد الفجر والمغرب",
    },
    source: {
      en: "Nasa'i al-Kubra 9848 · Abu Dawud 1523",
      ar: "النسائي الكبرى ٩٨٤٨ · أبو داود ١٥٢٣",
    },
    isCombo: true,
  },
  {
    slug: "al-mulk-and-as-sajdah",
    kind: "azkar",
    title: { en: "As-Sajdah & Al-Mulk nightly set", ar: "سورتا السجدة والملك قبل النوم" },
    description: {
      en: "The paired nightly recitation of the Prophet ﷺ before sleep.",
      ar: "السورتان اللتان كان النبي ﷺ يجمع بينهما كل ليلة قبل النوم.",
    },
    refs: [
      { surah: 32, ayahStart: 1, ayahEnd: 30 },
      { surah: 67, ayahStart: 1, ayahEnd: 30 },
    ],
    timing: ["before-sleep"],
    count: 1,
    source: {
      en: "Jami' at-Tirmidhi 2892 · 3404",
      ar: "جامع الترمذي ٢٨٩٢ · ٣٤٠٤",
    },
    isCombo: true,
  },
  {
    slug: "calamity-and-reliance",
    kind: "azkar",
    title: { en: "Patience & reliance in hardship", ar: "الاسترجاع والتوكل عند الشدة" },
    description: {
      en: "Inna lillahi wa inna ilayhi raji'un paired with Hasbunallahu wa ni'mal-wakil.",
      ar: "قول «إنا لله وإنا إليه راجعون» مع «حسبنا الله ونعم الوكيل» عند الابتلاء والخوف.",
    },
    refs: [
      { surah: 2, ayahStart: 156, ayahEnd: 156 },
      { surah: 3, ayahStart: 173, ayahEnd: 173 },
    ],
    timing: ["distress"],
    count: 1,
    source: {
      en: "Sahih Muslim 918 · Sahih al-Bukhari 4563",
      ar: "صحيح مسلم ٩١٨ · صحيح البخاري ٤٥٦٣",
    },
    isCombo: true,
  },
  {
    slug: "al-baqarah-opening",
    kind: "azkar",
    title: { en: "Opening of Al-Baqarah", ar: "فواتح سورة البقرة" },
    description: {
      en: "The first five verses affirming the Qur'an as guidance for the God-conscious.",
      ar: "الآيات الخمس الأولى من سورة البقرة، في صفات المتقين وهداية القرآن.",
    },
    refs: [{ surah: 2, ayahStart: 1, ayahEnd: 5 }],
    timing: ["morning-evening", "anytime"],
    count: 1,
  },
  {
    slug: "al-baqarah-light-and-wali",
    kind: "azkar",
    title: { en: "No compulsion & Allah the Guardian", ar: "آيتا الإيمان والولاية (بعد الكرسي)" },
    description: {
      en: "The two verses immediately following Ayat al-Kursi: firm faith and Allah bringing believers from darkness to light.",
      ar: "الآيتان بعد آية الكرسي: العروة الوثقى وإخراج المؤمنين من الظلمات إلى النور.",
    },
    refs: [{ surah: 2, ayahStart: 256, ayahEnd: 257 }],
    timing: ["morning-evening", "anytime"],
    count: 1,
  },
  {
    slug: "al-araf-creation-and-dua",
    kind: "azkar",
    title: { en: "Al-A'raf — Creation, command & humble dua", ar: "آيات الخلق والأمر والدعاء (الأعراف)" },
    description: {
      en: "Verses glorifying Allah as Lord of the worlds and instructing believers to call upon Him in humility and hope.",
      ar: "آيات تُعظّم ربوبية الله وتُرشد إلى دعائه تضرّعًا وخُفيةً وخوفًا وطمعًا.",
    },
    refs: [{ surah: 7, ayahStart: 54, ayahEnd: 56 }],
    timing: ["anytime", "distress"],
    count: 1,
  },
  {
    slug: "al-musabbihat-openings",
    kind: "azkar",
    title: { en: "Al-Musabbihat openings", ar: "فواتح المسبّحات" },
    description: {
      en: "Opening glorification verses of Al-Hadid, Al-Hashr, As-Saff, Al-Jumu'ah, and At-Taghabun.",
      ar: "آيات التسبيح في مفتتح سور الحديد والحشر والصف والجمعة والتغابن.",
    },
    refs: [
      { surah: 57, ayahStart: 1, ayahEnd: 1 },
      { surah: 59, ayahStart: 1, ayahEnd: 1 },
      { surah: 61, ayahStart: 1, ayahEnd: 1 },
      { surah: 62, ayahStart: 1, ayahEnd: 1 },
      { surah: 64, ayahStart: 1, ayahEnd: 1 },
    ],
    timing: ["before-sleep", "anytime"],
    count: 1,
    countNote: {
      en: "Narrated that the Prophet ﷺ recited the Musabbihat before sleep; scholars differ on the grading of this report (hasan/sahih vs. weak).",
      ar: "ورد في قراءة المسبّحات قبل النوم حديثٌ اختلف العلماء في تصحيحه وتضعيفه (الترمذي ٣٤٠٦ · أبو داود ٥٠٥٧).",
    },
    source: {
      en: "Jami' at-Tirmidhi 3406 · Sunan Abi Dawud 5057",
      ar: "جامع الترمذي ٣٤٠٦ · سنن أبي داود ٥٠٥٧",
    },
    isCombo: true,
  },
  {
    slug: "comfort-pair-duha-sharh",
    kind: "azkar",
    title: { en: "Ad-Duha & Ash-Sharh comfort pair", ar: "سورتا الضحى والشرح للطمأنينة" },
    description: {
      en: "Two short surahs paired together for solace, gratitude, and hope during heavy days.",
      ar: "سورتان قصيرتان تجتمعان على التثبيت والرجاء وشرح الصدر عند ضيق الأيام.",
    },
    refs: [
      { surah: 93, ayahStart: 1, ayahEnd: 11 },
      { surah: 94, ayahStart: 1, ayahEnd: 8 },
    ],
    timing: ["distress", "anytime"],
    count: 1,
    isCombo: true,
  },
  {
    slug: "rabbana-essentials",
    kind: "dua",
    title: { en: "Rabbana essentials", ar: "جوامع أدعية ربنا" },
    description: {
      en: "Ten foundational Rabbana prayers covering guidance, forgiveness, mercy, family, and the Hereafter.",
      ar: "عشرة من أجمع أدعية «ربنا» في القرآن للهداية والمغفرة والرحمة والذرية والآخرة.",
    },
    refs: [
      { surah: 2, ayahStart: 201, ayahEnd: 201 },
      { surah: 2, ayahStart: 286, ayahEnd: 286 },
      { surah: 3, ayahStart: 8, ayahEnd: 8 },
      { surah: 3, ayahStart: 16, ayahEnd: 16 },
      { surah: 7, ayahStart: 23, ayahEnd: 23 },
      { surah: 14, ayahStart: 40, ayahEnd: 41 },
      { surah: 18, ayahStart: 10, ayahEnd: 10 },
      { surah: 25, ayahStart: 74, ayahEnd: 74 },
      { surah: 59, ayahStart: 10, ayahEnd: 10 },
      { surah: 66, ayahStart: 8, ayahEnd: 8 },
    ],
    timing: ["anytime"],
    isCombo: true,
    featured: true,
  },
  {
    slug: "duas-of-the-prophets",
    kind: "dua",
    title: { en: "Duas of the Prophets", ar: "أدعية الأنبياء" },
    description: {
      en: "Prayers of Adam, Nuh, Yusuf, Musa, Ayyub, Yunus, and Sulaiman preserved in the Qur'an.",
      ar: "أدعية آدم ونوح ويوسف وموسى وأيوب ويونس وسليمان عليهم السلام كما وردت في القرآن.",
    },
    refs: [
      { surah: 7, ayahStart: 23, ayahEnd: 23 },
      { surah: 12, ayahStart: 101, ayahEnd: 101 },
      { surah: 20, ayahStart: 25, ayahEnd: 28 },
      { surah: 21, ayahStart: 83, ayahEnd: 83 },
      { surah: 21, ayahStart: 87, ayahEnd: 87 },
      { surah: 27, ayahStart: 19, ayahEnd: 19 },
      { surah: 28, ayahStart: 24, ayahEnd: 24 },
      { surah: 71, ayahStart: 28, ayahEnd: 28 },
    ],
    timing: ["anytime", "distress"],
    isCombo: true,
    featured: true,
  },
  {
    slug: "dua-yunus",
    kind: "dua",
    title: { en: "Dua of Prophet Yunus", ar: "دعاء ذي النون (يونس)" },
    description: {
      en: "La ilaha illa anta subhanaka inni kuntu minaz-zalimin — a prayer of relief in distress.",
      ar: "لا إله إلا أنت سبحانك إني كنت من الظالمين — دعاء الكرب والفرج.",
    },
    refs: [{ surah: 21, ayahStart: 87, ayahEnd: 87 }],
    timing: ["distress", "anytime"],
    count: 1,
    source: {
      en: "Jami' at-Tirmidhi 3505",
      ar: "جامع الترمذي ٣٥٠٥",
    },
  },
  {
    slug: "dua-ayyub",
    kind: "dua",
    title: { en: "Dua of Prophet Ayyub", ar: "دعاء أيوب عليه السلام" },
    description: {
      en: "A humble call to the Most Merciful in illness, exhaustion, or long hardship.",
      ar: "تضرّع لطيف إلى أرحم الراحمين عند المرض وطول البلاء.",
    },
    refs: [{ surah: 21, ayahStart: 83, ayahEnd: 83 }],
    timing: ["distress"],
  },
  {
    slug: "dua-musa-ease",
    kind: "dua",
    title: { en: "Rabbi ishrah li sadri (Ease & clarity)", ar: "رب اشرح لي صدري" },
    description: {
      en: "Prophet Musa's prayer for an open heart, eased task, and clear speech.",
      ar: "دعاء موسى عليه السلام لانشراح الصدر وتيسير الأمر وفصاحة اللسان.",
    },
    refs: [{ surah: 20, ayahStart: 25, ayahEnd: 28 }],
    timing: ["distress", "anytime"],
  },
  {
    slug: "dua-musa-need",
    kind: "dua",
    title: { en: "Dua of Musa for provision & good", ar: "رب إني لما أنزلت إليّ من خير فقير" },
    description: {
      en: "A brief prayer acknowledging complete need for whatever good Allah sends.",
      ar: "دعاء موجز بالافتقار إلى الله وطلب ما ينزله من الخير.",
    },
    refs: [{ surah: 28, ayahStart: 24, ayahEnd: 24 }],
    timing: ["distress", "anytime"],
  },
  {
    slug: "rabbana-atina",
    kind: "dua",
    title: { en: "Rabbana atina (Good in both worlds)", ar: "ربنا آتنا في الدنيا حسنة" },
    description: {
      en: "The most comprehensive Qur'anic supplication, frequently recited by the Prophet ﷺ.",
      ar: "من أجمع الأدعية القرآنية وكان أكثر دعاء النبي ﷺ.",
    },
    refs: [{ surah: 2, ayahStart: 201, ayahEnd: 201 }],
    timing: ["anytime"],
  },
  {
    slug: "rabbana-guidance",
    kind: "dua",
    title: { en: "Guidance & knowledge", ar: "أدعية الهداية والعلم" },
    description: {
      en: "Prayers for the straight path, steadfast hearts, right guidance, and beneficial knowledge.",
      ar: "أدعية الصراط المستقيم وثبات القلوب والرشاد والزيادة في العلم.",
    },
    refs: [
      { surah: 1, ayahStart: 6, ayahEnd: 7 },
      { surah: 3, ayahStart: 8, ayahEnd: 8 },
      { surah: 18, ayahStart: 10, ayahEnd: 10 },
      { surah: 20, ayahStart: 114, ayahEnd: 114 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "duas-forgiveness",
    kind: "dua",
    title: { en: "Forgiveness & mercy", ar: "أدعية المغفرة والرحمة" },
    description: {
      en: "Qur'anic prayers asking Allah to pardon sins, remove malice, and perfect one's light.",
      ar: "أدعية قرآنية لطلب المغفرة والرحمة وتصفية القلوب وإتمام النور.",
    },
    refs: [
      { surah: 7, ayahStart: 23, ayahEnd: 23 },
      { surah: 23, ayahStart: 109, ayahEnd: 109 },
      { surah: 23, ayahStart: 118, ayahEnd: 118 },
      { surah: 59, ayahStart: 10, ayahEnd: 10 },
      { surah: 66, ayahStart: 8, ayahEnd: 8 },
      { surah: 71, ayahStart: 28, ayahEnd: 28 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "duas-parents-family",
    kind: "dua",
    title: { en: "Parents & family", ar: "أدعية الوالدين والذرية" },
    description: {
      en: "Supplications for parents, spouses, righteous children, and households steady in prayer.",
      ar: "أدعية للوالدين والأزواج والذرية الصالحة وإقامة الصلاة في البيوت.",
    },
    refs: [
      { surah: 3, ayahStart: 38, ayahEnd: 38 },
      { surah: 14, ayahStart: 40, ayahEnd: 41 },
      { surah: 17, ayahStart: 24, ayahEnd: 24 },
      { surah: 21, ayahStart: 89, ayahEnd: 89 },
      { surah: 25, ayahStart: 74, ayahEnd: 74 },
      { surah: 46, ayahStart: 15, ayahEnd: 15 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "duas-protection",
    kind: "dua",
    title: { en: "Protection from evil & whispers", ar: "أدعية الاستعاذة والحفظ" },
    description: {
      en: "Qur'anic prayers for reliance and refuge from oppressors and the whispers of devils.",
      ar: "أدعية التوكل والاستعاذة من الظالمين وهمزات الشياطين.",
    },
    refs: [
      { surah: 3, ayahStart: 173, ayahEnd: 173 },
      { surah: 10, ayahStart: 85, ayahEnd: 86 },
      { surah: 23, ayahStart: 97, ayahEnd: 98 },
    ],
    timing: ["distress", "anytime"],
    isCombo: true,
  },
  {
    slug: "duas-travel",
    kind: "dua",
    title: { en: "Travel & blessed arrival", ar: "أدعية السفر والمنزل المبارك" },
    description: {
      en: "Qur'anic verses for boarding a vehicle, sailing, and asking Allah for a blessed arrival.",
      ar: "آيات الركوب في السفر وطلب المباركة عند الوصول.",
    },
    refs: [
      { surah: 11, ayahStart: 41, ayahEnd: 41 },
      { surah: 23, ayahStart: 29, ayahEnd: 29 },
      { surah: 43, ayahStart: 13, ayahEnd: 14 },
    ],
    timing: ["travel"],
    isCombo: true,
  },
  {
    slug: "rabbana-patience-acceptance",
    kind: "dua",
    title: { en: "Acceptance, patience & gratitude", ar: "أدعية القبول والصبر والشكر" },
    description: {
      en: "Prayers for accepted deeds, steadfastness, gratitude for blessings, and company of the righteous.",
      ar: "أدعية قبول الأعمال والثبات وشكر النعمة ومرافقة الصالحين.",
    },
    refs: [
      { surah: 2, ayahStart: 127, ayahEnd: 128 },
      { surah: 2, ayahStart: 250, ayahEnd: 250 },
      { surah: 3, ayahStart: 193, ayahEnd: 194 },
      { surah: 27, ayahStart: 19, ayahEnd: 19 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "rabbana-faith-and-firmness",
    kind: "dua",
    title: { en: "Faith, forgiveness & firm footing", ar: "أدعية الإيمان والثبات والمغفرة" },
    description: {
      en: "Two Rabbana prayers from Aal-i-Imran asking to be recorded among the witnesses and kept firm.",
      ar: "دعاءان من سورة آل عمران لطلب الثبات والمغفرة والكتابة مع الشاهدين.",
    },
    refs: [
      { surah: 3, ayahStart: 53, ayahEnd: 53 },
      { surah: 3, ayahStart: 147, ayahEnd: 147 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "rabbana-justice-and-steadfastness",
    kind: "dua",
    title: { en: "Justice, protection & steadfastness", ar: "أدعية الحق والصبر والثبات (الأعراف)" },
    description: {
      en: "Three Rabbana prayers from Al-A'raf seeking protection from wrongdoing, a just opening, and patience.",
      ar: "ثلاثة أدعية من سورة الأعراف للاستعاذة من القوم الظالمين وطلب الفتح بالحق والصبر.",
    },
    refs: [
      { surah: 7, ayahStart: 47, ayahEnd: 47 },
      { surah: 7, ayahStart: 89, ayahEnd: 89 },
      { surah: 7, ayahStart: 126, ayahEnd: 126 },
    ],
    timing: ["distress", "anytime"],
    isCombo: true,
  },
  {
    slug: "rabbana-refuge-from-hellfire",
    kind: "dua",
    title: { en: "Refuge from the torment of Hellfire", ar: "ربنا اصرف عنا عذاب جهنم" },
    description: {
      en: "The supplication of the servants of the Most Merciful seeking safety from the Fire.",
      ar: "دعاء عباد الرحمن بالاستعاذة من عذاب جهنم.",
    },
    refs: [{ surah: 25, ayahStart: 65, ayahEnd: 66 }],
    timing: ["anytime"],
  },
  {
    slug: "dua-nuh-humility-and-help",
    kind: "dua",
    title: { en: "Prophet Nuh's prayers for humility & help", ar: "أدعية نوح عليه السلام" },
    description: {
      en: "Refuge from asking without knowledge and a brief plea for Allah's support when opposed.",
      ar: "استعاذة من سؤال ما لا علم به ودعاء بطلب النصرة من الله.",
    },
    refs: [
      { surah: 11, ayahStart: 47, ayahEnd: 47 },
      { surah: 23, ayahStart: 26, ayahEnd: 26 },
    ],
    timing: ["distress", "anytime"],
    isCombo: true,
  },
  {
    slug: "dua-ibrahim-safety-and-legacy",
    kind: "dua",
    title: { en: "Prophet Ibrahim — Safety, wisdom & legacy", ar: "أدعية إبراهيم عليه السلام للأمن والحكم" },
    description: {
      en: "Prayers for a peaceful land, freedom from idols, wisdom, good mention, and Paradise.",
      ar: "أدعية الأمن والبعد عن عبادة الأصنام وطلب الحكم ولسان الصدق وجنة النعيم.",
    },
    refs: [
      { surah: 14, ayahStart: 35, ayahEnd: 35 },
      { surah: 14, ayahStart: 38, ayahEnd: 38 },
      { surah: 26, ayahStart: 83, ayahEnd: 85 },
    ],
    timing: ["anytime"],
    isCombo: true,
  },
  {
    slug: "dua-ibrahim-reliance",
    kind: "dua",
    title: { en: "Ibrahim's prayer of total reliance", ar: "ربنا عليك توكلنا وإليك أنبنا" },
    description: {
      en: "Complete trust in Allah and asking not to be made a trial for those who disbelieve.",
      ar: "التوكل الكامل على الله والإنابة إليه والاستعاذة من أن نكون فتنةً للذين كفروا.",
    },
    refs: [{ surah: 60, ayahStart: 4, ayahEnd: 5 }],
    timing: ["distress", "anytime"],
  },
  {
    slug: "dua-blessed-entry-exit",
    kind: "dua",
    title: { en: "Blessed entry & exit", ar: "رب أدخلني مدخل صدق" },
    description: {
      en: "A Qur'anic prayer taught to the Prophet ﷺ for sincere entry, sincere exit, and supporting authority.",
      ar: "دعاء قرآني لصدق المدخل والمخرج وطلب السلطان النصير.",
    },
    refs: [{ surah: 17, ayahStart: 80, ayahEnd: 80 }],
    timing: ["travel", "anytime"],
  },
  {
    slug: "dua-musa-repentance-safety",
    kind: "dua",
    title: { en: "Prophet Musa — Repentance & deliverance", ar: "دعاء موسى بالاستغفار والنجاة" },
    description: {
      en: "Immediate repentance after wronging oneself and asking Allah for rescue from unjust people.",
      ar: "التوبة العاجلة وطلب المغفرة والنجاة من القوم الظالمين.",
    },
    refs: [
      { surah: 28, ayahStart: 16, ayahEnd: 16 },
      { surah: 28, ayahStart: 21, ayahEnd: 21 },
    ],
    timing: ["distress", "anytime"],
    isCombo: true,
  },
];

const SNIPPET_BY_SLUG: ReadonlyMap<string, Snippet> = new Map(
  SNIPPETS.map((snippet) => [snippet.slug, snippet]),
);

export const SNIPPET_SLUG_SEGMENT = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/u;

export function snippetForSlug(slug: string): Snippet | null {
  return SNIPPET_BY_SLUG.get(slug) ?? null;
}
