import { LanguageSupport, StreamLanguage } from "@codemirror/language";
import { htmlLanguage } from "@codemirror/lang-html";

const JINJA_COMMENT = { block: { open: "{#", close: "#}" } };

const plainText = new LanguageSupport(
  StreamLanguage.define({
    name: "jinja-text",
    token(stream) {
      stream.skipToEnd();
      return null;
    },
  }),
);

/** Fallback without `@codemirror/lang-jinja` in lightweight GitDeck builds. */
export function jinja(): LanguageSupport {
  return new LanguageSupport(plainText.language, [
    plainText.language.data.of({ commentTokens: JINJA_COMMENT }),
  ]);
}

export function jinjaHtml(): LanguageSupport {
  return new LanguageSupport(htmlLanguage, [
    htmlLanguage.data.of({ commentTokens: JINJA_COMMENT }),
  ]);
}
