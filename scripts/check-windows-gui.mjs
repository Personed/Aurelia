import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const [executable, screenshot] = process.argv.slice(2);
assert(executable && screenshot, "Usage: node scripts/check-windows-gui.mjs EXE SCREENSHOT");

const loopback = "127.0.0.1";
const portProbe = createServer().listen(0, loopback);
await once(portProbe, "listening");
const { port } = portProbe.address();
await new Promise((done) => portProbe.close(done));

const workspace = await mkdtemp(join(tmpdir(), "aurelia-gui-"));
const app = spawn(resolve(executable), [], {
    // A packaged app must also work when launched outside its own directory.
    cwd: workspace,
    env: {
        ...process.env,
        AURELIA_CONFIG_DIR: join(workspace, "config"),
        WEBVIEW2_USER_DATA_FOLDER: join(workspace, "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
    stdio: "ignore",
});
let launchError;
app.on("error", (error) => { launchError = error; });

async function waitForPage() {
    const deadline = Date.now() + 30_000;
    while (Date.now() < deadline) {
        if (launchError) throw launchError;
        assert.equal(app.exitCode, null, "Aurelia exited before WebView2 was ready");
        try {
            const response = await fetch(`http://${loopback}:${port}/json/list`, {
                signal: AbortSignal.timeout(1000),
            });
            const pages = await response.json();
            const page = pages.find(({ type, url, webSocketDebuggerUrl }) =>
                type === "page" && new URL(url).hostname === "dioxus.index.html"
                && webSocketDebuggerUrl);
            if (page) return page.webSocketDebuggerUrl;
        } catch {
            // WebView2 can take a moment to accept debugger connections.
        }
        await delay(250);
    }
    throw new Error("The Aurelia page did not open in WebView2");
}

// Evaluated inside the real Aurelia window. Check loaded sheets, imported
// rules, and the result of applying them to the visible login screen.
function inspectLogin() {
    const evidence = {
        stylesheets: [...document.querySelectorAll('link[rel="stylesheet"]')]
            .map((link) => link.href),
    };
    try {
        const sheetFor = (path) => [...document.styleSheets].find((sheet) =>
            sheet.href && new URL(sheet.href).pathname === path && sheet.cssRules.length > 0);
        const root = sheetFor("/assets/spacetheme/css/root.css");
        const library = sheetFor("/assets/spacetheme/css/libraryroot.custom.css");
        const adapter = sheetFor("/assets/aurelia-gui.css");
        const imports = [...(library?.cssRules ?? [])].filter((rule) => rule.type === CSSRule.IMPORT_RULE);
        evidence.loadedSheets = [root, library, adapter].map(Boolean);
        evidence.libraryImports = imports.map((rule) => [rule.href, rule.styleSheet?.cssRules.length || 0]);
        const shell = document.querySelector(".aurelia-auth-shell");
        const content = shell?.querySelector(".auth-content");
        const button = shell?.querySelector(".auth-primary:not([disabled])");
        evidence.background = shell && getComputedStyle(shell).backgroundColor;
        evidence.palette = getComputedStyle(document.documentElement).getPropertyValue("--st-background").trim();
        evidence.layout = content && getComputedStyle(content).display;
        const rect = button?.getBoundingClientRect();
        evidence.signInVisible = Boolean(rect && rect.width > 0 && rect.height > 0
            && rect.bottom <= innerHeight && getComputedStyle(button).visibility === "visible");
        evidence.passed = evidence.loadedSheets.every(Boolean)
            && imports.length > 0 && evidence.libraryImports.every(([, rules]) => rules > 0)
            && evidence.background === "rgb(10, 10, 10)" && evidence.palette === "10, 10, 10"
            && evidence.layout === "grid" && evidence.signInVisible;
    } catch (error) {
        evidence.error = error.message;
    }
    return evidence;
}

let socket;
try {
    socket = new WebSocket(await waitForPage());
    await once(socket, "open", { signal: AbortSignal.timeout(5000) });

    let requestId = 0;
    async function command(method, params) {
        const id = ++requestId;
        const signal = AbortSignal.timeout(5000);
        return new Promise((accept, reject) => {
            signal.addEventListener("abort", () => reject(new Error(`${method} timed out`)), { once: true });
            const receive = ({ data }) => {
                const response = JSON.parse(data);
                if (response.id !== id) return;
                socket.removeEventListener("message", receive);
                if (response.error) reject(new Error(JSON.stringify(response.error)));
                else accept(response.result);
            };
            socket.addEventListener("message", receive, { signal });
            socket.send(JSON.stringify({ id, method, params }));
        });
    }

    let evidence;
    const deadline = Date.now() + 20_000;
    do {
        const response = await command("Runtime.evaluate", {
            expression: `(${inspectLogin.toString()})()`,
            returnByValue: true,
        });
        evidence = response.result.value;
        if (evidence.passed) break;
        await delay(250);
    } while (Date.now() < deadline);

    const { data } = await command("Page.captureScreenshot", { format: "png" });
    await mkdir(dirname(screenshot), { recursive: true });
    await writeFile(screenshot, data, "base64");
    console.log(JSON.stringify(evidence, null, 2));
    assert(evidence.passed, "The login in WebView2 did not have the SpaceTheme styles applied");
} finally {
    socket?.close();
    app.kill();
}
