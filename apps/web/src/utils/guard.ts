import { redirect } from "@tanstack/react-router";
import { getCurrentUser } from "@/utils/oauth";

/**
 * Route guard for authenticated pages. Throws a redirect to /signin
 * when no valid session cookie is present. Use as `beforeLoad: requireSession`.
 */
export async function requireSession() {
  const user = await getCurrentUser();
  if (!user) {
    throw redirect({ to: "/signin" });
  }
  return user;
}
