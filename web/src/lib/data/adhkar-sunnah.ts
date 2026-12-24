import type { SnippetText, SnippetTiming } from "#lib/data/snippets.js";

export type SunnahZikrCategory =
  | "morning-evening"
  | "after-prayer"
  | "sleep-waking"
  | "daily"
  | "home-mosque"
  | "wudu-clothing"
  | "food-drink"
  | "travel-market"
  | "worry-illness"
  | "social-weather";

export interface SunnahZikrStep {
  readonly arabic: string;
  readonly translation: SnippetText;
  readonly count: number;
}

export interface SunnahZikr {
  readonly id: string;
  readonly category: SunnahZikrCategory;
  readonly title: SnippetText;
  readonly arabic: string;
  readonly translation: SnippetText;
  readonly timing: readonly SnippetTiming[];
  readonly count: number;
  readonly countLabel?: SnippetText;
  readonly note?: SnippetText;
  readonly source: SnippetText;
  readonly isCombo?: boolean;
  readonly steps?: readonly SunnahZikrStep[];
}

export const SUNNAH_CATEGORY_LABELS = {
  "morning-evening": { en: "Morning & evening", ar: "أذكار الصباح والمساء" },
  "after-prayer": { en: "After prayer", ar: "أذكار بعد الصلاة" },
  "sleep-waking": { en: "Sleep & waking", ar: "النوم والاستيقاظ" },
  daily: { en: "Daily remembrance", ar: "أذكار اليوم والليلة" },
  "home-mosque": { en: "Home & mosque", ar: "المنزل والمسجد" },
  "wudu-clothing": { en: "Wudu & clothing", ar: "الوضوء واللباس" },
  "food-drink": { en: "Food & drink", ar: "الطعام والشراب" },
  "travel-market": { en: "Travel & market", ar: "السفر والسوق" },
  "worry-illness": { en: "Worry, grief & illness", ar: "الهم والمرض" },
  "social-weather": { en: "Gatherings & weather", ar: "المجلس والطقس" },
} satisfies Readonly<Record<SunnahZikrCategory, SnippetText>>;

export const SUNNAH_CATEGORY_ORDER: readonly SunnahZikrCategory[] = [
  "morning-evening",
  "after-prayer",
  "sleep-waking",
  "daily",
  "home-mosque",
  "wudu-clothing",
  "food-drink",
  "travel-market",
  "worry-illness",
  "social-weather",
];

export const SUNNAH_AZKAR: readonly SunnahZikr[] = [
  {
    id: "sayyid-al-istighfar",
    category: "morning-evening",
    title: { en: "Sayyid al-Istighfar (Master of forgiveness)", ar: "سَيِّدُ الِاسْتِغْفَارِ" },
    arabic:
      "اللَّهُمَّ أَنْتَ رَبِّي، لَا إِلَهَ إِلَّا أَنْتَ، خَلَقْتَنِي وَأَنَا عَبْدُكَ، وَأَنَا عَلَى عَهْدِكَ وَوَعْدِكَ مَا اسْتَطَعْتُ، أَعُوذُ بِكَ مِنْ شَرِّ مَا صَنَعْتُ، أَبُوءُ لَكَ بِنِعْمَتِكَ عَلَيَّ، وَأَبُوءُ لَكَ بِذَنْبِي، فَاغْفِرْ لِي، فَإِنَّهُ لَا يَغْفِرُ الذُّنُوبَ إِلَّا أَنْتَ",
    translation: {
      en: "O Allah, You are my Lord; there is no god worthy of worship except You. You created me and I am Your servant, and I abide by Your covenant and promise as best I can. I seek refuge in You from the evil of what I have done. I acknowledge Your favor upon me and I acknowledge my sin, so forgive me, for none forgives sins except You.",
      ar: "أعظم صيغ الاستغفار، تُقال صباحًا ومساءً بيقين.",
    },
    timing: ["morning-evening"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6306", ar: "صحيح البخاري ٦٣٠٦" },
  },
  {
    id: "raditu-billahi-rabba",
    category: "morning-evening",
    title: { en: "Contentment with Allah", ar: "رَضِيتُ بِاللَّهِ رَبًّا" },
    arabic: "رَضِيتُ بِاللَّهِ رَبًّا، وَبِالْإِسْلَامِ دِينًا، وَبِمُحَمَّدٍ نَبِيًّا",
    translation: {
      en: "I am pleased with Allah as my Lord, with Islam as my religion, and with Muhammad as my Prophet.",
      ar: "إقرار بالرضا بالله ربًّا وبالإسلام دينًا وبمحمد ﷺ نبيًّا.",
    },
    timing: ["morning-evening"],
    count: 3,
    source: { en: "Jami' at-Tirmidhi 3389 · Abu Dawud 5072", ar: "الترمذي ٣٣٨٩ · أبو داود ٥٠٧٢" },
  },
  {
    id: "bismillahilladhi-la-yadurru",
    category: "morning-evening",
    title: { en: "Protection from all harm", ar: "بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ" },
    arabic:
      "بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ فِي الْأَرْضِ وَلَا فِي السَّمَاءِ وَهُوَ السَّمِيعُ الْعَلِيمُ",
    translation: {
      en: "In the Name of Allah, with Whose Name nothing on earth or in heaven can cause harm, and He is the All-Hearing, the All-Knowing.",
      ar: "حرز صباحي ومسائي يقي بإذن الله من الضر المفاجئ.",
    },
    timing: ["morning-evening"],
    count: 3,
    source: { en: "Sunan Abi Dawud 5088 · Tirmidhi 3388", ar: "أبو داود ٥٠٨٨ · الترمذي ٣٣٨٨" },
  },
  {
    id: "allahumma-bika-asbahna",
    category: "morning-evening",
    title: { en: "Entering the morning & evening", ar: "اللَّهُمَّ بِكَ أَصْبَحْنَا" },
    arabic: "اللَّهُمَّ بِكَ أَصْبَحْنَا، وَبِكَ أَمْسَيْنَا، وَبِكَ نَحْيَا، وَبِكَ نَمُوتُ، وَإِلَيْكَ النُّشُورُ",
    translation: {
      en: "O Allah, by You we enter the morning and by You we enter the evening, by You we live and by You we die, and to You is the Resurrection.",
      ar: "في المساء يُقال: «اللهم بك أمسينا وبك أصبحنا... وإليك المصير».",
    },
    timing: ["morning-evening"],
    count: 1,
    note: {
      en: "In the evening swap to: أمسينا / أصبحنا and end with وإليك المصير.",
      ar: "في المساء: «أمسينا / أصبحنا» وتُختم بـ «وإليك المصير».",
    },
    source: { en: "Jami' at-Tirmidhi 3391", ar: "جامع الترمذي ٣٣٩١" },
  },
  {
    id: "asbahna-wa-asbahal-mulku",
    category: "morning-evening",
    title: { en: "Sovereignty belongs to Allah", ar: "أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ" },
    arabic:
      "أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ، وَالْحَمْدُ لِلَّهِ، لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ، رَبِّ أَسْأَلُكَ خَيْرَ مَا فِي هَذَا الْيَوْمِ وَخَيْرَ مَا بَعْدَهُ، وَأَعُوذُ بِكَ مِنْ شَرِّ مَا فِي هَذَا الْيَوْمِ وَشَرِّ مَا بَعْدَهُ، رَبِّ أَعُوذُ بِكَ مِنَ الْكَسَلِ وَسُوءِ الْكِبَرِ، رَبِّ أَعُوذُ بِكَ مِنْ عَذَابٍ فِي النَّارِ وَعَذَابٍ فِي الْقَبْرِ",
    translation: {
      en: "We have entered the morning and the whole sovereignty belongs to Allah, and all praise is for Allah. None deserves worship except Allah alone, without partner. My Lord, I ask You for the good of this day and what follows it, and seek refuge from its evil, laziness, miserable old age, and torment in the Fire and the grave.",
      ar: "في المساء يُستبدل «أصبحنا» بـ «أمسينا» و«هذا اليوم» بـ «هذه الليلة».",
    },
    timing: ["morning-evening"],
    count: 1,
    note: {
      en: "In the evening swap أصبحنا to أمسينا and هذا اليوم to هذه الليلة.",
      ar: "في المساء: «أمسينا وأمسى الملك لله» و«هذه الليلة».",
    },
    source: { en: "Sahih Muslim 2723", ar: "صحيح مسلم ٢٧٢٣" },
  },
  {
    id: "allahumma-afini",
    category: "morning-evening",
    title: { en: "Well-being in body, hearing & sight", ar: "اللَّهُمَّ عَافِنِي فِي بَدَنِي" },
    arabic:
      "اللَّهُمَّ عَافِنِي فِي بَدَنِي، اللَّهُمَّ عَافِنِي فِي سَمْعِي، اللَّهُمَّ عَافِنِي فِي بَصَرِي، لَا إِلَهَ إِلَّا أَنْتَ. اللَّهُمَّ إِنِّي أَعُوذُ بِكَ مِنَ الْكُفْرِ وَالْفَقْرِ، وَأَعُوذُ بِكَ مِنْ عَذَابِ الْقَبْرِ، لَا إِلَهَ إِلَّا أَنْتَ",
    translation: {
      en: "O Allah, grant me health in my body, preserve my hearing and my sight. There is no god worthy of worship but You. O Allah, I seek refuge in You from disbelief, poverty, and punishment in the grave.",
      ar: "دعاء العافية في البدن والسمع والبصر والاستعاذة من الكفر والفقر.",
    },
    timing: ["morning-evening"],
    count: 3,
    source: { en: "Sunan Abi Dawud 5090", ar: "سنن أبي داود ٥٠٩٠" },
  },
  {
    id: "allahumma-innis-aluka-al-afiyah",
    category: "morning-evening",
    title: { en: "Pardon & well-being in both worlds", ar: "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ" },
    arabic:
      "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ فِي الدُّنْيَا وَالْآخِرَةِ، اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَفْوَ وَالْعَافِيَةَ فِي دِينِي وَدُنْيَايَ وَأَهْلِي وَمَالِي، اللَّهُمَّ اسْتُرْ عَوْرَاتِي وَآمِنْ رَوْعَاتِي، اللَّهُمَّ احْفَظْنِي مِنْ بَيْنِ يَدَيَّ وَمِنْ خَلْفِي وَعَنْ يَمِينِي وَعَنْ شِمَالِي وَمِنْ فَوْقِي، وَأَعُوذُ بِعَظَمَتِكَ أَنْ أُغْتَالَ مِنْ تَحْتِي",
    translation: {
      en: "O Allah, I ask You for pardon and well-being in this world and the Hereafter, in my religion, worldly affairs, family, and wealth. Conceal my faults, calm my fears, and guard me from every direction.",
      ar: "من جوامع أدعية الصباح والمساء لطلب العفو والعافية والحفظ من جميع الجهات.",
    },
    timing: ["morning-evening"],
    count: 1,
    source: { en: "Sunan Abi Dawud 5074 · Ibn Majah 3871", ar: "أبو داود ٥٠٧٤ · ابن ماجه ٣٨٧١" },
  },
  {
    id: "ya-hayyu-ya-qayyum",
    category: "morning-evening",
    title: { en: "Seeking relief in Allah's mercy", ar: "يَا حَيُّ يَا قَيُّومُ بِرَحْمَتِكَ أَسْتَغِيثُ" },
    arabic:
      "يَا حَيُّ يَا قَيُّومُ بِرَحْمَتِكَ أَسْتَغِيثُ، أَصْلِحْ لِي شَأْنِي كُلَّهُ، وَلَا تَكِلْنِي إِلَى نَفْسِي طَرْفَةَ عَيْنٍ",
    translation: {
      en: "O Ever-Living, O Sustainer, in Your mercy I seek relief. Set right all of my affairs, and do not leave me to myself even for the blink of an eye.",
      ar: "استغاثة برحمة الله لإصلاح الشأن كله والتبرّؤ من الحول والقوة.",
    },
    timing: ["morning-evening", "distress"],
    count: 1,
    source: { en: "An-Nasa'i al-Kubra · Al-Hakim", ar: "النسائي الكبرى · الحاكم" },
  },
  {
    id: "subhanallahi-wa-bihamdihi-100",
    category: "morning-evening",
    title: { en: "Glorification & praise (100x)", ar: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ" },
    arabic: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ",
    translation: {
      en: "Glory be to Allah and praise be to Him.",
      ar: "تسبيح عظيم الأجر يُقال مائة مرة صباحًا ومساءً.",
    },
    timing: ["morning-evening", "anytime"],
    count: 100,
    source: { en: "Sahih Muslim 2692 · Bukhari 6405", ar: "صحيح مسلم ٢٦٩٢ · البخاري ٦٤٠٥" },
  },
  {
    id: "subhanallahi-adada-khalqihi",
    category: "morning-evening",
    title: { en: "Comprehensive morning tasbih", ar: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ عَدَدَ خَلْقِهِ" },
    arabic:
      "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ، عَدَدَ خَلْقِهِ، وَرِضَا نَفْسِهِ، وَزِنَةَ عَرْشِهِ، وَمِدَادَ كَلِمَاتِهِ",
    translation: {
      en: "Glory be to Allah and praise be to Him, by the multitude of His creation, by His pleasure, by the weight of His Throne, and by the ink of His words.",
      ar: "ذكر صباحي يجمع أضعافًا مضاعفة من التسبيح في كلمات قليلة.",
    },
    timing: ["morning"],
    count: 3,
    source: { en: "Sahih Muslim 2726", ar: "صحيح مسلم ٢٧٢٦" },
  },
  {
    id: "la-ilaha-illallahu-wahdahu",
    category: "morning-evening",
    title: { en: "Declaration of oneness (Tahlil)", ar: "لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ" },
    arabic:
      "لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ",
    translation: {
      en: "There is no god worthy of worship except Allah alone, without partner. To Him belongs all sovereignty and praise, and He is over all things competent.",
      ar: "تهليل التوحيد، يُقال عشر مرات صباحًا ومساءً أو مائة مرة في اليوم.",
    },
    timing: ["morning-evening", "anytime"],
    count: 10,
    countLabel: { en: "10x morning/evening · 100x daily", ar: "١٠ صباحًا ومساءً · ١٠٠ يوميًا" },
    source: { en: "Sahih al-Bukhari 6403 · Muslim 2691, 2693", ar: "البخاري ٦٤٠٣ · مسلم ٢٦٩١" },
  },
  {
    id: "audhu-bikalimatillahit-tammat",
    category: "morning-evening",
    title: { en: "Refuge in Allah's perfect words", ar: "أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ" },
    arabic: "أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ مِنْ شَرِّ مَا خَلَقَ",
    translation: {
      en: "I seek refuge in the perfect words of Allah from the evil of what He has created.",
      ar: "استعاذة مسائية وعند النزول في مكان للحفظ من الشر.",
    },
    timing: ["evening"],
    count: 3,
    source: { en: "Sahih Muslim 2709", ar: "صحيح مسلم ٢٧٠٩" },
  },
  {
    id: "astaghfirullah-after-salah",
    category: "after-prayer",
    title: { en: "Seeking forgiveness after taslim", ar: "أَسْتَغْفِرُ اللَّهَ بَعْدَ الصَّلَاةِ" },
    arabic: "أَسْتَغْفِرُ اللَّهَ",
    translation: {
      en: "I seek the forgiveness of Allah.",
      ar: "أول ما يُقال عقب التسليم من الصلاة المكتوبة.",
    },
    timing: ["after-prayer"],
    count: 3,
    source: { en: "Sahih Muslim 591", ar: "صحيح مسلم ٥٩١" },
  },
  {
    id: "allahumma-antas-salam",
    category: "after-prayer",
    title: { en: "You are Peace", ar: "اللَّهُمَّ أَنْتَ السَّلَامُ" },
    arabic: "اللَّهُمَّ أَنْتَ السَّلَامُ وَمِنْكَ السَّلَامُ، تَبَارَكْتَ ذَا الْجَلَالِ وَالْإِكْرَامِ",
    translation: {
      en: "O Allah, You are Peace and from You comes peace. Blessed are You, O Possessor of majesty and honor.",
      ar: "يُقال بعد الاستغفار ثلاثًا عقب كل صلاة مكتوبة.",
    },
    timing: ["after-prayer"],
    count: 1,
    source: { en: "Sahih Muslim 591", ar: "صحيح مسلم ٥٩١" },
  },
  {
    id: "tasbih-after-salah",
    category: "after-prayer",
    title: { en: "Post-prayer tasbih & closing tahlil", ar: "التَّسْبِيحُ بَعْدَ الصَّلَاةِ" },
    arabic:
      "سُبْحَانَ اللَّهِ (٣٣) · الْحَمْدُ لِلَّهِ (٣٣) · اللَّهُ أَكْبَرُ (٣٣) · لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ (١)",
    translation: {
      en: "Glory be to Allah (33x), praise be to Allah (33x), Allah is the Greatest (33x), completed with the declaration of oneness (1x) to make 100.",
      ar: "تمام المائة عقب كل صلاة مكتوبة.",
    },
    timing: ["after-prayer"],
    count: 100,
    countLabel: { en: "33 / 33 / 33 + 1", ar: "٣٣ / ٣٣ / ٣٣ + ١" },
    isCombo: true,
    steps: [
      { arabic: "سُبْحَانَ اللَّهِ", translation: { en: "Glory be to Allah", ar: "تنزيه الله" }, count: 33 },
      { arabic: "الْحَمْدُ لِلَّهِ", translation: { en: "All praise is for Allah", ar: "الحمد لله" }, count: 33 },
      { arabic: "اللَّهُ أَكْبَرُ", translation: { en: "Allah is the Greatest", ar: "تكبير الله" }, count: 33 },
      {
        arabic: "لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ",
        translation: { en: "None deserves worship except Allah alone", ar: "تمام المائة بالتهليل" },
        count: 1,
      },
    ],
    source: { en: "Sahih Muslim 597", ar: "صحيح مسلم ٥٩٧" },
  },
  {
    id: "allahumma-ainni-ala-dhikrika",
    category: "after-prayer",
    title: { en: "Help me remember You", ar: "اللَّهُمَّ أَعِنِّي عَلَى ذِكْرِكَ" },
    arabic: "اللَّهُمَّ أَعِنِّي عَلَى ذِكْرِكَ وَشُكْرِكَ وَحُسْنِ عِبَادَتِكَ",
    translation: {
      en: "O Allah, help me to remember You, to give thanks to You, and to worship You in the best manner.",
      ar: "وصية نبوية تُقال في دبر كل صلاة مكتوبة.",
    },
    timing: ["after-prayer"],
    count: 1,
    source: { en: "Sunan Abi Dawud 1522", ar: "سنن أبي داود ١٥٢٢" },
  },
  {
    id: "bismika-allahumma-amutu-wa-ahya",
    category: "sleep-waking",
    title: { en: "Before sleeping", ar: "بِاسْمِكَ اللَّهُمَّ أَمُوتُ وَأَحْيَا" },
    arabic: "بِاسْمِكَ اللَّهُمَّ أَمُوتُ وَأَحْيَا",
    translation: {
      en: "In Your Name, O Allah, I die and I live.",
      ar: "دعاء مختصر يُقال عند إرادة النوم.",
    },
    timing: ["before-sleep"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6324", ar: "صحيح البخاري ٦٣٢٤" },
  },
  {
    id: "tasbih-fatimah",
    category: "sleep-waking",
    title: { en: "Tasbih Fatimah (Bedtime)", ar: "تَسْبِيحُ فَاطِمَةَ" },
    arabic: "سُبْحَانَ اللَّهِ (٣٣) · الْحَمْدُ لِلَّهِ (٣٣) · اللَّهُ أَكْبَرُ (٣٤)",
    translation: {
      en: "Glory be to Allah (33x), all praise is due to Allah (33x), Allah is the Greatest (34x).",
      ar: "الذكر الذي علّمه النبي ﷺ لفاطمة وعليّ رضي الله عنهما عند النوم.",
    },
    timing: ["before-sleep"],
    count: 100,
    countLabel: { en: "33 / 33 / 34", ar: "٣٣ / ٣٣ / ٣٤" },
    isCombo: true,
    steps: [
      { arabic: "سُبْحَانَ اللَّهِ", translation: { en: "Glory be to Allah", ar: "تسبيح" }, count: 33 },
      { arabic: "الْحَمْدُ لِلَّهِ", translation: { en: "All praise is for Allah", ar: "تحميد" }, count: 33 },
      { arabic: "اللَّهُ أَكْبَرُ", translation: { en: "Allah is the Greatest", ar: "تكبير" }, count: 34 },
    ],
    source: { en: "Sahih al-Bukhari 6318 · Muslim 2727", ar: "البخاري ٦٣١٨ · مسلم ٢٧٢٧" },
  },
  {
    id: "allahumma-aslamtu-nafsi",
    category: "sleep-waking",
    title: { en: "Submitting oneself before sleep", ar: "اللَّهُمَّ أَسْلَمْتُ نَفْسِي إِلَيْكَ" },
    arabic:
      "اللَّهُمَّ أَسْلَمْتُ نَفْسِي إِلَيْكَ، وَفَوَّضْتُ أَمْرِي إِلَيْكَ، وَأَلْجَأْتُ ظَهْرِي إِلَيْكَ، رَهْبَةً وَرَغْبَةً إِلَيْكَ، لَا مَلْجَأَ وَلَا مَنْجَا مِنْكَ إِلَّا إِلَيْكَ، آمَنْتُ بِكِتَابِكَ الَّذِي أَنْزَلْتَ، وَبِنَبِيِّكَ الَّذِي أَرْسَلْتَ",
    translation: {
      en: "O Allah, I submit myself to You, entrust my affair to You, and rely upon You, in fear of and hope in You. There is no refuge or escape from You except to You. I believe in Your Book which You revealed and in Your Prophet whom You sent.",
      ar: "آخر ما يُقال عند النوم على الشق الأيمن.",
    },
    timing: ["before-sleep"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6311 · Muslim 2710", ar: "البخاري ٦٣١١ · مسلم ٢٧١٠" },
  },
  {
    id: "alhamdulillahilladhi-ahyana",
    category: "sleep-waking",
    title: { en: "Upon waking up", ar: "الْحَمْدُ لِلَّهِ الَّذِي أَحْيَانَا" },
    arabic: "الْحَمْدُ لِلَّهِ الَّذِي أَحْيَانَا بَعْدَ مَا أَمَاتَنَا وَإِلَيْهِ النُّشُورُ",
    translation: {
      en: "All praise is for Allah Who gave us life after causing us to die (sleep), and to Him is the Resurrection.",
      ar: "أول ما يُقال عند الاستيقاظ من النوم.",
    },
    timing: ["upon-waking"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6312", ar: "صحيح البخاري ٦٣١٢" },
  },
  {
    id: "subhanallah-al-azim",
    category: "daily",
    title: { en: "Two words beloved to the Most Merciful", ar: "كَلِمَتَانِ خَفِيفَتَانِ عَلَى اللِّسَانِ" },
    arabic: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ، سُبْحَانَ اللَّهِ الْعَظِيمِ",
    translation: {
      en: "Glory be to Allah and praise be to Him; glory be to Allah, the Supreme.",
      ar: "خفيفتان على اللسان ثقيلتان في الميزان حبيبتان إلى الرحمن.",
    },
    timing: ["anytime"],
    count: 1,
    countLabel: { en: "Open count", ar: "عدد مفتوح" },
    source: { en: "Sahih al-Bukhari 6406 · Muslim 2694", ar: "البخاري ٦٤٠٦ · مسلم ٢٦٩٤" },
  },
  {
    id: "la-hawla-wala-quwwata",
    category: "daily",
    title: { en: "A treasure from Paradise", ar: "لَا حَوْلَ وَلَا قُوَّةَ إِلَّا بِاللَّهِ" },
    arabic: "لَا حَوْلَ وَلَا قُوَّةَ إِلَّا بِاللَّهِ",
    translation: {
      en: "There is no might nor power except through Allah.",
      ar: "كنز من كنوز الجنة، يُستحب الإكثار منها.",
    },
    timing: ["anytime", "distress"],
    count: 1,
    countLabel: { en: "Open count", ar: "عدد مفتوح" },
    source: { en: "Sahih al-Bukhari 6409 · Muslim 2704", ar: "البخاري ٦٤٠٩ · مسلم ٢٧٠٤" },
  },
  {
    id: "salawat-ibrahimiyyah",
    category: "daily",
    title: { en: "Sending blessings upon the Prophet ﷺ", ar: "الصَّلَاةُ الْإِبْرَاهِيمِيَّةُ" },
    arabic:
      "اللَّهُمَّ صَلِّ عَلَى مُحَمَّدٍ وَعَلَى آلِ مُحَمَّدٍ، كَمَا صَلَّيْتَ عَلَى إِبْرَاهِيمَ وَعَلَى آلِ إِبْرَاهِيمَ، إِنَّكَ حَمِيدٌ مَجِيدٌ، اللَّهُمَّ بَارِكْ عَلَى مُحَمَّدٍ وَعَلَى آلِ مُحَمَّدٍ، كَمَا بَارَكْتَ عَلَى إِبْرَاهِيمَ وَعَلَى آلِ إِبْرَاهِيمَ، إِنَّكَ حَمِيدٌ مَجِيدٌ",
    translation: {
      en: "O Allah, send peace and mercy upon Muhammad and the family of Muhammad, as You sent upon Abraham and the family of Abraham; You are Praiseworthy, Glorious. O Allah, bless Muhammad and the family of Muhammad, as You blessed Abraham and the family of Abraham.",
      ar: "يُستحب الإكثار منها في كل وقت وخصوصًا يوم الجمعة.",
    },
    timing: ["anytime", "friday"],
    count: 1,
    countLabel: { en: "Open count · especially Friday", ar: "عدد مفتوح · خاصة يوم الجمعة" },
    source: { en: "Sahih al-Bukhari 3370 · Muslim 408", ar: "البخاري ٣٣٧٠ · مسلم ٤٠٨" },
  },
  {
    id: "astaghfirullaha-wa-atubu-ilayh",
    category: "daily",
    title: { en: "Daily repentance & forgiveness", ar: "أَسْتَغْفِرُ اللَّهَ وَأَتُوبُ إِلَيْهِ" },
    arabic: "أَسْتَغْفِرُ اللَّهَ وَأَتُوبُ إِلَيْهِ",
    translation: {
      en: "I seek forgiveness from Allah and turn to Him in repentance.",
      ar: "استغفار وتوبة يومية مأثورة عن النبي ﷺ.",
    },
    timing: ["anytime"],
    count: 100,
    countLabel: { en: "70–100x daily", ar: "٧٠–١٠٠ مرة يوميًا" },
    source: { en: "Sahih al-Bukhari 6307 · Muslim 2702", ar: "البخاري ٦٣٠٧ · مسلم ٢٧٠٢" },
  },
  {
    id: "entering-home",
    category: "home-mosque",
    title: { en: "Entering the home", ar: "دُعَاءُ دُخُولِ الْمَنْزِلِ" },
    arabic:
      "بِسْمِ اللَّهِ وَلَجْنَا، وَبِسْمِ اللَّهِ خَرَجْنَا، وَعَلَى اللَّهِ رَبِّنَا تَوَكَّلْنَا",
    translation: {
      en: "In the Name of Allah we enter, and in the Name of Allah we leave, and upon Allah, our Lord, we rely.",
      ar: "يُقال عند دخول المنزل ثم يُسلّم على أهله.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Say Bismillah and greet your household with salam; mentioning Allah at entry denies Shaytan lodging for the night (Muslim 2018).",
      ar: "ثم ليُسلّم على أهله؛ وذكر الله عند الدخول يمنع الشيطان من المبيت (مسلم ٢٠١٨).",
    },
    source: { en: "Sunan Abi Dawud 5096 · Sahih Muslim 2018", ar: "أبو داود ٥٠٩٦ · مسلم ٢٠١٨" },
  },
  {
    id: "leaving-home",
    category: "home-mosque",
    title: { en: "Leaving the home", ar: "دُعَاءُ الْخُرُوجِ مِنَ الْمَنْزِلِ" },
    arabic: "بِسْمِ اللَّهِ، تَوَكَّلْتُ عَلَى اللَّهِ، وَلَا حَوْلَ وَلَا قُوَّةَ إِلَّا بِاللَّهِ",
    translation: {
      en: "In the Name of Allah, I place my trust in Allah; there is no might nor power except through Allah.",
      ar: "يُقال عند الخروج من المنزل: يُكفى صاحبه ويُوقى ويُهدى.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 5095 · Tirmidhi 3426", ar: "أبو داود ٥٠٩٥ · الترمذي ٣٤٢٦" },
  },
  {
    id: "entering-mosque",
    category: "home-mosque",
    title: { en: "Entering the mosque", ar: "دُعَاءُ دُخُولِ الْمَسْجِدِ" },
    arabic: "اللَّهُمَّ افْتَحْ لِي أَبْوَابَ رَحْمَتِكَ",
    translation: {
      en: "O Allah, open for me the gates of Your mercy.",
      ar: "يُقال عند دخول المسجد مع تقديم الرجل اليمنى.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Begin with peace and blessings upon the Prophet ﷺ and enter with the right foot.",
      ar: "يُستحب تقديم الرجل اليمنى والصلاة على النبي ﷺ قبل الدعاء.",
    },
    source: { en: "Sahih Muslim 713", ar: "صحيح مسلم ٧١٣" },
  },
  {
    id: "leaving-mosque",
    category: "home-mosque",
    title: { en: "Leaving the mosque", ar: "دُعَاءُ الْخُرُوجِ مِنَ الْمَسْجِدِ" },
    arabic: "اللَّهُمَّ إِنِّي أَسْأَلُكَ مِنْ فَضْلِكَ",
    translation: {
      en: "O Allah, I ask You from Your bounty.",
      ar: "يُقال عند الخروج من المسجد مع تقديم الرجل اليسرى.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Begin with peace and blessings upon the Prophet ﷺ and step out with the left foot.",
      ar: "يُستحب تقديم الرجل اليسرى والصلاة على النبي ﷺ قبل الدعاء.",
    },
    source: { en: "Sahih Muslim 713", ar: "صحيح مسلم ٧١٣" },
  },
  {
    id: "after-adhan",
    category: "home-mosque",
    title: { en: "After the Adhan", ar: "الدُّعَاءُ بَعْدَ الْأَذَانِ" },
    arabic:
      "اللَّهُمَّ رَبَّ هَذِهِ الدَّعْوَةِ التَّامَّةِ، وَالصَّلَاةِ الْقَائِمَةِ، آتِ مُحَمَّدًا الْوَسِيلَةَ وَالْفَضِيلَةَ، وَابْعَثْهُ مَقَامًا مَحْمُودًا الَّذِي وَعَدْتَهُ",
    translation: {
      en: "O Allah, Lord of this perfect call and established prayer, grant Muhammad the means (al-wasilah) and excellence, and raise him to the praised station that You have promised him.",
      ar: "يُقال بعد متابعة المؤذن والصلاة على النبي ﷺ، وتحلّ لقائله شفاعته.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Repeat after the mu'adhdhin and send blessings upon the Prophet ﷺ before reciting this supplication.",
      ar: "يُتابَع المؤذن ثم يُصلّى على النبي ﷺ ثم يُدعى بهذا الدعاء.",
    },
    source: { en: "Sahih al-Bukhari 614", ar: "صحيح البخاري ٦١٤" },
  },
  {
    id: "between-adhan-iqamah",
    category: "home-mosque",
    title: { en: "Between Adhan and Iqamah", ar: "الدُّعَاءُ بَيْنَ الْأَذَانِ وَالْإِقَامَةِ" },
    arabic: "اللَّهُمَّ إِنِّي أَسْأَلُكَ الْعَافِيَةَ فِي الدُّنْيَا وَالْآخِرَةِ",
    translation: {
      en: "O Allah, I ask You for well-being in this world and the Hereafter.",
      ar: "وقت إجابة لا يُردّ فيه الدعاء بين الأذان والإقامة.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Supplication between the Adhan and the Iqamah is not rejected; make personal dua freely alongside asking for al-afiyah.",
      ar: "الدعاء بين الأذان والإقامة لا يُردّ؛ فادعُ بما شئت من خير الدنيا والآخرة.",
    },
    source: { en: "Sunan Abi Dawud 521 · Tirmidhi 212", ar: "أبو داود ٥٢١ · الترمذي ٢١٢" },
  },
  {
    id: "before-wudu",
    category: "wudu-clothing",
    title: { en: "Before Wudu", ar: "التَّسْمِيَةُ قَبْلَ الْوُضُوءِ" },
    arabic: "بِسْمِ اللَّهِ",
    translation: {
      en: "In the Name of Allah.",
      ar: "يُقال عند البدء بالوضوء.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 101 · Tirmidhi 25", ar: "أبو داود ١٠١ · الترمذي ٢٥" },
  },
  {
    id: "after-wudu",
    category: "wudu-clothing",
    title: { en: "After Wudu", ar: "الذِّكْرُ بَعْدَ الْفَرَاغِ مِنَ الْوُضُوءِ" },
    arabic:
      "أَشْهَدُ أَنْ لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، وَأَشْهَدُ أَنَّ مُحَمَّدًا عَبْدُهُ وَرَسُولُهُ. اللَّهُمَّ اجْعَلْنِي مِنَ التَّوَّابِينَ وَاجْعَلْنِي مِنَ الْمُتَطَهِّرِينَ",
    translation: {
      en: "I bear witness that there is no god worthy of worship except Allah alone, without partner, and I bear witness that Muhammad is His servant and Messenger. O Allah, make me among those who turn to You in repentance and make me among those who purify themselves.",
      ar: "يُقال عقب إسباغ الوضوء، فتُفتح لقائله أبواب الجنة الثمانية.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "The shahadah is from Sahih Muslim 234; the concluding addition (التوابين والمتطهرين) is recorded in Tirmidhi 55.",
      ar: "الشهادة في صحيح مسلم ٢٣٤، وزيادة «اللهم اجعلني من التوابين...» في الترمذي ٥٥.",
    },
    source: { en: "Sahih Muslim 234 · Tirmidhi 55", ar: "مسلم ٢٣٤ · الترمذي ٥٥" },
  },
  {
    id: "wearing-new-garment",
    category: "wudu-clothing",
    title: { en: "Putting on a new garment", ar: "دُعَاءُ لُبْسِ الثَّوْبِ الْجَدِيدِ" },
    arabic:
      "اللَّهُمَّ لَكَ الْحَمْدُ أَنْتَ كَسَوْتَنِيهِ، أَسْأَلُكَ مِنْ خَيْرِهِ وَخَيْرِ مَا صُنِعَ لَهُ، وَأَعُوذُ بِكَ مِنْ شَرِّهِ وَشَرِّ مَا صُنِعَ لَهُ",
    translation: {
      en: "O Allah, all praise is for You; You have clothed me with it. I ask You for its good and the good for which it was made, and I seek refuge in You from its evil and the evil for which it was made.",
      ar: "يُقال عند لبس ثوب أو عمامة أو رداء جديد.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 4020 · Tirmidhi 1767", ar: "أبو داود ٤٠٢٠ · الترمذي ١٧٦٧" },
  },
  {
    id: "before-eating",
    category: "food-drink",
    title: { en: "Before eating", ar: "التَّسْمِيَةُ قَبْلَ الطَّعَامِ" },
    arabic: "بِسْمِ اللَّهِ",
    translation: {
      en: "In the Name of Allah.",
      ar: "يُقال عند بدء الأكل مع الأكل باليمين.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sahih al-Bukhari 5376 · Muslim 2022", ar: "البخاري ٥٣٧٦ · مسلم ٢٠٢٢" },
  },
  {
    id: "forgetting-bismillah-eating",
    category: "food-drink",
    title: { en: "If you forget Bismillah before eating", ar: "إِذَا نَسِيَ التَّسْمِيَةَ فِي أَوَّلِ الطَّعَامِ" },
    arabic: "بِسْمِ اللَّهِ فِي أَوَّلِهِ وَآخِرِهِ",
    translation: {
      en: "In the Name of Allah at its beginning and its end.",
      ar: "يُقال متى تذكّر التسمية أثناء الطعام.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 3767 · Tirmidhi 1858", ar: "أبو داود ٣٧٦٧ · الترمذي ١٨٥٨" },
  },
  {
    id: "after-eating",
    category: "food-drink",
    title: { en: "After eating", ar: "الدُّعَاءُ بَعْدَ الطَّعَامِ" },
    arabic:
      "الْحَمْدُ لِلَّهِ الَّذِي أَطْعَمَنِي هَذَا، وَرَزَقَنِيهِ مِنْ غَيْرِ حَوْلٍ مِنِّي وَلَا قُوَّةٍ",
    translation: {
      en: "All praise is for Allah Who has fed me this and provided it for me without any might or power from myself.",
      ar: "يُقال عند الفراغ من الطعام شكرًا لله.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 4023 · Tirmidhi 3458", ar: "أبو داود ٤٠٢٣ · الترمذي ٣٤٥٨" },
  },
  {
    id: "breaking-fast",
    category: "food-drink",
    title: { en: "Upon breaking the fast (Iftar)", ar: "الدُّعَاءُ عِنْدَ الْإِفْطَارِ" },
    arabic: "ذَهَبَ الظَّمَأُ، وَابْتَلَّتِ الْعُرُوقُ، وَثَبَتَ الْأَجْرُ إِنْ شَاءَ اللَّهُ",
    translation: {
      en: "Thirst has gone, the veins are moistened, and the reward is confirmed, if Allah wills.",
      ar: "يُقال عقب الإفطار عند ذهاب الظمأ.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sunan Abi Dawud 2357", ar: "سنن أبي داود ٢٣٥٧" },
  },
  {
    id: "travel-dua",
    category: "travel-market",
    title: { en: "Travel supplication", ar: "دُعَاءُ السَّفَرِ" },
    arabic:
      "اللَّهُ أَكْبَرُ، اللَّهُ أَكْبَرُ، اللَّهُ أَكْبَرُ. سُبْحَانَ الَّذِي سَخَّرَ لَنَا هَذَا وَمَا كُنَّا لَهُ مُقْرِنِينَ، وَإِنَّا إِلَى رَبِّنَا لَمُنْقَلِبُونَ. اللَّهُمَّ إِنَّا نَسْأَلُكَ فِي سَفَرِنَا هَذَا الْبِرَّ وَالتَّقْوَى، وَمِنَ الْعَمَلِ مَا تَرْضَى، اللَّهُمَّ هَوِّنْ عَلَيْنَا سَفَرَنَا هَذَا وَاطْوِ عَنَّا بُعْدَهُ، اللَّهُمَّ أَنْتَ الصَّاحِبُ فِي السَّفَرِ وَالْخَلِيفَةُ فِي الْأَهْلِ، اللَّهُمَّ إِنِّي أَعُوذُ بِكَ مِنْ وَعْثَاءِ السَّفَرِ، وَكَآبَةِ الْمَنْظَرِ، وَسُوءِ الْمُنْقَلَبِ فِي الْمَالِ وَالْأَهْلِ",
    translation: {
      en: "Allah is the Greatest (3x). Glory be to Him Who subjected this to us, for we could not have done so, and to our Lord we will return. O Allah, we ask You on this journey for righteousness, piety, and deeds pleasing to You. Make this journey easy for us and shorten its distance. You are our Companion in travel and Guardian over our family. I seek refuge in You from the hardships of travel, dismal sights, and an evil return in wealth and family.",
      ar: "يُقال عند ركوب الدابة أو المركبة قاصدًا السفر، وفي الرجوع يُزاد: «آيبون تائبون عابدون لربنا حامدون».",
    },
    timing: ["travel"],
    count: 1,
    note: {
      en: "When returning home, recite the same words and add: آيبون، تائبون، عابدون، لربنا حامدون.",
      ar: "وعند الرجوع يُزاد: «آيِبُونَ، تَائِبُونَ، عَابِدُونَ، لِرَبِّنَا حَامِدُونَ».",
    },
    source: { en: "Sahih Muslim 1342", ar: "صحيح مسلم ١٣٤٢" },
  },
  {
    id: "entering-market",
    category: "travel-market",
    title: { en: "Entering the market", ar: "دُعَاءُ دُخُولِ السُّوقِ" },
    arabic:
      "لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ، لَهُ الْمُلْكُ وَلَهُ الْحَمْدُ، يُحْيِي وَيُمِيتُ وَهُوَ حَيٌّ لَا يَمُوتُ، بِيَدِهِ الْخَيْرُ وَهُوَ عَلَى كُلِّ شَيْءٍ قَدِيرٌ",
    translation: {
      en: "There is no god worthy of worship except Allah alone, without partner. To Him belongs all sovereignty and praise; He gives life and causes death, and He is Ever-Living and does not die. In His hand is all good, and He is over all things competent.",
      ar: "ذكر عظيم الفضل يُقال عند دخول السوق.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Jami' at-Tirmidhi 3428 · Ibn Majah 2235", ar: "الترمذي ٣٤٢٨ · ابن ماجه ٢٢٣٥" },
  },
  {
    id: "anxiety-and-grief-hamm",
    category: "worry-illness",
    title: { en: "Refuge from worry, grief & debt", ar: "الِاسْتِعَاذَةُ مِنَ الْهَمِّ وَالْحَزَنِ" },
    arabic:
      "اللَّهُمَّ إِنِّي أَعُوذُ بِكَ مِنَ الْهَمِّ وَالْحَزَنِ، وَالْعَجْزِ وَالْكَسَلِ، وَالْبُخْلِ وَالْجُبْنِ، وَضَلَعِ الدَّيْنِ وَغَلَبَةِ الرِّجَالِ",
    translation: {
      en: "O Allah, I seek refuge in You from worry and grief, from incapacity and laziness, from miserliness and cowardice, and from being burdened by debt and overpowered by men.",
      ar: "دعاء نبوي جامع يُقال كثيرًا عند الهم والدَّين وضيق الصدر.",
    },
    timing: ["distress", "anytime"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6369", ar: "صحيح البخاري ٦٣٦٩" },
  },
  {
    id: "anxiety-and-grief-abduka",
    category: "worry-illness",
    title: { en: "Dua for deep sadness & anxiety", ar: "اللَّهُمَّ إِنِّي عَبْدُكَ ابْنُ عَبْدِكَ" },
    arabic:
      "اللَّهُمَّ إِنِّي عَبْدُكَ ابْنُ عَبْدِكَ ابْنُ أَمَتِكَ، نَاصِيَتِي بِيَدِكَ، مَاضٍ فِيَّ حُكْمُكَ، عَدْلٌ فِيَّ قَضَاؤُكَ، أَسْأَلُكَ بِكُلِّ اسْمٍ هُوَ لَكَ، سَمَّيْتَ بِهِ نَفْسَكَ، أَوْ أَنْزَلْتَهُ فِي كِتَابِكَ، أَوْ عَلَّمْتَهُ أَحَدًا مِنْ خَلْقِكَ، أَوِ اسْتَأْثَرْتَ بِهِ فِي عِلْمِ الْغَيْبِ عِنْدَكَ، أَنْ تَجْعَلَ الْقُرْآنَ رَبِيعَ قَلْبِي، وَنُورَ صَدْرِي، وَجَلَاءَ حُزْنِي، وَذَهَابَ هَمِّي",
    translation: {
      en: "O Allah, I am Your servant, son of Your servant, son of Your maidservant. My forelock is in Your hand; Your command over me is forever executed and Your decree over me is just. I ask You by every Name belonging to You—which You named Yourself, revealed in Your Book, taught any of Your creation, or kept in the knowledge of the unseen—to make the Qur'an the spring of my heart, the light of my chest, the banisher of my sadness, and the reliever of my anxiety.",
      ar: "ما أصاب أحدًا همّ ولا حزن فقاله إلا أذهب الله همّه وحزنه وأبدله مكانه فرحًا.",
    },
    timing: ["distress"],
    count: 1,
    source: { en: "Musnad Ahmad 3712 · Sahih Ibn Hibban 972", ar: "مسند أحمد ٣٧١٢ · صحيح ابن حبان ٩٧٢" },
  },
  {
    id: "dua-for-distress",
    category: "worry-illness",
    title: { en: "Dua for severe distress (al-Karb)", ar: "دُعَاءُ الْكَرْبِ" },
    arabic:
      "لَا إِلَهَ إِلَّا اللَّهُ الْعَظِيمُ الْحَلِيمُ، لَا إِلَهَ إِلَّا اللَّهُ رَبُّ الْعَرْشِ الْعَظِيمِ، لَا إِلَهَ إِلَّا اللَّهُ رَبُّ السَّمَاوَاتِ وَرَبُّ الْأَرْضِ وَرَبُّ الْعَرْشِ الْكَرِيمِ",
    translation: {
      en: "There is no god worthy of worship except Allah, the Supreme, the Forbearing. There is no god worthy of worship except Allah, Lord of the Mighty Throne. There is no god worthy of worship except Allah, Lord of the heavens, Lord of the earth, and Lord of the Noble Throne.",
      ar: "كان النبي ﷺ يدعو بهذا الدعاء عند الكرب.",
    },
    timing: ["distress"],
    count: 1,
    source: { en: "Sahih al-Bukhari 6346 · Muslim 2730", ar: "البخاري ٦٣٤٦ · مسلم ٢٧٣٠" },
  },
  {
    id: "visiting-the-sick",
    category: "worry-illness",
    title: { en: "Visiting the sick", ar: "الدُّعَاءُ عِنْدَ عِيَادَةِ الْمَرِيضِ" },
    arabic: "لَا بَأْسَ، طَهُورٌ إِنْ شَاءَ اللَّهُ",
    translation: {
      en: "No harm; it is a purification (from sins), if Allah wills.",
      ar: "كلمة طيبة يُواسى بها المريض عند زيارته.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sahih al-Bukhari 3616", ar: "صحيح البخاري ٣٦١٦" },
  },
  {
    id: "placing-hand-on-pain",
    category: "worry-illness",
    title: { en: "Placing the hand on pain", ar: "وَضْعُ الْيَدِ عَلَى مَوْضِعِ الْأَلَمِ" },
    arabic: "بِسْمِ اللَّهِ (٣) · أَعُوذُ بِاللَّهِ وَقُدْرَتِهِ مِنْ شَرِّ مَا أَجِدُ وَأُحَاذِرُ (٧)",
    translation: {
      en: "Say Bismillah (3x), then: I seek refuge in Allah and His power from the evil of what I feel and fear (7x).",
      ar: "تضع يدك على الذي يألم من جسدك وتقول «بسم الله» ثلاثًا ثم الاستعاذة سبع مرات.",
    },
    timing: ["distress", "anytime"],
    count: 7,
    countLabel: { en: "3x Bismillah + 7x refuge", ar: "٣ بسم الله + ٧ استعاذة" },
    isCombo: true,
    steps: [
      { arabic: "بِسْمِ اللَّهِ", translation: { en: "In the Name of Allah", ar: "التسمية" }, count: 3 },
      {
        arabic: "أَعُوذُ بِاللَّهِ وَقُدْرَتِهِ مِنْ شَرِّ مَا أَجِدُ وَأُحَاذِرُ",
        translation: {
          en: "I seek refuge in Allah and His power from the evil of what I feel and fear",
          ar: "الاستعاذة بالله وقدرته من شر الألم",
        },
        count: 7,
      },
    ],
    source: { en: "Sahih Muslim 2202", ar: "صحيح مسلم ٢٢٠٢" },
  },
  {
    id: "kaffarat-al-majlis",
    category: "social-weather",
    title: { en: "Closing a gathering (Kaffarat al-Majlis)", ar: "كَفَّارَةُ الْمَجْلِسِ" },
    arabic:
      "سُبْحَانَكَ اللَّهُمَّ وَبِحَمْدِكَ، أَشْهَدُ أَنْ لَا إِلَهَ إِلَّا أَنْتَ، أَسْتَغْفِرُكَ وَأَتُوبُ إِلَيْكَ",
    translation: {
      en: "Glory be to You, O Allah, and praise be to You. I bear witness that there is no god worthy of worship except You; I seek Your forgiveness and turn to You in repentance.",
      ar: "يُقال في ختام المجلس فيُكفّر ما كان فيه.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Jami' at-Tirmidhi 3433 · Abu Dawud 4858", ar: "الترمذي ٣٤٣٣ · أبو داود ٤٨٥٨" },
  },
  {
    id: "sneezing-and-response",
    category: "social-weather",
    title: { en: "Sneezing & response etiquette", ar: "أَذْكَارُ الْعُطَاسِ وَتَشْمِيتُ الْعَاطِسِ" },
    arabic:
      "الْحَمْدُ لِلَّهِ · يَرْحَمُكَ اللَّهُ · يَهْدِيكُمُ اللَّهُ وَيُصْلِحُ بَالَكُمْ",
    translation: {
      en: "The sneezer says: All praise is for Allah. The listener replies: May Allah have mercy on you. The sneezer responds: May Allah guide you and set your affairs right.",
      ar: "آداب العطاس الثلاثة المتبادلة بين العاطس والسامع.",
    },
    timing: ["anytime"],
    count: 3,
    countLabel: { en: "3-step exchange", ar: "٣ خطوات متبادلة" },
    isCombo: true,
    steps: [
      {
        arabic: "الْحَمْدُ لِلَّهِ",
        translation: { en: "Sneezer: All praise is for Allah", ar: "العاطس: الحمد لله" },
        count: 1,
      },
      {
        arabic: "يَرْحَمُكَ اللَّهُ",
        translation: { en: "Listener: May Allah have mercy on you", ar: "السامع: يرحمك الله" },
        count: 1,
      },
      {
        arabic: "يَهْدِيكُمُ اللَّهُ وَيُصْلِحُ بَالَكُمْ",
        translation: {
          en: "Sneezer: May Allah guide you and set your affairs right",
          ar: "العاطس: يهديكم الله ويصلح بالكم",
        },
        count: 1,
      },
    ],
    source: { en: "Sahih al-Bukhari 6224", ar: "صحيح البخاري ٦٢٢٤" },
  },
  {
    id: "when-it-rains",
    category: "social-weather",
    title: { en: "When it rains", ar: "الدُّعَاءُ عِنْدَ نُزُولِ الْمَطَرِ" },
    arabic: "اللَّهُمَّ صَيِّبًا نَافِعًا",
    translation: {
      en: "O Allah, make it a beneficial rain.",
      ar: "يُقال عند رؤية المطر ونزوله.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sahih al-Bukhari 1032", ar: "صحيح البخاري ١٠٣٢" },
  },
  {
    id: "when-hearing-thunder",
    category: "social-weather",
    title: { en: "When hearing thunder", ar: "الدُّعَاءُ عِنْدَ سَمَاعِ الرَّعْدِ" },
    arabic: "سُبْحَانَ الَّذِي يُسَبِّحُ الرَّعْدُ بِحَمْدِهِ وَالْمَلَائِكَةُ مِنْ خِيفَتِهِ",
    translation: {
      en: "Glory be to Him Whom the thunder glorifies with His praise, and so do the angels in awe of Him.",
      ar: "كان عبد الله بن الزبير رضي الله عنهما إذا سمع الرعد ترك الحديث وقاله.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Al-Adab al-Mufrad 723 · Muwatta Malik", ar: "الأدب المفرد ٧٢٣ · موطأ مالك" },
  },
  {
    id: "when-wind-blows",
    category: "social-weather",
    title: { en: "When the wind blows", ar: "الدُّعَاءُ عِنْدَ هُبُوبِ الرِّيحِ" },
    arabic:
      "اللَّهُمَّ إِنِّي أَسْأَلُكَ خَيْرَهَا، وَخَيْرَ مَا فِيهَا، وَخَيْرَ مَا أُرْسِلَتْ بِهِ، وَأَعُوذُ بِكَ مِنْ شَرِّهَا، وَشَرِّ مَا فِيهَا، وَشَرِّ مَا أُرْسِلَتْ بِهِ",
    translation: {
      en: "O Allah, I ask You for its good, the good within it, and the good with which it was sent; and I seek refuge in You from its evil, the evil within it, and the evil with which it was sent.",
      ar: "دعاء النبي ﷺ إذا عصفت الريح.",
    },
    timing: ["anytime"],
    count: 1,
    source: { en: "Sahih Muslim 899", ar: "صحيح مسلم ٨٩٩" },
  },
  {
    id: "seeing-someone-afflicted",
    category: "social-weather",
    title: { en: "Seeing someone afflicted", ar: "عِنْدَ رُؤْيَةِ مُبْتَلًى" },
    arabic:
      "الْحَمْدُ لِلَّهِ الَّذِي عَافَانِي مِمَّا ابْتَلَاكَ بِهِ، وَفَضَّلَنِي عَلَى كَثِيرٍ مِمَّنْ خَلَقَ تَفْضِيلًا",
    translation: {
      en: "All praise is for Allah Who has spared me from what He has afflicted you with, and favored me greatly over many of His creation.",
      ar: "يُقال سرًّا في النفس دون أن يسمعه المبتلى، شكرًا لله على العافية.",
    },
    timing: ["anytime"],
    count: 1,
    note: {
      en: "Recite silently to yourself out of kindness so the afflicted person does not hear it.",
      ar: "يُقال سرًّا من غير إسماع المبتلى مراعاةً لمشاعره.",
    },
    source: { en: "Jami' at-Tirmidhi 3431 · 3432", ar: "جامع الترمذي ٣٤٣١ · ٣٤٣٢" },
  },
];
