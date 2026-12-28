import { NextResponse } from "next/server";

export async function GET(_request: Request, { params }: { params: Promise<{ pincode: string }> }) {
  const { pincode } = await params;
  if (!/^[1-9]\d{5}$/.test(pincode)) return NextResponse.json({ error: "Enter a valid six-digit pincode" }, { status: 400 });
  try {
    const response = await fetch(`https://api.postalpincode.in/pincode/${pincode}`, {
      signal: AbortSignal.timeout(6000), next: { revalidate: 86400 },
    });
    if (!response.ok) throw new Error("Lookup failed");
    const data = await response.json() as { Status: string; PostOffice: { State: string; District: string }[] | null }[];
    const offices = data[0]?.Status === "Success" ? data[0].PostOffice : null;
    if (!offices?.length) return NextResponse.json({ error: "Pincode not found" }, { status: 404 });
    const cities = [...new Set(offices.map(o => o.District))];
    return NextResponse.json({ state: offices[0].State, city: cities[0], cities });
  } catch {
    return NextResponse.json({ error: "Pincode lookup temporarily unavailable" }, { status: 502 });
  }
}
