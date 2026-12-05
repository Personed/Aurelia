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
        const regular = sheetFor("/assets/spacetheme/css/regular.css");
        const startup = sheetFor("/assets/spacetheme/css/startupLogin.custom.css");
        const library = sheetFor("/assets/spacetheme/css/libraryroot.custom.css");
        const adapter = sheetFor("/assets/aurelia-gui.css");
        const imports = [...(library?.cssRules ?? [])].filter((rule) => rule.type === CSSRule.IMPORT_RULE);
        evidence.loadedSheets = [root, regular, startup, library, adapter].map(Boolean);
        evidence.libraryImports = imports.map((rule) => [rule.href, rule.styleSheet?.cssRules.length || 0]);
        const shell = document.querySelector(".aurelia-auth-shell");
        const content = shell?.querySelector(".auth-content");
        const card = shell?.querySelector(".auth-card")?.getBoundingClientRect();
        const button = shell?.querySelector(".auth-primary:not([disabled])");
        evidence.background = shell && getComputedStyle(shell).backgroundColor;
        evidence.palette = getComputedStyle(document.documentElement).getPropertyValue("--st-background").trim();
        evidence.borderRadius = getComputedStyle(document.documentElement).getPropertyValue("--st-border-radius").trim();
        evidence.layout = content && getComputedStyle(content).display;
        evidence.loginFits = Boolean(card && card.left >= 0 && card.right <= innerWidth
            && shell.scrollWidth <= shell.clientWidth);
        const rect = button?.getBoundingClientRect();
        evidence.signInVisible = Boolean(rect && rect.width > 0 && rect.height > 0
            && rect.bottom <= innerHeight && getComputedStyle(button).visibility === "visible");
        evidence.passed = evidence.loadedSheets.every(Boolean)
            && imports.length > 0 && evidence.libraryImports.every(([, rules]) => rules > 0)
            && evidence.background === "rgb(10, 10, 10)" && evidence.palette === "10, 10, 10"
            && evidence.borderRadius === "8px"
            && evidence.layout === "grid" && evidence.signInVisible && evidence.loginFits;
    } catch (error) {
        evidence.error = error.message;
    }
    return evidence;
}

const deadline = Date.now() + 15000;
let evidence = inspectLogin();
while (!evidence.passed && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 250));
    evidence = inspectLogin();
}
return evidence;
