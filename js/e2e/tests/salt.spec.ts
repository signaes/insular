import { test, expect } from '@playwright/test';

test.describe('salt interactivity in gallery', () => {
  test('switch toggles checked class', async ({ page }) => {
    await page.goto('/component/components/shadcn/switch/switch.html');

    const button = page.locator('.shadcn-switch');
    await expect(button).not.toHaveClass(/checked/);

    await button.click();
    await expect(button).toHaveClass(/checked/);

    await button.click();
    await expect(button).not.toHaveClass(/checked/);
  });

  test('checkbox toggles checked class', async ({ page }) => {
    await page.goto('/component/components/shadcn/checkbox/checkbox.html');

    const checkbox = page.locator('.shadcn-checkbox');
    const box = checkbox.locator('.shadcn-checkbox__box');
    await expect(checkbox).not.toHaveClass(/checked/);

    await box.click();
    await expect(checkbox).toHaveClass(/checked/);

    await box.click();
    await expect(checkbox).not.toHaveClass(/checked/);
  });

  test('dialog opens and closes', async ({ page }) => {
    await page.goto('/component/components/shadcn/dialog/dialog.html');

    const dialog = page.locator('.shadcn-dialog');
    await expect(dialog).not.toHaveClass(/open/);

    await dialog.locator('text=Open Dialog').click();
    await expect(dialog).toHaveClass(/open/);

    await dialog.locator('text=Close').click();
    await expect(dialog).not.toHaveClass(/open/);
  });
});
