import { siteUrl } from "@/lib/site-url";

export const revalidate = 86400;

export function GET() {
  const expires = new Date(Date.now() + 180 * 24 * 60 * 60 * 1000).toISOString();
  return new Response([
    "Contact: mailto:sudattasdesignerboutique@gmail.com",
    `Expires: ${expires}`,
    "Preferred-Languages: en",
    `Canonical: ${siteUrl()}/.well-known/security.txt`,
    "",
  ].join("\n"), { headers: { "Content-Type": "text/plain; charset=utf-8" } });
}
