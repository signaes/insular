import { test, expect } from '@playwright/test';

/**
 * Click an element via the DOM to avoid WebKit hit-testing quirks in the
 * gallery preview frame.
 */
async function domClick(locator: {
  evaluate(fn: (el: HTMLElement) => void): Promise<void>;
}) {
  return locator.evaluate((el) => el.click());
}

test.describe('islands in gallery', () => {
  test('counter increments and decrements', async ({ page }) => {
    await page.goto('/component/components/counter/counter.html');

    const value = page.locator('.counter__value');
    await expect(value).toHaveText('0');

    await domClick(page.locator('[data-action="increment"]'));
    await expect(value).toHaveText('1');

    await domClick(page.locator('[data-action="increment"]'));
    await expect(value).toHaveText('2');

    await domClick(page.locator('[data-action="decrement"]'));
    await expect(value).toHaveText('1');
  });

  test('validated form shows errors and enables submit when valid', async ({
    page,
  }) => {
    await page.goto('/component/components/validated-form/validated-form.html');

    await expect(page.locator('.validated-form__error')).toHaveCount(0);
    await expect(page.locator('.validated-form__submit')).toBeDisabled();

    await page.fill('[data-field="name"]', 'A');
    await page.fill('[data-field="email"]', 'not-an-email');
    await page.fill('[data-field="password"]', 'short');

    await expect(page.locator('.validated-form__error')).toHaveCount(3);
    await expect(page.locator('.validated-form__submit')).toBeDisabled();

    await page.fill('[data-field="name"]', 'Ada Lovelace');
    await page.fill('[data-field="email"]', 'ada@example.com');
    await page.fill('[data-field="password"]', 'correct horse battery staple');

    await expect(page.locator('.validated-form__error')).toHaveCount(0);
    await expect(page.locator('.validated-form__submit')).toBeEnabled();
  });
});
