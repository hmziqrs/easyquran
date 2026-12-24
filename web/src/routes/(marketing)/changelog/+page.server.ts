import { changelogPage } from "@hmziqrs/brand-core/changelog";

import markdown from "../../../../../CHANGELOG.md?raw";

export const load = () => ({ changelog: changelogPage(markdown) });
