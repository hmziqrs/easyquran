export interface ScheduleSlot {
  readonly id: string;
  readonly label: string;
  readonly time: string;
}

export interface SchedulePreset {
  readonly label: string;
  readonly time: string;
}

export const SCHEDULE_PRESETS: readonly SchedulePreset[] = [
  { label: "Fajr", time: "05:00" },
  { label: "Dhuhr", time: "12:30" },
  { label: "Asr", time: "15:30" },
  { label: "Maghrib", time: "18:00" },
  { label: "Isha", time: "19:30" },
  { label: "Morning", time: "07:00" },
  { label: "Evening", time: "17:30" },
];

const TIME_HHMM = /^([01]\d|2[0-3]):[0-5]\d$/u;
const MINUTES_PER_DAY = 24 * 60;
const DUE_WINDOW_MIN = 30;

export function parseTimeHHMM(raw: string): string | undefined {
  return TIME_HHMM.test(raw) ? raw : undefined;
}

export type SlotState =
  | { readonly state: "due"; readonly slot: ScheduleSlot }
  | { readonly state: "later"; readonly slot: ScheduleSlot; readonly minutesUntil: number };

function minutesOfDay(time: string): number {
  const hours = Number(time.slice(0, 2));
  const minutes = Number(time.slice(3, 5));
  return hours * 60 + minutes;
}

function minutesUntilSlot(slotMinutes: number, nowMinutes: number): number {
  const forward = slotMinutes - nowMinutes;
  return forward >= 0 ? forward : forward + MINUTES_PER_DAY;
}

export function slotStateFor(schedule: readonly ScheduleSlot[], nowMs: number): SlotState | null {
  if (schedule.length === 0) return null;
  const now = new Date(nowMs);
  const nowMinutes = now.getHours() * 60 + now.getMinutes();
  let due: { readonly slot: ScheduleSlot; readonly offsetMinutes: number } | undefined;
  let next: { readonly slot: ScheduleSlot; readonly minutesUntil: number } | undefined;
  for (const slot of schedule) {
    const until = minutesUntilSlot(minutesOfDay(slot.time), nowMinutes);
    const offset = until <= DUE_WINDOW_MIN ? until : until - MINUTES_PER_DAY;
    if (offset >= -DUE_WINDOW_MIN) {
      if (due === undefined || offset < due.offsetMinutes) {
        due = { slot, offsetMinutes: offset };
      }
      continue;
    }
    if (next === undefined || until < next.minutesUntil) next = { slot, minutesUntil: until };
  }
  if (due !== undefined) return { state: "due", slot: due.slot };
  if (next !== undefined) {
    return { state: "later", slot: next.slot, minutesUntil: next.minutesUntil };
  }
  return null;
}
