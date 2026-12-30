import { cssLanguage } from "@codemirror/lang-css";
import { styleTags } from "@lezer/highlight";
import { CSS_TAGS } from "./cssTags";

/** Fallback to CSS grammar in lightweight GitDeck builds without `@codemirror/lang-sass`. */
export const sassParser = cssLanguage.parser.configure({ props: [styleTags(CSS_TAGS)] });
