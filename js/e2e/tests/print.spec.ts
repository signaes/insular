import { test, expect, type Page } from '@playwright/test';

const GALLERY_ORIGIN = 'http://127.0.0.1:8767';
const SITE_ORIGIN = 'http://127.0.0.1:8768';

async function expectLiteralPageMargin(page: Page) {
  const margins = await page.evaluate(() => {
    const result: string[] = [];
    const isGroupingRule = (rule: CSSRule): rule is CSSGroupingRule =>
      'cssRules' in rule;
    const visit = (rules: CSSRuleList) => {
      for (const rule of Array.from(rules)) {
        if (rule instanceof CSSPageRule) {
          result.push(rule.style.margin);
        }
        if (isGroupingRule(rule)) {
          visit(rule.cssRules);
        }
      }
    };
    for (const sheet of Array.from(document.styleSheets)) {
      visit(sheet.cssRules);
    }
    return result;
  });

  expect(margins).toEqual(['2cm']);
}

test.describe('print media', () => {
  test('gallery index hides chrome and uses a literal @page margin', async ({
    page,
  }) => {
    await page.goto(`${GALLERY_ORIGIN}/`);
    await page.emulateMedia({ media: 'print', colorScheme: 'dark' });

    await expect(page.locator('header')).toBeHidden();
    await expect(page.locator('main')).toBeVisible();
    await expectLiteralPageMargin(page);

    const styles = await page.evaluate(() => ({
      colorScheme: getComputedStyle(document.documentElement).colorScheme,
      bodyMaxWidth: getComputedStyle(document.body).maxWidth,
    }));
    expect(styles.colorScheme).toBe('light');
    expect(styles.bodyMaxWidth).toBe('none');
  });

  test('gallery component page hides chrome and avoids breaking variants', async ({
    page,
  }) => {
    await page.goto(
      `${GALLERY_ORIGIN}/component/components/shadcn/card/card.html`,
    );
    await page.emulateMedia({ media: 'print' });

    await expect(page.locator('body > header')).toBeHidden();
    await expect(page.locator('.theme-toolbar')).toBeHidden();
    await expect(page.locator('details').first()).toBeHidden();
    await expect(page.locator('.variant').first()).toBeVisible();
    await expect(page.locator('.shadcn-card__header').first()).toBeVisible();

    const breakInside = await page
      .locator('.variant')
      .first()
      .evaluate((element) => getComputedStyle(element).breakInside);
    expect(breakInside).toBe('avoid');
  });

  test('example site hides navigation and uses a literal @page margin', async ({
    page,
  }) => {
    await page.goto(`${SITE_ORIGIN}/`);
    await page.emulateMedia({ media: 'print' });

    await expect(page.locator('nav')).toBeHidden();
    await expect(page.locator('aside')).toBeHidden();
    await expect(page.locator('main')).toBeVisible();
    await expectLiteralPageMargin(page);

    const bodyMaxWidth = await page.evaluate(
      () => getComputedStyle(document.body).maxWidth,
    );
    expect(bodyMaxWidth).toBe('none');
  });
});
