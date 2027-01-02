import "server-only";
import { callGraphqlAsInternalService } from "@/lib/server-session-auth";
import { storefrontSettingsSchema, STOREFRONT_SETTINGS_FIELDS, type StorefrontSettings } from "@/lib/business-settings";

let cached: StorefrontSettings | null = null;
let freshUntil = 0;
let pending: Promise<StorefrontSettings> | null = null;

export async function getStorefrontSettings(): Promise<StorefrontSettings> {
  if (cached && Date.now() < freshUntil) return cached;
  if (pending) return pending;
  pending = (async () => {
    const result = await callGraphqlAsInternalService<{ storefrontSettings?: StorefrontSettings }>(
      `query StorefrontSettings { storefrontSettings { ${STOREFRONT_SETTINGS_FIELDS} } }`
    );
    const parsed = storefrontSettingsSchema.safeParse(result.data?.storefrontSettings);
    if (result.errors?.length || !parsed.success) {
      if (cached) return cached;
      throw new Error("Store settings are temporarily unavailable.");
    }
    cached = parsed.data;
    freshUntil = Date.now() + 5000;
    return cached;
  })();
  try { return await pending; }
  catch (error) { if (cached) return cached; throw error; }
  finally { pending = null; }
}
