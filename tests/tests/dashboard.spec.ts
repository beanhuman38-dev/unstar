import { test, expect } from '@playwright/test';

test('dashboard loads successfully', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', msg => {
    if (msg.type() === 'error') errors.push(msg.text());
  });
  page.on('pageerror', err => {
    errors.push(err.message);
  });

  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await expect(page).toHaveTitle(/unstar/);
  await expect(page.locator('.brand')).toContainText('unstar');
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  // Check for JS errors
  if (errors.length > 0) {
    console.log('JS Errors:', errors);
  }
});

test('Bulk Paste button opens the modal via click', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  // Try clicking the actual button
  const button = page.locator('button:has-text("Bulk Paste")');
  await expect(button).toBeVisible();
  await button.click();

  await expect(page.locator('#bulkModal')).toHaveClass(/active/);
});

test('Wire OpenCode button shows a toast via click', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  const button = page.locator('button:has-text("Wire OpenCode")');
  await expect(button).toBeVisible();
  await button.click();

  await expect(page.locator('#toast')).toBeVisible({ timeout: 5000 });
});

test('Theme toggle works via click', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  await page.locator('#themeToggle').click();
  await expect(page.locator('html')).toHaveClass(/light/);
});

test('Refresh button shows toast via click', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  await page.locator('button:has-text("Refresh")').click();
  await expect(page.locator('#toast')).toBeVisible({ timeout: 5000 });
});

test('Fleet table renders', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  await expect(page.locator('#fleetTable')).toBeVisible();
  await expect(page.locator('#fleetBody')).toBeVisible();
});

test('Bulk import modal opens and accepts input', async ({ page }) => {
  await page.goto('/dashboard', { waitUntil: 'networkidle' });
  await page.waitForSelector('#quickAddInput', { state: 'visible' });

  await page.locator('button:has-text("Bulk Paste")').click();
  await expect(page.locator('#bulkModal')).toHaveClass(/active/);

  const textarea = page.locator('#bulkInput');
  await textarea.fill('sk-or-v1-testkey123');

  await page.locator('button:has-text("Import All")').click();

  await expect(page.locator('#bulkResults')).toBeVisible();
});
