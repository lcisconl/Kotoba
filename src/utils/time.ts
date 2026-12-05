import { zh } from '@/i18n/zh';

/** Date helpers. "Day" means the device's local calendar day. */

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Local midnight of the given time (ms epoch). */
export function startOfLocalDay(at: Date | number = Date.now()): number {
  const d = new Date(at);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** Local end of day (exclusive): next local midnight. */
export function endOfLocalDay(at: Date | number = Date.now()): number {
  const d = new Date(startOfLocalDay(at));
  d.setDate(d.getDate() + 1);
  return d.getTime();
}

/** `YYYY-MM-DD` in local time. */
export function localDateKey(at: Date | number = Date.now()): string {
  const d = new Date(at);
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${d.getFullYear()}-${m}-${day}`;
}

/** "刚刚" / "5 分钟前" / "3 小时前" / "昨天" / "4 天前" / "2026-11-02". */
export function formatRelativeTime(iso: string | number | Date | null | undefined, now: number = Date.now()): string {
  if (iso == null) return '';
  const t = typeof iso === 'number' ? iso : new Date(iso).getTime();
  if (Number.isNaN(t)) return '';
  const diff = now - t;
  if (diff < MINUTE) return zh.common.justNow;
  if (diff < HOUR) return zh.common.minutesAgo(Math.floor(diff / MINUTE));
  if (t >= startOfLocalDay(now)) return zh.common.hoursAgo(Math.floor(diff / HOUR));
  const days = Math.round((startOfLocalDay(now) - startOfLocalDay(t)) / DAY);
  if (days === 1) return zh.common.yesterday;
  if (days < 30) return zh.common.daysAgo(days);
  return localDateKey(t);
}

/** "2026-12-04 09:30" in local time. */
export function formatDateTime(iso: string | number | Date | null | undefined): string {
  if (iso == null) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  return `${localDateKey(d)} ${hh}:${mm}`;
}

/** Compact Chinese duration for review intervals: "1分钟", "10分钟", "3小时", "4天", "2.5个月", "1.2年". */
export function formatIntervalZh(ms: number): string {
  const v = Math.max(0, ms);
  if (v < HOUR) return `${Math.max(1, Math.round(v / MINUTE))}分钟`;
  if (v < DAY) return `${Math.round(v / HOUR)}小时`;
  const days = v / DAY;
  if (days < 30) return `${Math.round(days)}天`;
  if (days < 365) {
    const months = days / 30;
    return `${months < 10 ? Math.round(months * 10) / 10 : Math.round(months)}个月`;
  }
  const years = days / 365;
  return `${years < 10 ? Math.round(years * 10) / 10 : Math.round(years)}年`;
}

export const TIME = { MINUTE, HOUR, DAY } as const;
