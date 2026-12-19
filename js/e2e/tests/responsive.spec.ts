import { test, expect, type Page } from '@playwright/test';

const WIDTHS = [375, 768, 1440] as const;

const GALLERY_ORIGIN = 'http://127.0.0.1:8767';
const SITE_ORIGIN = 'http://127.0.0.1:8768';

interface PageCase {
  name: string;
  url: string;
  expectBand: boolean;
}

const PAGES: PageCase[] = [
  { name: 'gallery index', url: `${GALLERY_ORIGIN}/`, expectBand: false },
  {
    name: 'gallery shadcn card',
    url: `${GALLERY_ORIGIN}/component/components/shadcn/card/card.html`,
    expectBand: false,
  },
  {
    name: 'gallery counter',
    url: `${GALLERY_ORIGIN}/component/components/counter/counter.html`,
    expectBand: false,
  },
  {
    name: 'gallery avatar',
    url: `${GALLERY_ORIGIN}/component/components/avatar.html`,
    expectBand: false,
  },
  { name: 'example site home', url: `${SITE_ORIGIN}/`, expectBand: true },
  {
    name: 'example site about',
    url: `${SITE_ORIGIN}/about/`,
    expectBand: false,
  },
];

async function expectNoHorizontalScroll(page: Page) {
  const metrics = await page.evaluate(() => {
    const doc = document.documentElement;
    const body = document.body;
    return {
      innerWidth: window.innerWidth,
      scrollWidth: doc.scrollWidth,
      bodyScrollWidth: body.scrollWidth,
    };
  });

  expect(
    metrics.scrollWidth,
    `document scrollWidth ${metrics.scrollWidth} exceeds viewport ${metrics.innerWidth}`,
  ).toBeLessThanOrEqual(metrics.innerWidth + 1);
  expect(
    metrics.bodyScrollWidth,
    `body scrollWidth ${metrics.bodyScrollWidth} exceeds viewport ${metrics.innerWidth}`,
  ).toBeLessThanOrEqual(metrics.innerWidth + 1);
}

async function expectNoElementWiderThanViewport(page: Page) {
  const offenders = await page.evaluate(() => {
    const viewportWidth = window.innerWidth;
    const results: Array<{
      tag: string;
      id: string;
      className: string;
      width: number;
      left: number;
      right: number;
    }> = [];

    for (const element of document.body.querySelectorAll('*')) {
      if (element.closest('script, style, link, meta, title, head')) {
        continue;
      }

      const style = getComputedStyle(element);
      if (style.display === 'none' || style.visibility === 'hidden') {
        continue;
      }

      const rect = element.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) {
        continue;
      }

      const tooWide = rect.width > viewportWidth + 0.5;
      const pastLeft = rect.left < -0.5;
      const pastRight = rect.right > viewportWidth + 0.5;
      if (!tooWide && !pastLeft && !pastRight) {
        continue;
      }

      results.push({
        tag: element.tagName.toLowerCase(),
        id: element.id,
        className:
          typeof element.className === 'string' ? element.className : '',
        width: rect.width,
        left: rect.left,
        right: rect.right,
      });
    }

    return results;
  });

  expect(
    offenders,
    `elements wider than the ${await page.evaluate(() => window.innerWidth)}px viewport`,
  ).toEqual([]);
}

async function expectImagesContained(page: Page) {
  const offenders = await page.evaluate(() => {
    const viewportWidth = window.innerWidth;
    const results: Array<{
      src: string;
      alt: string;
      left: number;
      right: number;
      width: number;
    }> = [];

    for (const image of Array.from(document.images)) {
      const style = getComputedStyle(image);
      if (style.display === 'none' || style.visibility === 'hidden') {
        continue;
      }

      const rect = image.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) {
        continue;
      }

      if (
        rect.left >= -0.5 &&
        rect.right <= viewportWidth + 0.5 &&
        rect.width <= viewportWidth + 0.5
      ) {
        continue;
      }

      results.push({
        src: image.getAttribute('src') ?? '',
        alt: image.getAttribute('alt') ?? '',
        left: rect.left,
        right: rect.right,
        width: rect.width,
      });
    }

    return results;
  });

  expect(offenders, 'images that overflow the viewport').toEqual([]);
}

interface BandMetrics {
  label: string;
  columns: number;
  stacked: boolean;
  childCount: number;
}

/**
 * A multi-column band opts into the `data-band` marker. At 375 and 768 the
 * band's children must collapse to a single column; at 1440 the band must use
 * multiple columns. The check is generic so pages without a band pass while any
 * future band is held to the responsive contract.
 */
async function expectBandsCollapse(
  page: Page,
  width: number,
): Promise<BandMetrics[]> {
  const bands = await page.evaluate((viewportWidth) => {
    const results: Array<{
      label: string;
      columns: number;
      stacked: boolean;
      childCount: number;
    }> = [];

    for (const band of Array.from(
      document.querySelectorAll<HTMLElement>('[data-band]'),
    )) {
      const children = Array.from(band.children).filter(
        (child): child is HTMLElement => {
          const rect = child.getBoundingClientRect();
          const style = getComputedStyle(child);
          return (
            style.display !== 'none' &&
            style.visibility !== 'hidden' &&
            rect.width > 0 &&
            rect.height > 0
          );
        },
      );

      if (children.length === 0) {
        continue;
      }

      const style = getComputedStyle(band);
      let columns = 1;
      if (style.display === 'grid') {
        const tracks = style.gridTemplateColumns
          .trim()
          .split(/\s+/)
          .filter(Boolean);
        columns = Math.max(1, tracks.length);
      } else if (
        style.display === 'flex' &&
        style.flexDirection.startsWith('row')
      ) {
        columns = new Set(
          children.map((child) =>
            Math.round(child.getBoundingClientRect().left),
          ),
        ).size;
      }

      let stacked = true;
      const firstLeft = children[0].getBoundingClientRect().left;
      let previousBottom = children[0].getBoundingClientRect().bottom;
      for (let index = 1; index < children.length; index += 1) {
        const rect = children[index].getBoundingClientRect();
        const sameColumn = Math.abs(rect.left - firstLeft) <= 1;
        const belowPrevious = rect.top >= previousBottom - 1;
        if (!sameColumn || !belowPrevious) {
          stacked = false;
        }
        previousBottom = Math.max(previousBottom, rect.bottom);
      }

      results.push({
        label: `${band.tagName.toLowerCase()}${band.className ? `.${band.className.trim().split(/\s+/).join('.')}` : ''}`,
        columns,
        stacked,
        childCount: children.length,
      });

      if (viewportWidth < 1024 && children.length > 1) {
        if (!stacked || columns > 1) {
          results[results.length - 1].stacked = false;
        }
      }
    }

    return results;
  }, width);

  for (const band of bands) {
    if (width < 1024) {
      expect(
        band.stacked,
        `${band.label} should collapse to one column at ${width}px`,
      ).toBe(true);
      expect(
        band.columns,
        `${band.label} should have one column at ${width}px`,
      ).toBe(1);
    } else {
      expect(
        band.columns,
        `${band.label} should use multiple columns at ${width}px`,
      ).toBeGreaterThan(1);
    }
  }

  return bands;
}

for (const pageCase of PAGES) {
  test.describe(`responsive layout: ${pageCase.name}`, () => {
    for (const width of WIDTHS) {
      test(`renders without overflow at ${width}px`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await page.goto(pageCase.url);

        await expect(page.locator('meta[name="viewport"]')).toHaveAttribute(
          'content',
          'width=device-width, initial-scale=1.0',
        );

        await expectNoHorizontalScroll(page);
        await expectNoElementWiderThanViewport(page);
        await expectImagesContained(page);
        const bands = await expectBandsCollapse(page, width);
        if (pageCase.expectBand) {
          expect(
            bands.length,
            'expected at least one data-band',
          ).toBeGreaterThan(0);
        }
      });
    }
  });
}
