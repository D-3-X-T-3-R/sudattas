import { getStorefrontSettings } from "@/lib/storefront-settings-server";

export async function GET() {
  try {
    return Response.json(await getStorefrontSettings(), { headers: { "Cache-Control": "no-store" } });
  } catch {
    return Response.json({ message: "Store settings are temporarily unavailable." }, { status: 503 });
  }
}
