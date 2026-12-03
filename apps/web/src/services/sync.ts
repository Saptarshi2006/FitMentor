import { createServerFn } from "@tanstack/react-start";
import { getCookie } from "@tanstack/react-start/server";
import type { Profile } from "@fitmentor/shared";
import type { DailyLog } from "@fitmentor/shared";
import { z } from "zod";
import { resolveSessionFromToken, getRequestIp } from "@/utils/session";
import { getEnv } from "@/utils/env";

const SESSION_COOKIE = "fitmentor_session";

async function resolveSession() {
  const raw = getCookie(SESSION_COOKIE);
  if (!raw) return null;
  return resolveSessionFromToken(raw, getRequestIp());
}

const DailyLogInput = z
  .object({
    water: z.number().int().min(0).max(100).optional(),
    sleep: z.number().min(0).max(24).optional(),
    steps: z.number().int().min(0).max(200_000).optional(),
    proteinG: z.number().min(0).max(1000).optional(),
    workoutDone: z.boolean().optional(),
    weightKg: z.number().min(0).max(1000).nullable().optional(),
  })
  .strict();

export const fetchTodayLog = createServerFn({ method: "GET" }).handler(async () => {
  const session = await resolveSession();
  if (!session) return null;
  const res = await fetch(`${getEnv("API_URL")}/v1/logs/today`, {
    headers: {
      "X-Api-Key": getEnv("API_SHARED_SECRET"),
      "X-User-Id": session.sub,
      "X-User-Email": session.email,
    },
  });
  if (!res.ok) return null;
  const json = (await res.json()) as { data?: { log?: DailyLog | null } };
  return json.data?.log ?? null;
});

export const fetchRecentLogs = createServerFn({ method: "POST" })
  .validator((d: unknown) => z.object({ from: z.string().date(), to: z.string().date() }).parse(d))
  .handler(async ({ data }) => {
    const session = await resolveSession();
    if (!session) return [] as DailyLog[];
    const res = await fetch(`${getEnv("API_URL")}/v1/logs?from=${data.from}&to=${data.to}`, {
      headers: {
        "X-Api-Key": getEnv("API_SHARED_SECRET"),
        "X-User-Id": session.sub,
        "X-User-Email": session.email,
      },
    });
    if (!res.ok) return [] as DailyLog[];
    const json = (await res.json()) as { data?: { logs?: DailyLog[] } };
    return json.data?.logs ?? [];
  });

export const syncDailyLog = createServerFn({ method: "POST" })
  .validator((d: unknown) => DailyLogInput.parse(d))
  .handler(async ({ data }) => {
    const session = await resolveSession();
    if (!session) return false;
    const res = await fetch(`${getEnv("API_URL")}/v1/logs/today`, {
      method: "PUT",
      headers: {
        "Content-Type": "application/json",
        "X-Api-Key": getEnv("API_SHARED_SECRET"),
        "X-User-Id": session.sub,
        "X-User-Email": session.email,
      },
      body: JSON.stringify(data),
    });
    return res.ok;
  });

export const fetchProfile = createServerFn({ method: "GET" }).handler(async () => {
  const session = await resolveSession();
  if (!session) return null;
  const apiUrl = getEnv("API_URL");
  const apiKey = getEnv("API_SHARED_SECRET");
  if (!apiKey) return null;
  const res = await fetch(`${apiUrl}/v1/user/me`, {
    headers: {
      "X-Api-Key": apiKey,
      "X-User-Id": session.sub,
      "X-User-Email": session.email,
    },
  });
  if (!res.ok) return null;
  const json: unknown = await res.json();
  const data = (json as Record<string, unknown>).data as Record<string, unknown> | undefined;
  const profile = data?.profile as Record<string, unknown> | undefined;
  if (!profile?.name) return null;

  return profile as unknown as Profile;
});

export const syncProfile = createServerFn({ method: "POST" })
  .validator((d: unknown) => d as Profile)
  .handler(async ({ data: profile }) => {
    const session = await resolveSession();
    if (!session) return { ok: false, error: "no_session" } as const;

    const apiUrl = getEnv("API_URL");
    const apiKey = getEnv("API_SHARED_SECRET");
    if (!apiKey) return { ok: false, error: "api_key_not_configured" } as const;

    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      "X-Api-Key": apiKey,
      "X-User-Id": session.sub,
      "X-User-Email": session.email,
    };

    await fetch(`${apiUrl}/v1/user/me`, { headers }).catch(() => {});

    const body = {
      name: profile.name,
      age: profile.age,
      gender: profile.gender,
      heightCm: profile.heightCm,
      weightKg: profile.weightKg,
      goal: profile.goal,
      place: profile.place,
      experience: profile.experience,
      diet: profile.diet,
      daysPerWeek: profile.daysPerWeek,
      budgetPerDay: profile.budgetPerDay,
      healthConditions: profile.healthConditions,
    };

    const res = await fetch(`${apiUrl}/v1/user/profile`, {
      method: "PUT",
      headers,
      body: JSON.stringify(body),
    });

    if (!res.ok) {
      const text = await res.text().catch(() => "");
      return { ok: false, error: `backend_error: ${res.status} ${text.slice(0, 200)}` } as const;
    }

    return { ok: true } as const;
  });

export const syncWorkoutDone = createServerFn({ method: "POST" })
  .validator((d: unknown) => d as { workoutDone: boolean })
  .handler(async ({ data: { workoutDone } }) => {
    const session = await resolveSession();
    if (!session) return { ok: false };
    const apiUrl = getEnv("API_URL");
    const apiKey = getEnv("API_SHARED_SECRET");
    if (!apiKey) return { ok: false };
    const res = await fetch(`${apiUrl}/v1/logs/today`, {
      method: "PUT",
      headers: {
        "Content-Type": "application/json",
        "X-Api-Key": apiKey,
        "X-User-Id": session.sub,
        "X-User-Email": session.email,
      },
      body: JSON.stringify({ workout_done: workoutDone }),
    });
    return { ok: res.ok };
  });

export const fetchSubscription = createServerFn({ method: "POST" }).handler(async () => {
  const session = await resolveSession();
  if (!session) return { data: { subscription: null } };
  const apiKey = getEnv("API_SHARED_SECRET");
  if (!apiKey) return { data: { subscription: null } };
  const res = await fetch(`${getEnv("API_URL")}/v1/user/subscription`, {
    method: "GET",
    headers: {
      "X-Api-Key": apiKey,
      "X-User-Id": session.sub,
    },
  });
  if (!res.ok) return { data: { subscription: null } };
  return res.json();
});

export const triggerPlanGeneration = createServerFn({ method: "POST" }).handler(async () => {
  const session = await resolveSession();
  if (!session) return { ok: false as const };
  const apiKey = getEnv("API_SHARED_SECRET");
  if (!apiKey) return { ok: false as const };
  try {
    const res = await fetch(`${getEnv("API_URL")}/v1/plans/generate`, {
      method: "POST",
      headers: {
        "X-Api-Key": apiKey,
        "X-User-Id": session.sub,
        "X-User-Email": session.email,
      },
    });
    return { ok: res.ok || res.status === 202 };
  } catch {
    return { ok: false as const };
  }
});
