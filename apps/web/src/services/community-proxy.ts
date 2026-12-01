import { createServerFn } from "@tanstack/react-start";
import { getCookie } from "@tanstack/react-start/server";
import { getRequestIp, resolveSessionFromToken } from "@/utils/session";
import { getEnv } from "@/utils/env";

const SESSION_COOKIE = "fitmentor_session";
const wsUrl = () => getEnv("WS_URL");

async function resolveSession(): Promise<{ sub: string; email: string } | null> {
  const raw = getCookie(SESSION_COOKIE);
  if (!raw) return null;
  return resolveSessionFromToken(raw, getRequestIp());
}

export const proxyCommunityGraphQL = createServerFn({ method: "POST" })
  .validator((d: unknown) => d as { query: string; variables?: Record<string, unknown> })
  .handler(async ({ data }) => {
    const session = await resolveSession();
    if (!session) return { errors: [{ message: "Unauthorized" }] };

    const res = await fetch(`${wsUrl()}/v1/community/graphql`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-Api-Key": getEnv("API_SHARED_SECRET"),
        "X-User-Id": session.sub,
      },
      body: JSON.stringify(data),
    });
    return await res.json();
  });
