import type { NextConfig } from "next";

// Product images from your CDN/R2: set NEXT_PUBLIC_IMAGE_HOST to your image host (e.g. pub-xxx.r2.dev or cdn.sudattas.com)
const imageHost = process.env.NEXT_PUBLIC_IMAGE_HOST;

// Per-request CSP is generated in middleware so Next.js can nonce its scripts.
const nextConfig: NextConfig = {
  // Allow verification builds without replacing a running server's output.
  distDir: process.env.NEXT_BUILD_OUTPUT_DIR || ".next",
  // Resolve metadata before sending HTML, including to non-JavaScript crawlers.
  htmlLimitedBots: /.*/,
  // `next dev` blocks /_next/* dev assets requested from non-localhost origins. Allow quick
  // Cloudflare tunnels (cloudflared -> Caddy -> here, see docs/WEBHOOK_SETUP.md). Dev-only.
  allowedDevOrigins: [
    "127.0.0.1",
    "*.trycloudflare.com",
    ...(process.env.NEXT_DEV_ALLOWED_HOSTS ?? "").split(",").map((host) => host.trim()).filter(Boolean),
  ],
  async headers() {
    return [
      {
        source: "/:path*",
        headers: [
          { key: "X-Frame-Options", value: "SAMEORIGIN" },
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
        ],
      },
      {
        // Content hashes in these generated filenames make immutable caching safe.
        source: "/videos/web/optimized/:path*",
        headers: [{ key: "Cache-Control", value: "public, max-age=31536000, immutable" }],
      },
    ];
  },
  images: {
    deviceSizes: [360, 480, 640, 750, 828, 1080, 1200, 1920, 2048, 3840],
    qualities: [60, 75],
    remotePatterns: [
      {
        protocol: "https",
        hostname: "images.unsplash.com",
        pathname: "/**",
      },
      {
        protocol: "https",
        hostname: "pub-0c27e99980dc4e98b13e90c4b24edd19.r2.dev",
        pathname: "/**",
      },
      {
        protocol: "https",
        hostname: "**.googleusercontent.com",
        pathname: "/**",
      },
      ...(imageHost
        ? [
            {
              protocol: "https" as const,
              hostname: imageHost,
              pathname: "/**",
            },
          ]
        : []),
    ],
  },
};

export default nextConfig;
