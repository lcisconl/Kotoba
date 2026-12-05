import type { RubySegment } from '@/api/types';

/** Japanese text helpers (kana conversion, kanji detection, furigana alignment). */

const KATAKANA_START = 0x30a1; // ァ
const KATAKANA_END = 0x30f6; // ヶ
const KANA_OFFSET = 0x60;

/** Converts katakana to hiragana (leaves other characters untouched). */
export function toHiragana(s: string): string {
  let out = '';
  for (const ch of s) {
    const code = ch.codePointAt(0) ?? 0;
    out += code >= KATAKANA_START && code <= KATAKANA_END ? String.fromCodePoint(code - KANA_OFFSET) : ch;
  }
  return out;
}

/** Converts hiragana to katakana. */
export function toKatakana(s: string): string {
  let out = '';
  for (const ch of s) {
    const code = ch.codePointAt(0) ?? 0;
    out += code >= KATAKANA_START - KANA_OFFSET && code <= KATAKANA_END - KANA_OFFSET ? String.fromCodePoint(code + KANA_OFFSET) : ch;
  }
  return out;
}

/** CJK ideograph (incl. 々 and ヶ used inside kanji compounds). */
export function isKanji(ch: string): boolean {
  return /[㐀-䶿一-鿿豈-﫿々ヶ]|[\u{20000}-\u{2ffff}]/u.test(ch);
}

export function hasKanji(s: string): boolean {
  for (const ch of s) if (isKanji(ch)) return true;
  return false;
}

export function isKana(ch: string): boolean {
  return /[぀-ゟ゠-ヿー]/.test(ch);
}

/** Splits text into runs of kanji / non-kanji characters. */
function splitRuns(text: string): { s: string; kanji: boolean }[] {
  const runs: { s: string; kanji: boolean }[] = [];
  for (const ch of text) {
    const k = isKanji(ch);
    const last = runs[runs.length - 1];
    if (last && last.kanji === k) last.s += ch;
    else runs.push({ s: ch, kanji: k });
  }
  return runs;
}

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * Builds furigana segments for a word from its written form and hiragana reading, aligning
 * okurigana: rubyFromReading('食べる', 'たべる') → [{t:'食',r:'た'},{t:'べる'}].
 * Falls back to one segment carrying the whole reading when alignment fails.
 * Use it where the API gives lemma + reading but no RubySegment[] (library, review cards).
 */
export function rubyFromReading(text: string, reading: string | null | undefined): RubySegment[] {
  if (!text) return [];
  if (!reading || !hasKanji(text)) return [{ t: text }];
  const runs = splitRuns(text);
  const pattern = runs.map((r) => (r.kanji ? '(.+?)' : `(${escapeRegExp(toHiragana(r.s))})`)).join('');
  const match = new RegExp(`^${pattern}$`, 'u').exec(toHiragana(reading));
  if (!match) return [{ t: text, r: toHiragana(reading) }];
  return runs.map((r, i) => (r.kanji ? { t: r.s, r: match[i + 1] } : { t: r.s }));
}

/** Plain text of ruby segments. */
export function rubyText(segments: RubySegment[]): string {
  return segments.map((s) => s.t).join('');
}
