// Next planned self-test, for display only. The Rust side
// (src-tauri/src/schedule.rs) decides when a test actually starts.

import type { TestPlan } from "./types";

/** The next planned time after `now`, in local time, or null when off. */
export function nextRun(plan: TestPlan, now: Date = new Date()): Date | null {
  const at = (d: Date) => {
    const x = new Date(d);
    x.setHours(plan.hour, plan.minute ?? 0, 0, 0);
    return x;
  };
  switch (plan.every) {
    case "daily": {
      const t = at(now);
      if (t <= now) t.setDate(t.getDate() + 1);
      return t;
    }
    case "weekly": {
      // JS: 0 = Sunday. Plan: 0 = Monday.
      const target = (plan.weekday + 1) % 7;
      const t = at(now);
      t.setDate(t.getDate() + ((target - t.getDay() + 7) % 7));
      if (t <= now) t.setDate(t.getDate() + 7);
      return t;
    }
    case "monthly": {
      const t = at(new Date(now.getFullYear(), now.getMonth(), plan.day));
      if (t <= now) t.setMonth(t.getMonth() + 1);
      return t;
    }
    default:
      return null;
  }
}
