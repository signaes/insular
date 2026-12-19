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

  test('dialog closes when overlay is clicked', async ({ page }) => {
    await page.goto('/component/components/shadcn/dialog/dialog.html');

    const dialog = page.locator('.shadcn-dialog');
    await domClick(dialog.locator('text=Open Dialog'));
    await expect(dialog).toHaveClass(/open/);

    await domClick(dialog.locator('.shadcn-dialog__overlay'));
    await expect(dialog).not.toHaveClass(/open/);
  });

  test('bridge get loads partial into target', async ({ page }) => {
    await page.goto('/component/components/bridge-demo/bridge-demo.html');

    const target = page.locator('#bridge-demo-target');
    await expect(target).toBeEmpty();

    await domClick(page.locator('.bridge-demo button'));
    await expect(target.locator('.bridge-demo-loaded')).toBeVisible();
    await expect(target).toContainText('Loaded from bridge!');
  });

  test('bridge get sends X-Insular-Bridge header', async ({ page }) => {
    let bridgeHeader: string | null = null;

    await page.route(
      '/__gallery_bridge/partial.html',
      async (route, request) => {
        bridgeHeader = await request.headerValue('X-Insular-Bridge');
        await route.continue();
      },
    );

    await page.goto('/component/components/bridge-demo/bridge-demo.html');
    await domClick(page.locator('.bridge-demo button'));
    await page.locator('#bridge-demo-target .bridge-demo-loaded').waitFor();

    expect(bridgeHeader).toBe('1');
  });
});
