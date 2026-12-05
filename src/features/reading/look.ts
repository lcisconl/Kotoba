import type { AnalyzedToken, Analysis, JlptLevel, Sentence } from '@/api/types';
import { JLPT_LEVELS } from '@/api/types';
import type { TokenPalette } from '@/theme';

/** How a chunk is marked in the reading view and on image overlays. */
export type TokenLook = 'new' | 'newFaint' | 'learning' | 'plain';

export function levelIndex(level: JlptLevel): number {
  return JLPT_LEVELS.indexOf(level);
}

/**
 * Unknown words are highlighted; when the user set `myLevel`, unknown words easier than that
 * level (and proper nouns) are only faintly marked. Learning words get the blue style; known and
 * ignored words, and non-clickable tokens, are plain.
 */
export function tokenLook(token: AnalyzedToken, myLevel: JlptLevel | null): TokenLook {
  if (!token.clickable) return 'plain';
  if (token.status === 'learning') return 'learning';
  if (token.status === 'known' || token.status === 'ignored') return 'plain';
  if (token.proper) return 'newFaint';
  if (myLevel && token.level && levelIndex(token.level) < levelIndex(myLevel)) return 'newFaint';
  return 'new';
}

export function overlayFill(look: TokenLook, palette: TokenPalette): string | null {
  switch (look) {
    case 'new':
      return palette.newOverlay;
    case 'newFaint':
      return palette.newFaintOverlay;
    case 'learning':
      return palette.learningOverlay;
    case 'plain':
      return null;
  }
}

/** Stable key of a token within its source text. */
export function tokenKey(token: AnalyzedToken): string {
  return `${token.start}:${token.end}`;
}

export type Paragraph = { key: string; sentences: Sentence[]; continued: boolean };

/** Paragraph chunks longer than this are split at sentence boundaries (list virtualization). */
const MAX_PARAGRAPH_CHARS = 400;

/**
 * Groups sentences into paragraphs: a paragraph ends where the source text has a line break
 * after a sentence. Very long paragraphs are cut into several list items.
 */
export function buildParagraphs(analysis: Analysis): Paragraph[] {
  const out: Paragraph[] = [];
  const { sentences, text } = analysis;
  let current: Sentence[] = [];
  let chars = 0;
  let continued = false;
  for (let i = 0; i < sentences.length; i++) {
    const s = sentences[i];
    current.push(s);
    chars += s.end - s.start;
    const next = sentences[i + 1];
    const gap = next ? text.slice(s.end, next.start) : '';
    const lineBreak = /\n\s*$/.test(s.text) || gap.includes('\n');
    if (!next || lineBreak || chars >= MAX_PARAGRAPH_CHARS) {
      out.push({ key: `${current[0].start}`, sentences: current, continued });
      continued = !!next && !lineBreak;
      current = [];
      chars = 0;
    }
  }
  return out;
}

/** Sentence-relative example offsets for POST /words (the token offsets are source-global). */
export function exampleFromToken(token: AnalyzedToken, sentence: Sentence, sourceId: number | null) {
  const start = Math.max(0, token.start - sentence.start);
  const end = Math.min(sentence.text.length, token.end - sentence.start);
  return {
    text: sentence.text,
    surface: sentence.text.slice(start, end) || token.text,
    start,
    end,
    ...(sourceId != null ? { sourceId } : {}),
  };
}
