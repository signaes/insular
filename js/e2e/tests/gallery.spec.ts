import { test, expect } from '@playwright/test';

test.describe('component gallery pages', () => {
  test('index lists components grouped by directory', async ({ page }) => {
    await page.goto('/');

    await expect(page.locator('text=Component Gallery')).toBeVisible();
    await expect(
      page.getByRole('link', {
        name: 'components/button/button.html',
        exact: true,
      }),
    ).toBeVisible();
    await expect(
      page.getByRole('link', {
        name: 'components/shadcn/switch/switch.html',
        exact: true,
      }),
    ).toBeVisible();
    await expect(
      page.getByRole('link', {
        name: 'components/aliased-demo/aliased-demo.html',
        exact: true,
      }),
    ).toBeVisible();
    await expect(
      page.getByRole('link', {
        name: 'components/team-demo/team-demo.html',
        exact: true,
      }),
    ).toBeVisible();
  });

  test('component page renders default and named preview variants', async ({
    page,
  }) => {
    await page.goto('/component/components/shadcn/alert/alert.html');

    await expect(page.locator('text=Default variant')).toBeVisible();
    await expect(page.locator('text=Variant: destructive')).toBeVisible();
    await expect(page.locator('.preview:has-text("Heads up!")')).toBeVisible();
    await expect(page.locator('.preview:has-text("Error")')).toBeVisible();
  });

  test('component page links its sibling css file', async ({ page }) => {
    await page.goto('/component/components/shadcn/button/button.html');

    const link = page.locator('link[rel="stylesheet"]');
    await expect(link).toHaveAttribute(
      'href',
      '/css/components/shadcn/button/button.css',
    );
  });

  test('aliased import renders a nested component', async ({ page }) => {
    await page.goto('/component/components/aliased-demo/aliased-demo.html');

    await expect(page.locator('.preview:has-text("Aliased")')).toBeVisible();
    await expect(page.locator('.preview span.shadcn-badge')).toBeVisible();
  });

  test('same-named components in different directories render with aliases', async ({
    page,
  }) => {
    await page.goto('/component/components/team-demo/team-demo.html');

    await expect(page.locator('.preview:has-text("About team")')).toBeVisible();
    await expect(page.locator('.preview:has-text("Home team")')).toBeVisible();
  });

  test('component page shows theme toolbar when themes exist', async ({
    page,
  }) => {
    await page.goto('/component/components/button/button.html');

    const select = page.locator('.theme-toolbar select');
    await expect(select).toBeVisible();
    await expect(select.locator('option[value="default"]')).toHaveCount(1);
    await expect(select.locator('option[value="dark"]')).toHaveCount(1);
  });

  test('selecting a theme sets data-theme and links the css', async ({
    page,
  }) => {
    await page.goto('/component/components/button/button.html');

    await page.selectOption('.theme-toolbar select', 'dark');
    await page.waitForURL(/\?theme=dark/);

    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    const link = page.locator(
      'link[rel="stylesheet"][href="/css/themes/dark.css"]',
    );
    await expect(link).toHaveAttribute('href', '/css/themes/dark.css');
  });
});
