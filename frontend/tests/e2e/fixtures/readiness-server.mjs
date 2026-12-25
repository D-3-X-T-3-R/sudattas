import { createServer } from "node:http";

const port = Number(process.env.PLAYWRIGHT_READINESS_PORT ?? 3101);

createServer((req, res) => {
  const ready = req.method === "GET" && req.url === "/ready";
  res.writeHead(ready ? 200 : 404, { "Content-Type": "text/plain" });
  res.end(ready ? "ready" : "Unsupported fixture request");
}).listen(port, "127.0.0.1");
