import { test, expect } from '@playwright/test';

test.describe('component gallery pages', () => {
  test('index lists components grouped by directory', async ({ page }) => {
    await page.goto('/');

    await expect(page.locator('text=Component Gallery')).toBeVisible();
    await expect(page.getByRole('link', { name: 'components/button/button.html', exact: true })).toBeVisible();
    await expect(page.getByRole('link', { name: 'components/shadcn/switch/switch.html', exact: true })).toBeVisible();
  });

  test('component page renders default and named preview variants', async ({ page }) => {
    await page.goto('/component/components/shadcn/alert/alert.html');

    await expect(page.locator('text=Default variant')).toBeVisible();
    await expect(page.locator('text=Variant: destructive')).toBeVisible();
    await expect(page.locator('.preview:has-text("Heads up!")')).toBeVisible();
    await expect(page.locator('.preview:has-text("Error")')).toBeVisible();
  });

  test('component page links its sibling css file', async ({ page }) => {
    await page.goto('/component/components/shadcn/button/button.html');

    const link = page.locator('link[rel="stylesheet"]');
    await expect(link).toHaveAttribute('href', '/css/components/shadcn/button/button.css');
  });
});
