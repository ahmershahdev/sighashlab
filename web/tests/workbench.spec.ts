import { expect, test as base } from '@playwright/test';
import { readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';

const test = base.extend<{ collectCoverage: void }>({
  collectCoverage: [async ({ page }, use, testInfo) => {
    if (!process.env.SIGHASHLAB_BROWSER_COVERAGE) return use();
    await page.coverage.startJSCoverage({ resetOnNavigation: false });
    try {
      await use();
    } finally {
      const coverage = await page.coverage.stopJSCoverage();
      await writeFile(testInfo.outputPath('browser-coverage.json'), JSON.stringify(coverage));
    }
  }, { auto: true }],
});

test('transaction decoding, hashing, copying, and spend verification', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('50,000 sat')).toBeVisible();
  await page.getByLabel('Operation').selectOption('digest');
  await page.getByRole('button', { name: 'Calculate digest' }).click();
  await page.getByRole('button', { name: 'Copy value' }).click();
  await expect(page.getByText('Copied', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^[a-f\d]{64}$/);
  await page.getByLabel('Operation').selectOption('verify');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Verify inputs' }).click();
  await expect(page.getByText('1 input verified')).toBeVisible();
});

test('block and CPFP tools run on the same page', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Blocks', exact: true }).click();
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Decode block' }).click();
  await expect(page.getByText('2009-01-03T18:15:05.000Z')).toBeVisible();
  await page.getByRole('button', { name: 'Block templates' }).click();
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Build template' }).click();
  await expect(page.getByText('2,200 sat')).toBeVisible();
  await expect(page.locator('.tx-order li')).toHaveText(['01'.repeat(32), '02'.repeat(32)]);
  await expect(page).toHaveURL('http://127.0.0.1:4173/');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
});

test('dropdown caret stays at the same right edge and theme persists', async ({ page }) => {
  test.setTimeout(90_000);
  for (const width of [360, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto('/');
    const theme = page.getByRole('combobox', { name: 'Theme' });
    const caret = () => theme.evaluate(element => {
      const style = getComputedStyle(element, '::picker-icon');
      return { position: style.position, end: style.insetInlineEnd, width: style.inlineSize, shape: style.clipPath };
    });
    const before = await caret();
    expect(before.position).toBe('absolute');
    expect(parseFloat(before.end)).toBeGreaterThan(0);
    expect(parseFloat(before.width)).toBeGreaterThan(0);
    await theme.click();
    await expect.poll(async () => (await caret()).shape).not.toBe(before.shape);
    const open = await caret();
    expect(open.end).toBe(before.end);
    expect(open.width).toBe(before.width);
    await page.keyboard.press('Escape');
    await expect.poll(async () => (await caret()).shape).toBe(before.shape);
    await theme.selectOption('ivory');
    await page.reload();
    await expect(theme).toHaveValue('ivory');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'ivory');
    await page.getByLabel('Operation').selectOption('digest');
    for (const label of ['Theme', 'Operation', 'Algorithm']) {
      expect(await page.getByRole('combobox', { name: label }).evaluate(element =>
        getComputedStyle(element, '::picker(select)').backgroundColor,
      )).toBe('rgb(255, 253, 248)');
    }
  }
});

test('rejects invalid input without stale results', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('50,000 sat')).toBeVisible();
  await page.getByLabel('Raw transaction hex').fill('zz');
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(page.getByText('50,000 sat')).toHaveCount(0);
});

test('local metadata and public documentation are served', async ({ page, request }) => {
  const response = await page.goto('/');
  expect(response?.headers()['content-security-policy']).toContain("frame-ancestors 'none'");
  await expect(page.locator('meta[name=robots]')).toHaveAttribute('content', /noindex/);
  const schema = await page.locator('script[type="application/ld+json"]').textContent();
  expect(JSON.parse(schema ?? '{}')['@type']).toBe('SoftwareApplication');
  for (const resource of ['/llms.txt', '/llms-full.txt', '/manifest.webmanifest', '/favicon.svg']) {
    expect((await request.get(resource)).ok()).toBe(true);
  }
  expect((await request.post('/api/inspect', { data: '{}' })).status()).toBe(415);
  expect((await request.post('/api/inspect', {
    headers: { Origin: 'https://untrusted.example' }, data: {},
  })).status()).toBe(403);
});

test('validates template input and reports an empty selection', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Block templates' }).click();
  const candidates = page.getByLabel('Candidates JSON');
  const build = page.getByRole('button', { name: 'Build template' });
  await candidates.fill('{');
  await build.click();
  await expect(page.getByRole('alert')).toHaveText('Candidate data must be a valid JSON array.');
  await candidates.fill('{}');
  await build.click();
  await expect(page.getByRole('alert')).toHaveText('Candidate data must be a JSON array.');
  await candidates.fill('[]');
  const weight = page.getByLabel('Weight limit (WU)');
  await weight.fill('4000001');
  await build.click();
  await expect(page.getByRole('alert')).toContainText('0 to 4000000');
  await weight.fill('800');
  await build.click();
  await expect(page.getByText('No candidate packages fit the weight limit.')).toBeVisible();
});

test('computes SegWit and Taproot digests from real regtest spends', async ({ page }) => {
  const [, segwit, taproot] = JSON.parse(await readFile(
    new URL('../../tests/fixtures/regtest-spends.json', import.meta.url), 'utf8',
  )) as { hex: string; verify: { value: string; script: string }[] }[];
  await page.goto('/');
  await page.getByLabel('Operation').selectOption('digest');
  const raw = page.getByLabel('Raw transaction hex');
  const algorithm = page.getByLabel('Algorithm');
  const calculate = page.getByRole('button', { name: 'Calculate digest' });
  await algorithm.selectOption('segwit');
  await raw.fill(segwit.hex);
  await page.getByLabel('scriptCode hex').fill('76a914' + segwit.verify[0].script.slice(4) + '88ac');
  await page.getByLabel('Spent output value (satoshis)').fill(segwit.verify[0].value);
  await calculate.click();
  await expect(page.getByText('Signature hash', { exact: true })).toBeVisible();
  await expect(page.getByText('SegWit', { exact: true })).toBeVisible();
  await algorithm.selectOption('taproot');
  await expect(page.getByLabel('Annex hex (optional)')).toHaveValue('');
  await raw.fill(taproot.hex);
  const spent = page.getByLabel('Spent outputs in input order');
  await spent.fill(' ');
  await calculate.click();
  await expect(page.getByRole('alert')).toHaveText('Enter the spent outputs in input order.');
  await spent.fill('100 zzzz');
  await calculate.click();
  await expect(page.getByRole('alert')).toContainText('scriptPubKey hex');
  await spent.fill(taproot.verify[0].value + ' ' + taproot.verify[0].script);
  await calculate.click();
  await expect(page.getByText('Signature hash', { exact: true })).toBeVisible();
  await page.getByLabel('Annex hex (optional)').fill('50');
  await calculate.click();
  await expect(page.getByText('Signature hash', { exact: true })).toBeVisible();
});

test('theme remains usable with storage disabled and clipboard failures are shown', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', { get: () => { throw new Error('disabled'); } });
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: () => Promise.reject(new Error('disabled')) } });
  });
  await page.goto('/');
  const theme = page.getByRole('combobox', { name: 'Theme' });
  await expect(theme).toHaveValue('brass');
  await theme.selectOption('silver');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'silver');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByLabel('Operation').selectOption('digest');
  await page.getByRole('button', { name: 'Calculate digest' }).click();
  await page.getByRole('button', { name: 'Copy value' }).click();
  await expect(page.getByText('Select the value to copy it.')).toBeVisible();
});

test('renders empty witness items and handles incomplete server errors', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  const raw = page.getByLabel('Raw transaction hex');
  const example = await raw.inputValue();
  await raw.fill(example.slice(0, 8) + '0001' + example.slice(8, -8) + '0100' + example.slice(-8));
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('Empty item', { exact: true })).toBeVisible();
  await raw.fill(example.slice(0, -12) + '00' + example.slice(-8));
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('scriptPubKey', { exact: true }).locator('..').getByText('Empty')).toBeVisible();
  await page.route('**/api/inspect', route => route.fulfill({ status: 500, json: {} }));
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByRole('alert')).toHaveText('SighashLab could not complete the request.');
});

test('renders verification counts for multiple inputs', async ({ page }) => {
  await page.goto('/');
  await page.getByLabel('Operation').selectOption('verify');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.route('**/api/inspect', async route => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...await response.json(), verified: 2 } });
  });
  await page.getByRole('button', { name: 'Verify inputs' }).click();
  await expect(page.getByText('2 inputs verified')).toBeVisible();
});

test('reports a non-Error fetch failure', async ({ page }) => {
  await page.addInitScript(() => {
    window.fetch = () => Promise.reject('Network connection closed.');
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByRole('alert')).toHaveText('Network connection closed.');
});


test('selects wire bytes and compares sighash commitments', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/');
  await page.getByLabel('Operation').selectOption('digest');
  await page.getByRole('button', { name: 'Load example' }).click();
  const calculate = page.getByRole('button', { name: 'Calculate digest' });
  await calculate.click();

  const output = page.getByRole('button', { name: 'Output 0 / Value', exact: true });
  await expect(output).toHaveAttribute('data-committed', 'true');
  await output.click();
  await expect(output).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('Bytes [48, 56) / Committed', { exact: true })).toBeVisible();
  await expect(page.locator('.wire-bytes [data-highlighted="true"]')).toHaveText(['50', 'c3', '00', '00', '00', '00', '00', '00']);

  await page.getByText('Sighash preimage', { exact: true }).click();
  await page.getByRole('button', { name: 'Copy preimage', exact: true }).click();
  await expect(page.locator('.preimage').getByText('Copied', { exact: true })).toBeVisible();
  const preimage = await page.evaluate(() => navigator.clipboard.readText());
  expect(preimage.startsWith('01000000')).toBe(true);
  const sha256 = (bytes: Buffer) => createHash('sha256').update(bytes).digest();
  const digest = sha256(sha256(Buffer.from(preimage, 'hex'))).toString('hex');
  await expect(page.locator('.digest')).toContainText(digest);

  await page.getByLabel('Sighash mode').selectOption('0x02');
  await expect(output).toHaveAttribute('data-committed', 'false');
  await expect(output).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('Bytes [48, 56) / Excluded', { exact: true })).toBeVisible();
  await expect(page.locator('.digest')).not.toContainText(digest);
});

test('byte map paginates and represents zero-length fields without inventing bytes', async ({ page }) => {
  const [sample] = JSON.parse(await readFile(
    new URL('../../tests/fixtures/bip341.json', import.meta.url), 'utf8',
  )).keyPathSpending;
  await page.goto('/');
  await page.getByLabel('Raw transaction hex').fill(sample.given.rawUnsignedTx);
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  const empty = page.getByRole('button', { name: 'Input 0 / scriptSig', exact: true });
  await empty.click();
  await expect(page.getByText('Empty field', { exact: true })).toBeVisible();
  await expect(page.locator('.wire-bytes [data-highlighted="true"]')).toHaveCount(0);
  await page.getByRole('button', { name: 'Next fields' }).click();
  await expect(empty).toHaveCount(0);
  await page.getByRole('button', { name: 'Previous fields' }).click();
  await expect(empty).toBeVisible();
});

test('keeps the transaction readable when the byte map has no fields', async ({ page }) => {
  await page.route('**/api/inspect', async route => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...await response.json(), layout: { fields: [], truncated: false } } });
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('50,000 sat')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Transaction bytes' })).toHaveCount(0);
});

test('explains the legacy SINGLE constant and previews long preimages', async ({ page }) => {
  const input = (txid: string) => txid.repeat(32) + '020000000151ffffffff';
  const raw = '0100000002' + input('11') + input('22') + '0150c3000000000000015100000000';
  await page.goto('/');
  await page.getByLabel('Operation').selectOption('digest');
  await page.getByLabel('Raw transaction hex').fill(raw);
  await page.getByLabel('Input index').fill('1');
  const mode = page.getByLabel('Sighash mode');
  const calculate = page.getByRole('button', { name: 'Calculate digest' });
  await mode.selectOption('custom');
  await page.getByLabel('Hash type', { exact: true }).fill('0x03');
  await calculate.click();
  await expect(page.locator('.digest')).toContainText('01' + '00'.repeat(31));
  await page.getByText('Sighash preimage', { exact: true }).click();
  await expect(page.getByText('There is no preimage.', { exact: false })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Copy preimage' })).toHaveCount(0);

  await page.getByLabel('scriptCode hex').fill('51'.repeat(800));
  await mode.selectOption('0x01');
  await calculate.click();
  await page.getByText('Sighash preimage', { exact: true }).click();
  await expect(page.locator('.preimage .copy-value > span').first()).toHaveText(/^[\da-f]{1536}\u2026$/);
});

test('reports a capped byte map without dropping decoded witness items', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Load example' }).click();
  const raw = page.getByLabel('Raw transaction hex');
  const example = await raw.inputValue();
  await raw.fill(example.slice(0, 8) + '0001' + example.slice(8, -8) +
    'fd0410' + '00'.repeat(4100) + example.slice(-8));
  await page.getByRole('button', { name: 'Decode transaction' }).click();
  await expect(page.getByText('The byte map shows the first 4,096 fields.', { exact: false })).toBeVisible();
  await expect(page.getByText('Empty item', { exact: true })).toHaveCount(4100);
});

for (const width of [320, 390, 768, 1024, 1440]) {
  test(`sighash workbench fits a ${width}px viewport`, async ({ page }) => {
    await page.setViewportSize({ width, height: 850 });
    await page.goto('/');
    await page.getByLabel('Operation').selectOption('digest');
    await page.getByRole('button', { name: 'Load example' }).click();
    const sighashMode = page.getByRole('combobox', { name: 'Sighash mode' });
    await sighashMode.selectOption('0x83');
    expect(await sighashMode.evaluate((select: HTMLSelectElement) => {
      const style = getComputedStyle(select);
      const available = select.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      const context = document.createElement('canvas').getContext('2d')!;
      context.font = `${style.fontSize} ${style.fontFamily}`;
      return context.measureText(select.selectedOptions[0].label).width <= available;
    })).toBe(true);
    await page.getByRole('button', { name: 'Calculate digest' }).click();
    await page.getByRole('button', { name: 'Output 0 / Value', exact: true }).click();
    await page.getByText('Sighash preimage', { exact: true }).click();
    await expect(page.getByRole('button', { name: 'Copy preimage', exact: true })).toBeVisible();

    await expect(page.locator('.workspace')).toHaveCSS(
      'grid-template-columns',
      width <= 825 ? /^[\d.]+px$/ : /^[\d.]+px [\d.]+px$/,
    );
    const overflowing = await page.locator(
      '.masthead, .workspace, .panel, .wire-fields button, .wire-preview, .preimage',
    ).evaluateAll(elements => elements
      .filter(element => element.scrollWidth > element.clientWidth + 1)
      .map(element => element.className || element.getAttribute('aria-label')));
    expect(overflowing).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(width);
  });
}
