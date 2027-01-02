import { gqlAdmin } from "./graphql-client";
import { businessSettingsSchema, type BusinessSettings } from "./business-settings";

export async function fetchBusinessSettings(): Promise<BusinessSettings> {
  const data = await gqlAdmin<{ businessSettings: string }>(`query BusinessSettings { businessSettings }`);
  return businessSettingsSchema.parse(JSON.parse(data.businessSettings));
}

export async function updateBusinessSettings(settings: BusinessSettings): Promise<BusinessSettings> {
  const validated = businessSettingsSchema.parse(settings);
  const data = await gqlAdmin<{ updateBusinessSettings: string }>(
    `mutation UpdateBusinessSettings($settingsJson: String!) { updateBusinessSettings(settingsJson: $settingsJson) }`,
    { settingsJson: JSON.stringify(validated) }
  );
  return businessSettingsSchema.parse(JSON.parse(data.updateBusinessSettings));
}

export interface AbandonedCartSettingsRow {
  enabled: boolean;
  delayHours: string;
  pollIntervalSec: string;
}

const SETTINGS_FIELDS = `enabled delayHours pollIntervalSec`;

export async function fetchAbandonedCartSettings(): Promise<AbandonedCartSettingsRow | null> {
  const data = await gqlAdmin<{ abandonedCartSettings?: AbandonedCartSettingsRow }>(
    `query AdminAbandonedCartSettings { abandonedCartSettings { ${SETTINGS_FIELDS} } }`
  );
  return data?.abandonedCartSettings ?? null;
}

export async function updateAbandonedCartSettings(params: {
  enabled?: boolean;
  delayHours?: string;
  pollIntervalSec?: string;
}): Promise<AbandonedCartSettingsRow | null> {
  const data = await gqlAdmin<{ updateAbandonedCartSettings?: AbandonedCartSettingsRow }>(
    `mutation AdminUpdateAbandonedCartSettings($input: UpdateAbandonedCartSettingsInput!) {
      updateAbandonedCartSettings(input: $input) { ${SETTINGS_FIELDS} }
    }`,
    { input: params }
  );
  return data?.updateAbandonedCartSettings ?? null;
}
