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

test.describe('SVG path motion in gallery', () => {
  test('stroke draw and motion along path finish at their targets', async ({
    page,
  }) => {
    await page.goto(
      '/component/components/svg-motion-card/svg-motion-card.html',
    );

    const track = page.locator('.svg-motion-card__track').first();
    const dot = page.locator('.svg-motion-card__dot').first();
    await expect(track).toHaveAttribute('data-insular-motion-ready', '');
    await expect(track).toHaveAttribute('stroke-dashoffset', '0');
    await expect(track).toHaveAttribute('pathLength', '1');
    await expect(track).toHaveAttribute('stroke-dasharray', '1');
    await expect(dot).toHaveAttribute('data-insular-motion-ready', '');
    await expect
      .poll(() =>
        dot.evaluate((element) => (element as SVGElement).style.offsetDistance),
      )
      .toBe('100%');
    const offsetPath = await dot.evaluate(
      (element) => getComputedStyle(element).offsetPath,
    );
    expect(offsetPath).toContain('path(');
  });

  test('reduced motion jumps path presets to their final state', async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto(
      '/component/components/svg-motion-card/svg-motion-card.html',
    );

    const track = page.locator('.svg-motion-card__track').first();
    const dot = page.locator('.svg-motion-card__dot').first();
    await expect(track).toHaveAttribute('stroke-dashoffset', '0');
    await expect
      .poll(() =>
        dot.evaluate((element) => (element as SVGElement).style.offsetDistance),
      )
      .toBe('100%');
  });

  test('no-JavaScript safety style reveals path motion at its final state', async ({
    browser,
  }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    try {
      await page.goto(
        '/component/components/svg-motion-card/svg-motion-card.html',
      );
      const track = page.locator('.svg-motion-card__track').first();
      const dot = page.locator('.svg-motion-card__dot').first();
      await expect
        .poll(() =>
          track.evaluate(
            (element) => getComputedStyle(element).strokeDashoffset,
          ),
        )
        .toBe('0px');
      await expect
        .poll(() =>
          dot.evaluate((element) => getComputedStyle(element).offsetDistance),
        )
        .toBe('100%');
    } finally {
      await context.close();
    }
  });
});
