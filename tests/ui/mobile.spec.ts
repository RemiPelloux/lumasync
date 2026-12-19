import { expect, test } from "@playwright/test";

test("an unpaired phone asks for the PC QR code instead of displaying simulated lights", async ({ page }) => {
  await page.goto("/mobile");
  await expect(page.getByRole("status")).toContainText("Scannez le QR code");
  await expect(page.getByRole("button", { name: "Démarrer l’éclairage" })).toHaveCount(0);
});

test("the phone removes pairing keys from the URL and handles a revoked key", async ({ page }) => {
  const key = "a".repeat(64);
  await page.route("**/api/state", async route => {
    expect(await route.request().headerValue("authorization")).toBe("Bearer " + key);
    await route.fulfill({status:401, body:"Scannez le nouveau QR code."});
  });
  await page.goto("/mobile#" + key);
  await expect(page.getByRole("status")).toContainText("nouveau QR code");
  expect(new URL(page.url()).hash).toBe("");
  await page.reload();
  await expect(page.getByRole("status")).toContainText("nouveau QR code");
  const replacement = "b".repeat(64);
  await page.unroute("**/api/state");
  await page.route("**/api/state", route => route.fulfill({
    status: 503,
    body: route.request().headers().authorization === "Bearer " + replacement ? "Nouveau téléphone associé" : "Ancienne clé",
  }));
  await page.goto("/mobile#" + replacement);
  await expect(page.getByRole("status")).toContainText("Nouveau téléphone associé");
  expect(new URL(page.url()).hash).toBe("");
});
