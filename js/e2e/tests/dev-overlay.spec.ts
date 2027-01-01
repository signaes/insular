import { test, expect } from '@playwright/test';

const SITE_ORIGIN = 'http://127.0.0.1:8768';

declare global {
  interface Window {
    __overlayTexts?: string[];
    __overlayXss?: boolean;
  }
}

test('SSE transport errors do not show the build-error overlay', async ({
  page,
}) => {
  let connections = 0;
  await page.route('**/__insular_events__', (route) => {
    connections += 1;
    return route.abort();
  });

  await page.goto(`${SITE_ORIGIN}/`);
  await expect.poll(() => connections).toBeGreaterThanOrEqual(1);
  await page.waitForTimeout(300);

  await expect(page.locator('#__insular_overlay__')).toHaveCount(0);
  await expect(page.locator('body')).not.toContainText('Build error');
  await expect(page.locator('body')).not.toContainText('undefined');
});

test('a build-error event shows the error and a clear event removes it', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const texts: string[] = [];
    window.__overlayTexts = texts;
    const observer = new MutationObserver((records) => {
      for (const record of records) {
        for (const node of record.addedNodes) {
          if (
            node instanceof HTMLElement &&
            node.id === '__insular_overlay__'
          ) {
            texts.push(node.textContent ?? '');
          }
        }
      }
    });
    observer.observe(document, { childList: true, subtree: true });
  });

  let connections = 0;
  await page.route('**/__insular_events__', (route) => {
    connections += 1;
    if (connections > 1) {
      return route.abort();
    }
    return route.fulfill({
      status: 200,
      headers: {
        'content-type': 'text/event-stream',
        'cache-control': 'no-cache',
      },
      body: 'event: build-error\ndata: broken template\n\nevent: clear\ndata: \n\n',
    });
  });

  await page.goto(`${SITE_ORIGIN}/`);
  await expect.poll(() => connections).toBeGreaterThanOrEqual(1);
  await page.waitForTimeout(300);

  const overlayTexts = await page.evaluate(() => window.__overlayTexts ?? []);
  expect(
    overlayTexts.some(
      (text) =>
        text.includes('Build error') && text.includes('broken template'),
    ),
  ).toBe(true);
  await expect(page.locator('#__insular_overlay__')).toHaveCount(0);
});

test('a build-error payload containing HTML renders as literal text', async ({
  page,
}) => {
  const payload = '<img src=x onerror="window.__overlayXss = true">';
  await page.addInitScript(() => {
    window.__overlayXss = false;
  });

  await page.route('**/__insular_events__', (route) =>
    route.fulfill({
      status: 200,
      headers: {
        'content-type': 'text/event-stream',
        'cache-control': 'no-cache',
      },
      body: `event: build-error\ndata: ${payload}\n\n`,
    }),
  );

  await page.goto(`${SITE_ORIGIN}/`);
  const overlay = page.locator('#__insular_overlay__');
  await expect(overlay).toContainText('Build error');
  await expect(overlay).toContainText(payload);
  await expect(overlay.locator('img')).toHaveCount(0);
  expect(await page.evaluate(() => window.__overlayXss)).toBe(false);
});
