// One-time import for the local Docker MySQL database. No secrets or setting values
// are logged. Existing saved settings are preserved. Run from any directory.
// node backend/scripts/import-business-settings.cjs 
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const root = path.resolve(__dirname, '../..');
const backendPath = path.join(root, 'backend/.env');
const frontendPath = path.join(root, 'frontend/.env');
function readEnv(file) {
  const env = {};
  for (const line of fs.readFileSync(file, 'utf8').split(/\r?\n/)) {
    const match = line.match(/^\s*(?:export\s+)?([A-Z_0-9]+)\s*=\s*(.*?)\s*$/);
    if (!match) continue;
    let value = match[2];
    if (/^["']/.test(value)) value = value.slice(1, value.lastIndexOf(value[0]));
    else value = value.replace(/\s+#.*$/, '').trim();
    env[match[1]] = value;
  }
  const expand = value => value.replace(/\$\{([^}]+)\}/g, (_, key) => env[key] ?? '');
  for (let i = 0; i < 3; i++) for (const key in env) env[key] = expand(env[key]);
  return env;
}
const keys = {
  CANCEL_WINDOW_HOURS: ['cancelWindowHours', 12], RETURN_WINDOW_DAYS: ['returnWindowDays', 7],
  UNPAID_ORDER_HOLD_MINUTES: ['unpaidOrderHoldMinutes', 30],
  PICKUP_DELAY_HOURS: ['pickupDelayHours', 48], FREE_SHIPPING_THRESHOLD_MINOR: ['freeShippingThresholdMinor', 1500000],
  SHIPROCKET_PICKUP_LOCATION: ['pickupLocation', 'Primary'], SHIPROCKET_PICKUP_POSTCODE: ['pickupPostcode', ''],
  SHIPROCKET_DEFAULT_WEIGHT_KG: ['defaultWeightKg', 0.7], SHIPROCKET_PACKAGE_LENGTH_CM: ['packageLengthCm', 10],
  SHIPROCKET_PACKAGE_BREADTH_CM: ['packageBreadthCm', 10], SHIPROCKET_PACKAGE_HEIGHT_CM: ['packageHeightCm', 10],
  SHIPROCKET_COURIER_ID: ['courierId', null], ADMIN_NOTIFY_EMAILS: ['notificationEmails', []],
  STORE_DISPLAY_NAME: ['storeDisplayName', "Sudatta's Designer Boutique"],
};
function sql(query) {
  const result = spawnSync('docker', ['exec', '-i', 'sudattas-mysql', 'sh', '-c',
    'MYSQL_PWD="$MYSQL_ROOT_PASSWORD" exec mysql --batch --skip-column-names -uroot "$MYSQL_DATABASE"'],
  { input: query, encoding: 'utf8', windowsHide: true });
  if (result.status !== 0) throw new Error('Local MySQL operation failed; environment files were not changed.');
  return result.stdout.trim();
}
try {
  const env = readEnv(backendPath);
  const frontend = readEnv(frontendPath);
  const url = new URL(env.DATABASE_URL);
  if (!['localhost', '127.0.0.1'].includes(url.hostname) || (url.port && url.port !== '3306')) {
    throw new Error('This importer only supports the local Docker MySQL database.');
  }
  const db = decodeURIComponent(url.pathname.slice(1));
  if (!/^[a-zA-Z0-9_]+$/.test(db) || sql('SELECT DATABASE();') !== db) throw new Error('Local database identity does not match backend/.env.');
  for (const [frontKey, backKey] of [['CANCEL_WINDOW_HOURS', 'CANCEL_WINDOW_HOURS'], ['PICKUP_DELAY_HOURS', 'PICKUP_DELAY_HOURS'], ['NEXT_PUBLIC_FREE_SHIPPING_THRESHOLD_MINOR', 'FREE_SHIPPING_THRESHOLD_MINOR']]) {
    if (frontend[frontKey] && env[backKey] && frontend[frontKey] !== env[backKey]) throw new Error(`Conflicting ${frontKey}; reconcile before importing.`);
  }
  const settings = Object.fromEntries(Object.entries(keys).map(([key, [field, fallback]]) => {
    const value = env[key];
    return [field, value === undefined || value === '' ? fallback : Array.isArray(fallback) ? value.split(',').map(s => s.trim()).filter(Boolean) : typeof fallback === 'number' || fallback === null ? Number(value) : value];
  }));
  // Validate using the same bounds as the application before touching data.
  if (!Number.isInteger(settings.cancelWindowHours) || settings.cancelWindowHours < 1 || settings.cancelWindowHours > 8760 ||
      !Number.isInteger(settings.unpaidOrderHoldMinutes) || settings.unpaidOrderHoldMinutes < 5 || settings.unpaidOrderHoldMinutes > 1440 ||
      !Number.isInteger(settings.returnWindowDays) || settings.returnWindowDays < 1 || settings.returnWindowDays > 365 ||
      !Number.isInteger(settings.pickupDelayHours) || settings.pickupDelayHours < settings.cancelWindowHours || settings.pickupDelayHours > 8760 ||
      !Number.isInteger(settings.freeShippingThresholdMinor) || settings.freeShippingThresholdMinor < 0 || settings.freeShippingThresholdMinor > 2147483647 ||
      !settings.pickupLocation.trim() || settings.pickupLocation.length > 100 || !/^(\d{6})?$/.test(settings.pickupPostcode) ||
      !settings.storeDisplayName.trim() || settings.storeDisplayName.length > 160 ||
      settings.notificationEmails.length > 20 || settings.notificationEmails.some(s => !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(s)) ||
      (settings.courierId !== null && (!Number.isSafeInteger(settings.courierId) || settings.courierId < 1)) ||
      !Number.isFinite(settings.defaultWeightKg) || settings.defaultWeightKg < 0.05 || settings.defaultWeightKg > 1000 ||
      ['packageLengthCm', 'packageBreadthCm', 'packageHeightCm'].some(key => !Number.isFinite(settings[key]) || settings[key] < 0.1 || settings[key] > 200)) {
    throw new Error('Business settings did not pass validation; environment files were not changed.');
  }
  const migration = '2026-12-20_business_settings.sql';
  sql(fs.readFileSync(path.join(root, 'backend/database/migrations', migration), 'utf8'));
  const payload = Buffer.from(JSON.stringify(settings), 'utf8').toString('hex');
  sql(`INSERT INTO AppSettings (setting_key, setting_value, updated_at) VALUES ('business.settings', CONVERT(0x${payload} USING utf8mb4), UTC_TIMESTAMP()) ON DUPLICATE KEY UPDATE setting_key = setting_key;`);
  const saved = JSON.parse(sql("SELECT setting_value FROM AppSettings WHERE setting_key = 'business.settings';"));
  // A pre-existing document must match the full supported shape for compatibility.
  // The backend defaults unpaidOrderHoldMinutes when an older document lacks it.
  if (Object.keys(settings).some(key => key !== 'unpaidOrderHoldMinutes' && !(key in saved))) throw new Error('Existing settings are incomplete; environment files were not changed.');
  if (JSON.stringify(saved) !== JSON.stringify(settings)) {
    console.log('Preserved existing database settings. Environment files retained for review.');
    process.exit(0);
  }
  sql(`CREATE TABLE IF NOT EXISTS schema_migrations (file_name VARCHAR(255) PRIMARY KEY, applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP); INSERT IGNORE INTO schema_migrations (file_name) VALUES ('${migration}');`);
  console.log('Business settings imported and verified in the local database.');

} catch (error) {
  // Do not log subprocess commands, URLs, SQL payloads or raw database errors.
  console.error(error instanceof SyntaxError ? 'Could not parse saved business settings.' : error.message);
  process.exitCode = 1;
}
