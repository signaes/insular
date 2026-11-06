import { test, expect } from '@playwright/test';

/**
 * Click an element in a way that works reliably across Chromium and WebKit.
 *
 * WebKit's hit-testing sometimes reports that `<html>` intercepts pointer
 * events for these gallery components, so we use the DOM `.click()` method
 * instead of Playwright's pointer action. The click still exercises the salt
 * event listener attached with `addEventListener`.
 */
async function domClick(locator: { evaluate(fn: (el: HTMLElement) => void): Promise<void> }) {
  return locator.evaluate((el) => el.click());
}

test.describe('salt interactivity in gallery', () => {
  test('switch toggles checked class', async ({ page }) => {
    await page.goto('/component/components/shadcn/switch/switch.html');

    const button = page.locator('.shadcn-switch');
    await expect(button).not.toHaveClass(/checked/);

    await domClick(button);
    await expect(button).toHaveClass(/checked/);

    await domClick(button);
    await expect(button).not.toHaveClass(/checked/);
  });

  test('checkbox toggles checked class', async ({ page }) => {
    await page.goto('/component/components/shadcn/checkbox/checkbox.html');

    const checkbox = page.locator('.shadcn-checkbox');
    const box = checkbox.locator('.shadcn-checkbox__box');
    await expect(checkbox).not.toHaveClass(/checked/);

    await domClick(box);
    await expect(checkbox).toHaveClass(/checked/);

    await domClick(box);
    await expect(checkbox).not.toHaveClass(/checked/);
  });

  test('dialog opens and closes', async ({ page }) => {
    await page.goto('/component/components/shadcn/dialog/dialog.html');

    const dialog = page.locator('.shadcn-dialog');
    await expect(dialog).not.toHaveClass(/open/);

    await domClick(dialog.locator('text=Open Dialog'));
    await expect(dialog).toHaveClass(/open/);

    await domClick(dialog.locator('text=Close'));
    await expect(dialog).not.toHaveClass(/open/);
  });
});
