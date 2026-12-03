import { createServerFn } from "@tanstack/react-start";
import { getCookie, setResponseHeader } from "@tanstack/react-start/server";
import {
  getSession,
  createSession,
  deleteSession,
  deleteRememberToken,
  extractSessionId,
  getRequestIp,
  resolveSessionFromToken,
} from "@/utils/session";
import { getEnv } from "@/utils/env";
import { useState, useEffect } from "react";

type Provider = "google";

interface ProviderUser {
  id: string;
  name: string;
  email?: string;
}

interface ProviderConfig {
  clientIdEnv: string;
  clientSecretEnv: string;
  scope: string;
  callbackPath: string;
  authUrl: string;
  tokenUrl: string;
  subPrefix: string;
  emailFallback: string;
  exchangeToken: (
    code: string,
    redirectUri: string,
    clientId: string,
    clientSecret: string,
  ) => Promise<{ accessToken: string; user: ProviderUser }>;
  fetchUser: (accessToken: string) => Promise<ProviderUser>;
}

const SESSION_COOKIE = "fitmentor_session";
const OAUTH_STATE_COOKIE = "fitmentor_oauth_state";
const SESSION_MAX_AGE = 60 * 60 * 24 * 7;
const COOKIE_FLAGS = `Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=${SESSION_MAX_AGE}`;
const OAUTH_STATE_FLAGS = "Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=600";

function setSessionCookie(sid: string) {
  setResponseHeader("Set-Cookie", `${SESSION_COOKIE}=${sid}; ${COOKIE_FLAGS}`);
}

function clearSessionCookie() {
  setResponseHeader(
    "Set-Cookie",
    `${SESSION_COOKIE}=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0`,
  );
}

function getAppUrl(): string {
  return getEnv("APP_URL") || "https://fitmentor-ey9.pages.dev";
}

const providers: Record<Provider, ProviderConfig> = {
  google: {
    clientIdEnv: "GOOGLE_CLIENT_ID",
    clientSecretEnv: "GOOGLE_CLIENT_SECRET",
    scope: "openid email profile",
    callbackPath: "/auth/google/callback",
    authUrl: "https://accounts.google.com/o/oauth2/v2/auth",
    tokenUrl: "https://oauth2.googleapis.com/token",
    subPrefix: "google",
    emailFallback: "google",
    exchangeToken: async (code, redirectUri, clientId, clientSecret) => {
      const res = await fetch("https://oauth2.googleapis.com/token", {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({
          client_id: clientId,
          client_secret: clientSecret,
          grant_type: "authorization_code",
          code,
          redirect_uri: redirectUri,
        }),
      });
      if (!res.ok) throw new Error(`token_exchange_failed:${res.status}:${await res.text()}`);
      const data = (await res.json()) as { access_token?: string };
      if (!data.access_token) throw new Error("access_token_missing");
      return {
        accessToken: data.access_token,
        user: { id: "", name: "" },
      } as { accessToken: string; user: ProviderUser };
    },
    fetchUser: async (accessToken) => {
      const res = await fetch("https://openidconnect.googleapis.com/v1/userinfo", {
        headers: { Authorization: `Bearer ${accessToken}` },
      });
      if (!res.ok) throw new Error(`userinfo_failed:${res.status}`);
      const data = (await res.json()) as {
        sub?: string;
        name?: string;
        email?: string;
        email_verified?: boolean;
      };
      if (!data.sub || !data.email || data.email_verified !== true)
        throw new Error("verified_google_email_required");
      return { id: data.sub, name: data.name || data.email, email: data.email };
    },
  },
};

function buildAuthUrl(provider: Provider, state: string): string {
  const cfg = providers[provider];
  const clientId = getEnv(cfg.clientIdEnv);
  const appUrl = getAppUrl();
  const redirectUri = `${appUrl.replace(/\/+$/, "")}${cfg.callbackPath}`;
  const url = new URL(cfg.authUrl);
  url.searchParams.set("client_id", clientId);
  url.searchParams.set("redirect_uri", redirectUri);
  url.searchParams.set("response_type", "code");
  url.searchParams.set("scope", cfg.scope);
  if (provider === "google") {
    url.searchParams.set("prompt", "select_account");
  }
  url.searchParams.set("state", state);
  return url.toString();
}

const codec = (d: { code: string; state?: string }) => d;

function getApiKey(): string {
  return getEnv("API_SHARED_SECRET");
}

async function checkUserExists(sub: string): Promise<boolean> {
  const apiUrl = getEnv("API_URL");
  const apiKey = getApiKey();
  if (!apiKey) return false;
  try {
    const res = await fetch(`${apiUrl}/v1/user/exists`, {
      headers: {
        "X-Api-Key": apiKey,
        "X-User-Id": sub,
        "Content-Type": "application/json",
      },
    });
    if (!res.ok) return false;
    const data = await res.json();
    return data.exists === true;
  } catch {
    return false;
  }
}

async function syncUser(sub: string, email: string, name: string): Promise<boolean> {
  const apiUrl = getEnv("API_URL");
  const apiKey = getApiKey();
  if (!apiKey) return false;
  try {
    const res = await fetch(`${apiUrl}/v1/user/sync`, {
      method: "POST",
      headers: {
        "X-Api-Key": apiKey,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ cf_sub: sub, email, name }),
    });
    return res.ok;
  } catch {
    return false;
  }
}

async function exchangeProviderCode(provider: Provider, code: string, mode: string) {
  const cfg = providers[provider];
  const clientId = getEnv(cfg.clientIdEnv);
  const clientSecret = getEnv(cfg.clientSecretEnv);
  const appUrl = getAppUrl();
  const redirectUri = `${appUrl.replace(/\/+$/, "")}${cfg.callbackPath}`;

  let exchange: { accessToken: string; user: ProviderUser };
  try {
    exchange = await cfg.exchangeToken(code, redirectUri, clientId, clientSecret);
    const user = await cfg.fetchUser(exchange.accessToken);
    if (user.id && !exchange.user.id) exchange.user = user;
    if (user.email && !exchange.user.email) exchange.user.email = user.email;
    if (user.name && !exchange.user.name) exchange.user.name = user.name;
  } catch (error: unknown) {
    return {
      ok: false,
      error: error instanceof Error ? error.message : "token_exchange_failed",
    } as const;
  }

  const { user } = exchange;
  if (!user.id) return { ok: false, error: "userinfo_failed" } as const;

  const sub = `${cfg.subPrefix}:${user.id}`;
  const email = user.email || `${user.id}@${cfg.emailFallback}`;
  const name = user.name || email;

  const userExists = await checkUserExists(sub);
  if (mode !== "signin" && mode !== "signup")
    return { ok: false, error: "invalid_oauth_state" } as const;

  if (userExists && mode === "signup") {
    return { ok: false, error: "user_exists" } as const;
  }
  if (!userExists && mode === "signin") {
    return { ok: false, error: "user_not_found" } as const;
  }

  if (mode === "signup" && !userExists) {
    if (!(await syncUser(sub, email, name)))
      return { ok: false, error: "account_setup_failed" } as const;
  }

  const ip = getRequestIp();
  const sid = await createSession({
    sub,
    email,
    name,
    provider,
    ip,
  });
  if (!sid) return { ok: false, error: "session_create_failed" } as const;

  setSessionCookie(sid);

  return {
    ok: true,
    user: { sub, email, name, provider },
    userExists,
  } as const;
}

export const checkSession = createServerFn({ method: "GET" }).handler(async () => {
  const raw = getCookie(SESSION_COOKIE);
  if (raw) {
    const ip = getRequestIp();
    const session = await resolveSessionFromToken(raw, ip);
    if (session) return { ok: true } as const;
  }

  return { ok: false } as const;
});

export const getCurrentUser = createServerFn({ method: "GET" }).handler(async () => {
  const raw = getCookie(SESSION_COOKIE);
  if (!raw) return null;
  const ip = getRequestIp();
  return resolveSessionFromToken(raw, ip);
});

export function useAuth() {
  const [user, setUser] = useState<{ sub: string; email: string } | null>(null);
  useEffect(() => {
    getCurrentUser().then((u) => setUser(u));
  }, []);
  return user;
}

export const getGoogleAuthUrl = createServerFn({ method: "GET" })
  .validator((d?: { mode?: string }) => d ?? {})
  .handler(async (ctx) => {
    const mode = ctx.data.mode === "signup" ? "signup" : "signin";
    const state = `${mode}.${crypto.randomUUID()}`;
    setResponseHeader("Set-Cookie", `${OAUTH_STATE_COOKIE}=${state}; ${OAUTH_STATE_FLAGS}`);
    return buildAuthUrl("google", state);
  });

export const exchangeGoogleCode = createServerFn({ method: "POST" })
  .validator(codec)
  .handler(async (ctx) => {
    const cookie = getCookie(OAUTH_STATE_COOKIE);
    if (!cookie || !ctx.data.state || cookie !== ctx.data.state)
      return { ok: false, error: "invalid_oauth_state" } as const;
    return exchangeProviderCode("google", ctx.data.code, cookie.split(".", 1)[0]);
  });

export const clearGoogleOAuthState = createServerFn({ method: "POST" }).handler(async () => {
  setResponseHeader(
    "Set-Cookie",
    `${OAUTH_STATE_COOKIE}=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0`,
  );
  return { ok: true } as const;
});

export async function logout() {
  try {
    await forgetDevice();
  } catch {
    try {
      await clearSession();
    } catch {
      // best-effort: still redirect even if teardown fails
    }
  }
  window.location.href = "/";
}

export const clearSession = createServerFn({ method: "POST" }).handler(async () => {
  clearSessionCookie();
  return { ok: true } as const;
});

export const forgetDevice = createServerFn({ method: "POST" }).handler(async () => {
  const raw = getCookie(SESSION_COOKIE);
  if (raw) {
    const sid = await extractSessionId(raw);
    if (sid) {
      const session = await getSession(sid);
      if (session?.rememberToken) await deleteRememberToken(session.rememberToken);
      await deleteSession(sid);
    }
  }
  clearSessionCookie();
  return { ok: true } as const;
});
