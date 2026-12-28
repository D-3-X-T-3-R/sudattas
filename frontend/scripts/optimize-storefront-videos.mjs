import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFile, mkdir, mkdtemp, readFile, rm, rmdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const stems = ["block-print-mobile", "atelier-1", "atelier-2", "atelier-3"];
const output = join(root, "public/videos/web/optimized");
const temporary = await mkdtemp(join(tmpdir(), "sudattas-media-"));
const manifest = {};

await mkdir(output, { recursive: true });
try {
  for (const stem of stems) {
    const source = join(root, "public/videos/web", `${stem}.mp4`);
    const encoded = join(temporary, `${stem}.mp4`);
    await new Promise((done, reject) => {
      const child = spawn(process.env.FFMPEG_PATH || "ffmpeg", [
        "-hide_banner", "-loglevel", "error", "-nostdin", "-i", source,
        "-vf", "scale=w='min(480,iw)':h=-2,fps=24",
        "-c:v", "libx264", "-preset", "slow", "-crf", "28",
        "-maxrate", "650k", "-bufsize", "1300k", "-pix_fmt", "yuv420p",
        "-threads", "2", "-an", "-movflags", "+faststart", encoded,
      ], { windowsHide: true, stdio: ["ignore", "ignore", "inherit"] });
      child.on("error", reject);
      child.on("exit", code => code === 0 ? done() : reject(new Error(`ffmpeg exited ${code}`)));
    });
    const bytes = await readFile(encoded);
    const hash = createHash("sha256").update(bytes).digest("hex").slice(0, 12);
    const filename = `${stem}-${hash}.mp4`;
    await copyFile(encoded, join(output, filename));
    manifest[stem] = {
      src: `/videos/web/optimized/${filename}`,
      poster: `/videos/web/${stem}.webp`,
      bytes: bytes.length,
    };
    console.log(`${stem}: ${(await readFile(source)).length} -> ${bytes.length} bytes`);
  }
  await writeFile(join(root, "src/lib/storefront-media.json"), `${JSON.stringify(manifest, null, 2)}\n`);
} finally {
  for (const stem of stems) await rm(join(temporary, `${stem}.mp4`), { force: true });
  await rmdir(temporary);
}
