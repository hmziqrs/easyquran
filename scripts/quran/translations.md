# Quran Translations — Status, Blocklist & Roadmap

Single source of truth for EasyQuran's translation catalogue, exclusions, missing sources, and permission requests.

*Updated: 2026-12-20*

---

## What's Done

- **Local catalogue:** **378** full-verse translations (`web/src/lib/data/translations.json`: Tanzil 115, QuranEnc 75, QUL 188) · **2** Arabic tafsirs · **8** word-by-word (WBW) languages, development only.
- **Ahmadi / Qadiyani audit:** All 378 local translations audited — **0** Ahmadi/Qadiyani entries found.
- **DMCA page:** Added `/dmca` (`web/src/routes/(marketing)/dmca/+page.svelte`) directing takedowns to `hello@easyquran.fyi`, linked in site footer, sitemap, router params, and i18n.
- **Email cleanup:** Removed all other published email addresses from the site (`privacy@`, `legal@`, `hello@` outside `/dmca`, `contact/+page.svelte` `mailto:`, JSON-LD `contactPoint.email`).
- **Checks:** `bun run check` and `bun run lint` in `web/` pass with **0 errors, 0 warnings**.

---

## What's Left

### 1. Quick Open Wins (no permission blocker)
| Source | ID / Code | Language | Notes |
|---|---|---|---|
| **QuranEnc API** | `georgian_rwwad` | Georgian (`ka`) | New language |
| **QuranEnc API** | `bengali_rwwad` | Bengali (`bn`) | Rowwad Translation Center |
| **QuranEnc API** | `oromo_rwwad` | Oromo (`om`) | Rowwad Translation Center |
| **Quran.com API v4** | `ce`, `se`, `ka` | Chechen, Northern Sami, Georgian | New languages — verify resource metadata |

### 2. Copyrighted / Permission-Needed Translations
| Translator & Title | Publisher | Contact | Status |
|---|---|---|---|
| **Mufti Taqi Usmani** — *Asan Tarjuma-e-Quran* (Urdu) & *Meanings of the Noble Quran* (English) | Maktaba Ma'ariful Quran / Jamia Darul Uloom Karachi | `info@darululoomkarachi.edu.pk` · `support@maktabadarululoom.com` · `info@quranicpublisher.org` | English already in QUL (`qul.r84.en-taqi-usmani`); Urdu missing locally |
| **Dr. Mustafa Khattab** — *The Clear Quran* (English) | Al-Furqaan / Book of Signs Foundation | `info@furqaan.com` · `tcqapps@furqaan.org` · [theclearquran.org/contact-us](https://theclearquran.org/contact-us/) | Missing locally (in QuranWBW `r131` & `fawazahmed0`) |
| **Prof. M.A.S. Abdel Haleem** — *The Qur'an* (English) | Oxford University Press | `academic.permissions@oup.com` · `translation.rights@oup.com` | Missing locally |
| **Aisha Bewley** — *The Noble Qur'an* (English) | Diwan Press | `info@diwanpress.com` | Missing locally |
| **Seyyed Hossein Nasr et al.** — *The Study Quran* (English) | HarperOne (HarperCollins) | [permissions.harpercollins.com](https://permissions.harpercollins.com/) | Portal only |
| **Ali Ünal** — *Annotated Interpretation* (English) | Tughra Books | [tughrabooks.com/contact](https://tughrabooks.com/contact/) | Missing locally |
| **Safi Kaskas** — *Quran with References to the Bible* (English) | IQRA' / Bridges of Reconciliation | [iqra.study](https://iqra.study) · [kaskas.com](https://kaskas.com) | Missing locally |
| **Pir Karam Shah Al-Azhari** — *Zia-ul-Quran* (Urdu) | Zia-ul-Quran Publications, Lahore | `ziaulquranlahore@gmail.com` | Missing locally |
| **IDM Southern Africa** — Afrikaans, Chichewa, Sotho, Xhosa, Zulu | Islamic Dawah Movement of Southern Africa | `dawah@idmsa.org` · [idmsa.org](https://idmsa.org) | In `fawazahmed0` |
| **Goodword Books / CPS Global** — Punjabi, Filipino, French, Hebrew, Chinese (Trad.) | CPS Global | `info@cpsglobal.org` · `info@goodwordbooks.com` | In `fawazahmed0` |
| **Quran MMSY** — Burmese (3 editions) | Myanmar Muslim Students & Youths | `naingtunwin@gmail.com` | In `fawazahmed0` |
| **AlQuranTranslation.com** — Danish, Esperanto, Latin, Slovak, Czech, Romanian, Ukrainian | AlQuranTranslation.com | `admin@alqurantranslations.com` | In `fawazahmed0` |
| **DailyAyat.com** — Urdu (Mahmood Ul Hassan, Karam Shah Al-Azhari) | DailyAyat | [dailyayat.com](https://dailyayat.com) contact form | In `fawazahmed0` |

### Footnotes
QUL and QuranEnc footnotes ship in a sidecar (see [README.md](./README.md)). QuranEnc notes whose verses carry no `[n]` marker are served too and show under the verse's Notes button. QUL markers with no note on QUL are listed in `coverage.json`.

### 3. Separate Data Pipelines (not full-verse translations)
- **Word-by-Word (WBW):**
  - Quran.com API v4: **8 languages** (`en`, `ur`, `bn`, `hi`, `id`, `fa`, `ta`, `tr`), built locally. **Licence unverified:** off in production and never uploaded to R2. Build: `bun scripts/quran/mirror-words.ts && bun scripts/quran/build-words.ts --force` writes `db/quran/words/<source-id>.sqlite` and prints the alignment report.
  - Words the API has no text for in that language (it answers in English, which is dropped): `hi` 6,907 · `tr` 6,890 · `ta` 15,971 · `fa` 1.
  - QuranWBW (`marwan/quranwbw`): **15 languages** (static JSON).
  - QUL (`qul.tarteel.ai`): SQLite/JSON WBW + morphology + roots.
  - Corpus Quran (`corpus.quran.com`): English WBW + syntax treebank (GNU GPL, attribution + backlink).
- **Tafsirs:** `spa5k/tafsir_api` has **61 tafsirs** (vs. our 2 Arabic tafsirs), 0 blocklist hits.

### 4. Cleanup / Optional Vetting
- Normalize duplicate display names in `web/src/lib/data/translations.json` (e.g. `Khmer` / `Central Khmer`, `Azeri` / `Azerbaijani`, `Uyghur` / `Uighur, Uyghur`).
- `fawazahmed0/quran-api` has **137 primary editions** not author-matched locally (15 missing languages: Achinese, Afrikaans, Burmese, Catalan, Danish, Esperanto, Hungarian, Iranun, Javanese*, Kendayan*, Kurmanji*, Latin, Slovak, Sotho, Xhosa — `*` = unattributed, hold). Vet individually before importing; never bulk-import.

---

## Permanent Blocklist (Qadiani & Lahori Ahmadiyya)

Never include any translation, tafsir, or source from:

- **Qadiani Ahmadiyya:** Maulvi Sher Ali, Sir Muhammad Zafrulla Khan, Malik Ghulam Farid, Amatul Rahman & Abdul Mannan Omar, Mirza Bashir-ud-Din Mahmud Ahmad (*Tafseer-e-Kabir* / *Sagheer*), Mirza Tahir Ahmad, Faruq Şerif (German), Sheikh Antonio Martínez (Spanish), Sufi Otaru (Dutch), Shams Adeen Ahmed (Italian), IIP Russian/Chinese/Swahili editions.
  - *Domains / publishers:* `alislam.org`, Islam International Publications (IIP), Raqeem Press, Nazarat Nashr-o-Ishaat, Lajna Ima'illah, Der Islam (Frankfurt).
- **Lahori Ahmadiyya (AAIIL):** Maulana Muhammad Ali (1874–1951 — English *The Holy Quran*, Urdu *Bayan-ul-Quran*), Maulana Sadr-ud-Din (German), Dr. Alexander Sadetsky (Russian), R. Soedewo (Indonesian/Javanese), AAIIL Dutch editions.
  - *Domains / publishers:* `aaiil.org`, `muslim.org`, `alahmadiyya.org`, `gloqur.de`, Dar-ul-Kutub Islamia.
- **Flagged aggregators / slugs:** `faisalill/quran_db`, `GregoryMorse/IslamSource` (`en-maulana_ali`), `en.sherali`, `edition: "ahmadiyya"`.
- **Also skip / review doctrinally:** `eng-themonotheistgr`, `tur-edipyuksel` (Quranist), `tur-iskenderalimihr`, `eng-georgesale`, `eng-njdawood`, all `*-unknown` entries.
- **Name collisions (allowed — do NOT false-reject):** Dr. Israr Ahmad's *Bayan-ul-Quran* (`qul.r158.bayan-ul-quran`), Imam al-Razi's *Tafsir al-Kabir*. Substring false positives seen locally: `al-Omari`, `Omar Sharif`, `Bashir Missouri`, `Amir Zaidan`.

**Before importing any new translator:** verify identity & publisher against this list, reject anonymous entries, verify 6,236 verses, and spot-check `33:40`, `3:55`, and `4:157-159`.

---

## Permission Email Template

```text
Subject: Permission Request for Non-Commercial Use of [Translation Title] on EasyQuran.fyi

Assalamu Alaikum wa Rahmatullahi wa Barakatuh,

I am writing on behalf of EasyQuran (https://easyquran.fyi), a free, ad-free,
non-commercial Qur'an reading website with no paid tier.

We would be honored to include [Translator Name]'s [Language] translation
("[Translation Title]") with full attribution, author/publisher credit, and a
direct link back to your official website/publication.

If you are able to grant permission for non-commercial digital display (or
let us know any specific terms or editions you prefer), we would be grateful
to follow them. If you ever wish to have a source removed or updated, our
takedown contact is also published at https://easyquran.fyi/dmca.

JazakAllahu Khayran for your time and service to the Qur'an.

Best regards,
[Your Name]
EasyQuran — https://easyquran.fyi
```
