// Optional desktop, mobile, persistence, export and PDF checks. See README.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const { resolve } = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright");

const input = process.argv[2] || "docs/index.html";
const url = input.startsWith("https://") ? input : pathToFileURL(resolve(input)).href;
const base = new URL(".", url).href;
const issues = [];

async function download(page, button) {
  const pending = page.waitForEvent("download");
  await page.click(button);
  const file = await pending;
  return fs.readFile(await file.path(), "utf8");
}

async function printPdf(page, expectedCount) {
  const pdfjs = await import(pathToFileURL(require.resolve("pdfjs-dist/legacy/build/pdf.mjs")).href);
  const bytes = await page.pdf({ format: "Letter", printBackground: true });
  const pdf = await pdfjs.getDocument({ data: new Uint8Array(bytes), verbosity: 0 }).promise;
  assert.equal(pdf.numPages, 1);
  const first = await pdf.getPage(1);
  const text = (await first.getTextContent()).items.map((item) => item.str).join(" ");
  const ops = await first.getOperatorList();
  const imageCount = ops.fnArray.filter((n) => n === pdfjs.OPS.paintImageXObject).length;
  assert.equal(imageCount, expectedCount, "printed thumbnail count");
  assert.match(text, /Still Forms/);
  assert.match(text, /Cover photo/);
  assert.match(text, /012/);
  assert.doesNotMatch(text, /Export choices|Print sheet|Help/);
  if (expectedCount === 2) assert.doesNotMatch(text, /SUM|002/);
  else assert.match(text, /SUM/);
  await pdf.destroy();
}

async function check(page) {
  page.setDefaultTimeout(10000);
  page.on("pageerror", (e) => issues.push(e.message));
  page.on("console", (msg) => { if (msg.type() === "error") issues.push(msg.text()); });
  page.on("request", (req) => {
    if (!req.url().startsWith(base) && !req.url().startsWith("blob:")) issues.push(req.url());
  });
  await page.goto(url);
  const text = (selector) => page.locator(selector).textContent();
  const count = () => page.locator("#grid li:visible").count();
  const button = (name) => page.getByRole("button", { name, exact: true });
  const note = page.locator("#note");
  const close = () => page.keyboard.press("Escape");

  assert.equal(await text("h1"), "Still Forms");
  assert.equal(await count(), 12);
  assert.equal(await text("#count"), "0");
  await page.click("#export");
  assert(await page.isDisabled("#json"));
  await close();
  await page.click("#picks");
  assert(await page.isVisible("#empty"));
  assert(await page.isDisabled("#print"));
  await page.click("#show-all");
  await button("Small thumbnails").click();
  assert.equal(await page.locator("#grid").evaluate((g) => getComputedStyle(g).gridTemplateColumns.split(" ").length), 4);
  await button("Large thumbnails").click();
  await button("View photo 001").click();
  await page.keyboard.press("s");
  await page.keyboard.press("ArrowLeft");
  assert.equal(await text("#view-title"), "Photo 012");
  await page.keyboard.press("s");
  await page.keyboard.press("ArrowRight");
  assert.equal(await text("#view-title"), "Photo 001");
  await note.fill("Cover photo");
  await note.press("ArrowLeft");
  assert.equal(await text("#view-title"), "Photo 001");
  await close();
  await button("Add note to 002").click();
  assert(await note.evaluate((el) => el === document.activeElement));
  const formula = '=SUM(1,2)\n"quoted" <img src="invalid" onerror="alert(1)">';
  await note.fill(formula);
  await close();
  await page.reload();
  assert.equal(await text("#count"), "2");
  await button("Edit note on 002").click();
  assert.equal(await note.inputValue(), formula);
  await close();
  await page.click("#picks");
  assert.equal(await count(), 2);
  await button("View photo 012").click();
  await page.keyboard.press("ArrowRight");
  assert.equal(await text("#view-title"), "Photo 001");
  await close();

  // Intercept the print dialog, then render the real print stylesheet to PDF.
  await page.evaluate(() => { window.print = () => { window.printCalled = true; }; });
  await page.click("#print");
  await page.waitForFunction(() => window.printCalled);
  await printPdf(page, 2);
  await page.click("#all");
  await page.evaluate(() => { window.printCalled = false; });
  await page.click("#print");
  await page.waitForFunction(() => window.printCalled);
  await printPdf(page, 12);
  await page.click("#export");
  const jsonText = await download(page, "#json");
  const json = JSON.parse(jsonText);
  assert.deepEqual(json.photos, [
    { id: 1, selected: true, note: "Cover photo" },
    { id: 2, selected: false, note: formula },
    { id: 12, selected: true, note: "" }
  ]);
  assert.deepEqual(Object.keys(json).sort(), ["gallery", "photos", "version"]);
  assert.doesNotMatch(jsonText, /originals|\.png|\.jpg|sha256/);
  if (process.argv[3]) await fs.writeFile(process.argv[3], jsonText, { flag: "wx" });
  const csv = await download(page, "#csv");
  assert.match(csv, /P002,no,"'=SUM\(1,2\) ""quoted""/);
  assert.equal(csv.trim().split("\r\n").length, 4);
  await close();

  await page.click("#help");
  await page.click("#clear");
  await page.click("#cancel");
  assert.equal(await text("#count"), "2");
  await page.click("#clear");
  await page.click("#apply");
  assert.equal(await text("#count"), "0");
  await page.click("#help");
  const upload = async (body) => page.setInputFiles("#file", {
    name: "choices.json", mimeType: "application/json", buffer: Buffer.from(body),
  });
  await upload("bogus");
  await page.getByText("Choose a valid JSON file.").waitFor();
  await upload(JSON.stringify({ ...json, gallery: "different" }));
  await page.getByText("Choose a JSON export from this exact gallery.").waitFor();
  assert(await page.isHidden("#confirm"));
  await upload(jsonText);
  await page.click("#apply");
  assert.equal(await text("#count"), "2");

  for (const width of [320, 360, 390, 430, 680, 768, 1024, 1536]) {
    await page.setViewportSize({ width, height: 844 });
    for (const layout of ["#small", "#large"]) {
      await page.click(layout);
      assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "overflow at " + width);
    }
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await button("View photo 001").click();
  await page.click("#next");
  assert.equal(await text("#view-title"), "Photo 002");
  await page.click("#choose");
  await page.locator("#viewer [data-close]").click();
  assert.equal(await text("#count"), "3");
  await page.addInitScript(() => Object.defineProperty(window, "localStorage", {
    get() { throw new Error("storage disabled by test"); },
  }));
  await page.reload();
  assert(await page.isVisible("#storage"));
  await button("Select 001").click();
  await page.click("#export");
  assert.equal(JSON.parse(await download(page, "#json")).photos[0].id, 1);
  assert.deepEqual(issues, []);
}

(async () => {
  const browser = await chromium.launch({ channel: process.env.CHROME_CHANNEL || "chrome" });
  try {
    const page = await browser.newPage({ viewport: { width: 1536, height: 1024 } });
    await check(page);
    console.log("Gallery controls, feedback exchange, local storage, responsive layout and PDFs passed.");
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error, issues);
  process.exitCode = 1;
});
