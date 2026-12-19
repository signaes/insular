import { test, expect } from '@playwright/test';

/**
 * Click an element in a way that works reliably across Chromium and WebKit.
 *
 * WebKit's hit-testing sometimes reports that `<html>` intercepts pointer
 * events for these gallery components, so we use the DOM `.click()` method
 * instead of Playwright's pointer action. The click still exercises the salt
 * event listener attached with `addEventListener`.
 */
async function domClick(locator: {
  evaluate(fn: (el: HTMLElement) => void): Promise<void>;
}) {
  return locator.evaluate((el) => el.click());
}

test.describe('salt scope targets', () => {
  test('parent scope toggles the trigger parent', async ({ page }) => {
    await page.goto('/component/components/scope-demo/scope-demo.html');

    const card = page.locator('.scope-demo__card').first();
    const toggle = card.locator('.scope-demo__toggle');

    await expect(card).not.toHaveClass(/expanded/);

    await domClick(toggle);
    await expect(card).toHaveClass(/expanded/);

    await domClick(toggle);
    await expect(card).not.toHaveClass(/expanded/);
  });

  test('siblings scope toggles every sibling except the trigger', async ({
    page,
  }) => {
    await page.goto('/component/components/scope-demo/scope-demo.html');

    const chips = page.locator('.scope-demo__chip');
    await expect(chips).toHaveCount(3);

    const chipA = chips.nth(0);
    const chipB = chips.nth(1);
    const chipC = chips.nth(2);

    await expect(chipA).not.toHaveClass(/dimmed/);
    await expect(chipB).not.toHaveClass(/dimmed/);
    await expect(chipC).not.toHaveClass(/dimmed/);

    await domClick(chipA);
    await expect(chipA).not.toHaveClass(/dimmed/);
    await expect(chipB).toHaveClass(/dimmed/);
    await expect(chipC).toHaveClass(/dimmed/);

    await domClick(chipA);
    await expect(chipA).not.toHaveClass(/dimmed/);
    await expect(chipB).not.toHaveClass(/dimmed/);
    await expect(chipC).not.toHaveClass(/dimmed/);
  });

  test('scope binding inside an island works after hydration', async ({
    page,
  }) => {
    await page.goto('/component/components/scope-island/scope-island.html');

    const card = page.locator('.scope-island__card');
    const toggle = card.locator('.scope-island__toggle');

    await expect(card).not.toHaveClass(/expanded/);

    await domClick(toggle);
    await expect(card).toHaveClass(/expanded/);

    await domClick(toggle);
    await expect(card).not.toHaveClass(/expanded/);
  });
});
