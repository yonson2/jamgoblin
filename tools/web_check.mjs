// Opens a web build of the new template in Chrome with no window, presses Play, and fails when the
// game's world is not drawn: `node --experimental-websocket tools/web_check.mjs <folder> <picture>`.
// CHROME is the browser's program file.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";

const [folder, picture] = process.argv.slice(2);
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
// The screens' text and buttons alone have about 20 colors.
const WORLD_COLORS = 60;
const wait = (ms) => new Promise((done) => setTimeout(done, ms));

const server = createServer((request, response) => {
  const path = new URL(request.url, "http://game").pathname;
  try {
    const body = readFileSync(join(folder, normalize(path === "/" ? "/index.html" : path)));
    response.writeHead(200, { "content-type": TYPES[extname(path) || ".html"] ?? "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));

const profile = mkdtempSync(join(tmpdir(), "jg-web-"));
const chrome = spawn(
  process.env.CHROME,
  ["--headless=new", "--mute-audio", "--no-first-run", "--enable-unsafe-swiftshader", "--window-size=540,1000",
    "--remote-debugging-port=0", `--user-data-dir=${profile}`, "about:blank"],
  { stdio: ["ignore", "ignore", "pipe"] },
);
let colors = 0;
try {
  const browser = await new Promise((done, fail) => {
    let text = "";
    chrome.on("error", fail);
    chrome.on("exit", () => fail(new Error(`Chrome stopped: ${text}`)));
    chrome.stderr.on("data", (data) => {
      text += data;
      const url = text.match(/ws:\/\/([^/]+)\//);
      if (url) done(url[1]);
    });
  });
  const pages = await (await fetch(`http://${browser}/json`)).json();
  const socket = new WebSocket(pages.find((page) => page.type === "page").webSocketDebuggerUrl);
  await new Promise((done) => (socket.onopen = done));
  const answers = new Map();
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    answers.get(message.id)?.(message.result);
    if (message.method === "Runtime.exceptionThrown") console.error(message.params.exceptionDetails.text);
  };
  let id = 0;
  const send = (method, params = {}) =>
    new Promise((done) => {
      answers.set(++id, done);
      socket.send(JSON.stringify({ id, method, params }));
    });
  const evaluate = async (expression) =>
    (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
  const colorsOf = (png) => `(async () => {
    const image = await createImageBitmap(await (await fetch("data:image/png;base64,${png}")).blob());
    const context = new OffscreenCanvas(image.width, image.height).getContext("2d");
    context.drawImage(image, 0, 0);
    return new Set(new Uint32Array(context.getImageData(0, 0, image.width, image.height).data.buffer)).size;
  })()`;

  await send("Runtime.enable");
  await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/` });
  // A runner with no GPU draws slowly: tap on Play until the world is there.
  for (let tries = 0; tries < 40 && colors < WORLD_COLORS; tries++) {
    await wait(3000);
    const { data } = await send("Page.captureScreenshot");
    writeFileSync(picture, Buffer.from(data, "base64"));
    colors = await evaluate(colorsOf(data));
    const [x, y] = await evaluate("[innerWidth / 2, innerHeight * 0.53]");
    for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
      await wait(200);
    }
  }
} finally {
  chrome.kill();
  server.close();
  await wait(1000);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
console.log(`${colors} colors in ${picture}`);
if (colors < WORLD_COLORS) {
  console.error("The browser does not draw the game's world.");
  process.exit(1);
}
