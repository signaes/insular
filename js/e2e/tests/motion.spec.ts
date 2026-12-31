import { test, expect, type Page } from '@playwright/test';

async function motionTransform(page: Page, selector: string): Promise<string> {
  return page
    .locator(selector)
    .first()
    .evaluate((element) => {
      return (element as HTMLElement).style.transform;
    });
}

test.describe('declarative motion in gallery', () => {
  test('enter animation finishes at the target style and gestures animate', async ({
    page,
  }) => {
    await page.goto('/component/components/motion-card/motion-card.html');

    const card = page.locator('.motion-card').first();
    await expect(card).toBeVisible();
    await expect(card).toHaveCSS('opacity', '1');
    await expect
      .poll(() => motionTransform(page, '.motion-card'))
      .toContain('translateY(0px)');

    await card.dispatchEvent('pointerenter');
    await expect
      .poll(() => motionTransform(page, '.motion-card'))
      .toContain('scale(1.04)');

    await card.dispatchEvent('pointerdown');
    await expect
      .poll(() => motionTransform(page, '.motion-card'))
      .toContain('scale(0.96)');

    await card.dispatchEvent('pointerup');
    await expect
      .poll(() => motionTransform(page, '.motion-card'))
      .toContain('scale(1.04)');

    await card.dispatchEvent('pointerleave');
    await expect
      .poll(() => motionTransform(page, '.motion-card'))
      .not.toContain('scale(');
  });

  test('reduced motion jumps to the final state without animating gestures', async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/component/components/motion-card/motion-card.html');

    const card = page.locator('.motion-card').first();
    await expect(card).toBeVisible();
    await expect(card).toHaveCSS('opacity', '1');
    await expect(card).toHaveAttribute('data-insular-motion-ready', '');

    await card.dispatchEvent('pointerenter');
    expect(await motionTransform(page, '.motion-card')).toBe('translateY(0px)');
  });

  test('pages without motion do not load motion styles or scripts', async ({
    page,
  }) => {
    await page.goto('/component/components/counter/counter.html');

    const hasMotion = await page.evaluate(() => ({
      attributes: document.querySelectorAll('[data-insular-motion]').length,
      style: document.body.innerHTML.includes('prefers-reduced-motion'),
      scripts: Array.from(document.querySelectorAll('script')).some((script) =>
        (script.textContent ?? '').includes('mountMotion'),
      ),
    }));

    expect(hasMotion).toEqual({ attributes: 0, style: false, scripts: false });
  });
});
