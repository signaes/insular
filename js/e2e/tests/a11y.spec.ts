import { test, expect, type Page } from '@playwright/test';
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import { readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { HtmlValidate } from 'html-validate';
import axe from 'axe-core';

/**
 * HTML-06/HTML-07: validate the rendered DOM and run axe-core in a real
 * browser. The audit runs once in Chromium; the other Playwright projects
 * cover layout and interaction.
 */
test.skip(
  ({ browserName }) => browserName !== 'chromium',
  'Accessibility audit runs once in Chromium',
);

const repoRoot = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '..',
  '..',
  '..',
);
const galleryOrigin = 'http://127.0.0.1:8767';
const siteOrigin = 'http://127.0.0.1:8768';
const backendOrigin = 'http://127.0.0.1:3000';

interface AxeNode {
  target: unknown[];
  failureSummary?: string;
}

interface AxeViolation {
  id: string;
  impact?: string;
  help: string;
  nodes: AxeNode[];
}

interface AxeResult {
  violations: AxeViolation[];
}

declare global {
  interface Window {
    axe: {
      run(context: unknown, options: unknown): Promise<AxeResult>;
    };
  }
}

/**
 * Rules switched off with a reason:
 * - no-trailing-whitespace: rendered output preserves source whitespace
 *   (invariant 6 in AGENTS.md).
 * - attribute-boolean-style / attribute-empty-style: DOM serialization through
 *   page.content() writes boolean and empty attributes as `attr=""`, which is
 *   valid HTML.
 * - prefer-native-element: the shadcn checkbox uses an ARIA checkbox on a
 *   button so it can carry the styled indicator and salt binding.
 * - no-inline-style: motion components SSR and animate deterministic
 *   opacity/transform inline styles so content does not flash on hydration
 *   and authored `style` objects stay rejected; tokens/classes remain the
 *   rule for ordinary component markup.
 */
const htmlValidator = new HtmlValidate({
  extends: ['html-validate:recommended'],
  rules: {
    'no-trailing-whitespace': 'off',
    'attribute-boolean-style': 'off',
    'attribute-empty-style': 'off',
    'prefer-native-element': 'off',
    'no-inline-style': 'off',
  },
});

async function expectValidHtml(page: Page, label: string) {
  const report = await htmlValidator.validateString(await page.content());
  const messages = report.results.flatMap((result) =>
    result.messages.map(
      (message) =>
        `${message.ruleId} ${message.line}:${message.column} ${message.message}`,
    ),
  );

  expect(
    messages,
    `HTML validation failed for ${label}:\n${messages.join('\n')}`,
  ).toEqual([]);
}

async function expectNoAxeViolations(page: Page, label: string) {
  await page.addScriptTag({ content: axe.source });
  const result = await page.evaluate(async () =>
    window.axe.run(document, { resultTypes: ['violations'] }),
  );
  const details = result.violations.map((violation) => {
    const nodes = violation.nodes
      .map(
        (node) =>
          `  ${node.target.map(String).join(' ')} :: ${node.failureSummary ?? ''}`,
      )
      .join('\n');
    return `${violation.id} (${violation.impact ?? 'unknown'}) ${violation.help}\n${nodes}`;
  });

  expect(
    details,
    `axe violations for ${label}:\n${details.join('\n')}`,
  ).toEqual([]);
}

function listGalleryComponents(dir: string, root = dir): string[] {
  const files: string[] = [];

  for (const entry of readdirSync(dir).sort()) {
    if (entry === 'tests') {
      continue;
    }

    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) {
      files.push(...listGalleryComponents(full, root));
    } else if (entry.endsWith('.html') && !entry.includes('.snapshot.')) {
      files.push(path.relative(root, full).split(path.sep).join('/'));
    }
  }

  return files;
}

const galleryComponents = listGalleryComponents(
  path.join(repoRoot, 'examples/gallery/components'),
);
const galleryPages = [
  { name: 'index', path: '/' },
  ...galleryComponents.map((component) => ({
    name: `components/${component}`,
    path: `/component/components/${component}`,
  })),
  { name: 'bridge/partial.html', path: '/component/bridge/partial.html' },
];

for (const galleryPage of galleryPages) {
  test(`gallery page ${galleryPage.name} is valid and accessible`, async ({
    page,
  }) => {
    const label = `gallery ${galleryPage.name}`;
    await page.goto(`${galleryOrigin}${galleryPage.path}`, {
      waitUntil: 'networkidle',
    });

    await expectValidHtml(page, label);
    await expectNoAxeViolations(page, label);
  });
}

for (const sitePage of [
  { name: 'home', path: '/' },
  { name: 'about', path: '/about/' },
]) {
  test(`example site ${sitePage.name} is valid and accessible`, async ({
    page,
  }) => {
    const label = `site ${sitePage.path}`;
    await page.goto(`${siteOrigin}${sitePage.path}`, {
      waitUntil: 'networkidle',
    });

    await expectValidHtml(page, label);
    await expectNoAxeViolations(page, label);
  });
}

test('Rust-embedded app output is valid and accessible', async ({ page }) => {
  test.setTimeout(120_000);
  const output = execFileSync('cargo', ['run', '-q', '-p', 'app'], {
    cwd: repoRoot,
    encoding: 'utf8',
  });
  const documentHtml = `<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Rust-embedded app output</title>
  </head>
  <body>
    <main>
${output}
    </main>
  </body>
</html>
`;

  const report = await htmlValidator.validateString(documentHtml);
  const messages = report.results.flatMap((result) =>
    result.messages.map(
      (message) =>
        `${message.ruleId} ${message.line}:${message.column} ${message.message}`,
    ),
  );
  expect(
    messages,
    `HTML validation failed for app output:\n${messages.join('\n')}`,
  ).toEqual([]);

  await page.setContent(documentHtml);
  await expectNoAxeViolations(page, 'app output');
});

async function waitForUrl(url: string, timeoutMs = 60_000) {
  const deadline = Date.now() + timeoutMs;

  while (Date.now() < deadline) {
    try {
      const response = await fetch(url);
      if (response.ok) {
        return;
      }
    } catch {
      // The server has not started listening yet.
    }

    await new Promise((resolve) => setTimeout(resolve, 100));
  }

  throw new Error(`timed out waiting for ${url}`);
}

function stopServer(server: ChildProcess | undefined) {
  if (!server?.pid) {
    return;
  }

  try {
    process.kill(-server.pid, 'SIGTERM');
  } catch {
    // The server already exited.
  }
}

test('backend-axum rendered pages are valid and accessible', async ({
  page,
}) => {
  test.setTimeout(180_000);
  const backendDir = path.join(repoRoot, 'examples/backend-axum');
  const server = spawn('cargo', ['run', '-q', '-p', 'backend-axum'], {
    cwd: backendDir,
    detached: true,
    stdio: 'ignore',
  });

  try {
    await waitForUrl(`${backendOrigin}/`);

    for (const pagePath of ['/', '/about', '/demo', '/card']) {
      const label = `backend-axum ${pagePath}`;
      await page.goto(`${backendOrigin}${pagePath}`, {
        waitUntil: 'networkidle',
      });

      await expectValidHtml(page, label);
      await expectNoAxeViolations(page, label);
    }
  } finally {
    stopServer(server);
  }
});
