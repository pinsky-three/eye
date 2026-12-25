import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const origin = process.env.EYE_URL || "http://127.0.0.1:3000";
const browser = await chromium.launch({
  args: [
    "--force-device-scale-factor=2",
    "--enable-unsafe-webgpu",
    "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader",
  ],
});
try {
  for (const backend of ["webgpu", "webgl2"]) {
    const ctx = await browser.newContext({
      viewport: { width: 466, height: 678 },
      hasTouch: true,
      deviceScaleFactor: 2,
    });
    const page = await ctx.newPage();
    const errors = [],
      modules = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("request", (r) => {
      if (r.url().endsWith(".wasm")) modules.push(r.url());
    });
    await page.goto(
      origin + (backend === "webgl2" ? "/?renderer=webgl2" : "/"),
    );
    await page.waitForFunction(
      () => document.querySelector("#status").hidden,
      null,
      { timeout: 60000 },
    );
    const open = (name) =>
      page.locator('.tools [data-dialog="' + name + '"]').click();
    const close = () => page.locator("#close").click();
    await open("compare");
    // Plot every instrument. The legend and watchlist scale by asset count,
    // independently of the number of daily samples in the archive.
    const addButtons = page.locator('#compare-rows button[aria-label^="Add "]');
    const numberToAdd = await addButtons.count();
    for (let i = 0; i < numberToAdd; i++) {
      await addButtons.first().click();
      await page.waitForFunction(
        (expected) =>
          document.querySelectorAll('#compare-rows button[aria-label^="Add "]')
            .length === expected,
        numberToAdd - i - 1,
      );
    }
    await close();
    await page.waitForFunction(
      () => document.querySelectorAll("#legend button").length === 11,
    );
    await page.locator('[data-range="0"]').click();
    await page.waitForFunction(
      () =>
        document
          .querySelector('[data-range="0"]')
          .getAttribute("aria-pressed") === "true",
    );
    const chart = page.locator("#eye");
    const r = await chart.boundingBox();
    await page.touchscreen.tap(r.x + r.width * 0.5, r.y + r.height * 0.4);
    await page.waitForFunction(
      () =>
        !document.querySelector("#inspector").hidden &&
        document.querySelector("#inspect-date").value !== "2026-12-04",
    );
    const inspected = await page.locator("#inspect-date").inputValue();
    // The DOM overview and calendar controls operate on the same bounds as the canvas.
    await open("view");
    await page.locator("#show-overview").check();
    await close();
    const left = page.locator("#start-handle");
    await left.focus();
    await page.keyboard.press("Shift+ArrowRight");
    await page.waitForFunction(
      () =>
        Number(
          document.querySelector("#start-handle").getAttribute("aria-valuenow"),
        ) >= 29,
    );
    await page.locator('[data-range="0"]').click();
    await page.waitForFunction(
      () => document.querySelector("#start-handle").getAttribute("aria-valuenow") === "0",
    );
    await page.locator("#inspect-date").fill(inspected);
    await page.locator("#inspect-date").dispatchEvent("change");
    await open("benchmark");
    await page.selectOption("#reference-select", "0");
    await page.waitForFunction(() =>
      document.querySelector("#reference").textContent.includes("pp vs PEN=X"),
    );
    await page.locator('[data-phase="true"]').click();
    await open("view");
    await page.selectOption("#projection", "layers");
    await page.selectOption("#cycles", "2");
    await close();
    await page.setViewportSize({ width: 890, height: 626 });
    await page.waitForFunction(() =>
      document.querySelector("#as-of").textContent.includes("× 2"),
    );
    assert.equal(await page.locator("#inspect-date").inputValue(), inspected);
    await open("events");
    await page.selectOption("#event-kind", "Calendar");
    await page.locator("#event-search").fill("Christmas");
    await page.locator("#results button").first().click();
    await page.waitForFunction(() =>
      document.querySelector("#inspect-date").value.endsWith("12-25"),
    );
    assert.equal(modules.length, 1);
    assert.ok(modules[0].endsWith("/" + backend + "/eye_bg.wasm"));
    assert.deepEqual(errors, []);
    console.log(
      backend +
        ": 11 instruments, 10 years, touch inspection, benchmark, 3D FFT, resize, calendar navigation",
    );
    await ctx.close();
  }
} finally {
  await browser.close();
}
