import test from 'node:test'
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'

const root = homedir() + '/.cache/ms-playwright'
const chrome =
  process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE ||
  (existsSync(root) &&
    readdirSync(root)
      .sort()
      .reverse()
      .filter((s) => s.startsWith('chromium-'))
      .map((s) => root + '/' + s + '/chrome-linux64/chrome')
      .find(existsSync)) ||
  undefined
test('Offline UI, keyboard navigation, empty and unlocked views', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  const issues = []
  page.on('pageerror', (err) => issues.push(err.message))
  page.on('console', (m) => {
    if (m.type() === 'error') issues.push(m.text().slice(0, 250))
  })
  page.on('request', (req) => {
    if (/^https?:/.test(req.url())) issues.push('external request')
  })
  await page.addInitScript(() => {
    window.sent = []
    window.webkit = {
      messageHandlers: { genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body)) } },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  await page.evaluate(() => document.fonts.ready)
  assert.deepEqual(issues, [])
  assert.equal(await page.evaluate(() => window.sent[0].op), 'init')
  mkdirSync('target/visual', { recursive: true })
  const button = (name) => page.getByRole('button', { name, exact: true })
  for (const [width, height] of [
    [1160, 780],
    [1440, 900],
    [320, 760],
    [390, 800],
    [700, 600],
    [1000, 640],
  ]) {
    await page.setViewportSize({ width, height })
    await page.screenshot({
      animations: 'disabled',
      path: 'target/visual/fichiers-' + width + '.png',
      fullPage: true,
    })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
  }
  await button('Créer une clé').click()
  assert.equal(await page.locator('dialog').isVisible(), true)
  await page.keyboard.type('Test')
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('dialog').isVisible(), false)
  await page.keyboard.press('Control+o')
  assert.equal(await page.evaluate(() => window.sent.at(-1).op), 'add')
  await button('Créer une clé').click()
  await page.keyboard.type('Mobile')
  assert.ok(await page.getByRole('radio', { name: /64 octets/ }).isChecked())
  await page.getByRole('radio', { name: /32 octets/ }).check()
  await button('Créer').click()
  assert.equal(await page.evaluate(() => window.sent.at(-1).op), 'session')
  await page.evaluate(() =>
    window.genCypherDesktopReceive({
      kind: 'state',
      key: '',
      ring: { name: 'Session temporaire', id: 'temp', keys: [] },
      rings: [],
      files: [],
      message: '',
      error: false,
    }),
  )
  assert.deepEqual(await page.evaluate(() => window.sent.at(-1)), {
    op: 'generate',
    id: '',
    name: 'Mobile',
    keyBytes: 32,
  })
  await page.evaluate(() =>
    window.genCypherDesktopReceive({
      kind: 'state',
      tpm: true,
      landlock: 8,
      swap: true,
      workers: 8,
      key: '92a5c4d48a158b1b10e117229c19aee5',
      ring: {
        name: 'Travail',
        id: 'e38c40403b424f7dbda62dfa219b93c1',
        keys: [
          { name: 'Documents', id: '92a5c4d48a158b1b10e117229c19aee5', saved: true, bytes: 64 },
          { name: 'Photos', id: '225c22af10a804951048b39aac301f92', saved: true, bytes: 32 },
          { name: 'Archives', id: '461e9ca95612345678abcde124d69301', saved: false, bytes: 64 },
        ],
      },
      rings: ['e38c40403b424f7dbda62dfa219b93c1'],
      files: [
        {
          id: 'one',
          size: 1024,
          name: 'confidentiel'.repeat(20) + '.gcypher',
          encrypted: true,
          status: 'pending',
          detail: '',
        },
      ],
      message: '',
      error: false,
    }),
  )
  assert.equal(await button('Consulter le fichier').isEnabled(), true)
  await button('Consulter le fichier').click()
  assert.equal(await page.evaluate(() => window.sent.at(-1).op), 'preview')
  await page.setViewportSize({ width: 1160, height: 780 })
  await button('Trousseaux').click()
  assert.equal(await page.locator('.key-list li').count(), 3)
  assert.equal(await page.locator('.key-list').getByText('32 octets', { exact: true }).isVisible(), true)
  await page.screenshot({ animations: 'disabled', path: 'target/visual/trousseaux.png' })
  assert.equal(await button('Trousseaux').getAttribute('aria-current'), 'page')
  const active = page.locator('.key-list li.active')
  await active.locator('summary').click()
  assert.match(await active.locator('details code').innerText(), /92A5 C4D4 8A15 8B1B 10E1 1722 9C19 AEE5/)
  const identities = await page
    .locator('.identity svg rect:first-child')
    .evaluateAll((nodes) => nodes.map((n) => n.getAttribute('fill')))
  assert.equal(new Set(identities).size, 3)
  await button('Créer une clé').click()
  await page.keyboard.type('Confidentiel')
  await page.screenshot({ animations: 'disabled', path: 'target/visual/key-size.png' })
  await button('Créer').click()
  assert.equal(await page.evaluate(() => window.sent.at(-1).keyBytes), 64)
  await page.setViewportSize({ width: 320, height: 780 })
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320)
  await page.setViewportSize({ width: 1160, height: 780 })
  await button('Sécurité').click()
  await page.screenshot({ animations: 'disabled', path: 'target/visual/securite.png' })
  await page.keyboard.press('Control+l')
  assert.equal(await page.evaluate(() => window.sent.at(-1).op), 'lock')
  assert.deepEqual(issues, [])
})

test('Linux keyrings, profile boundaries, groups and saved selections', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4500)
  const issues = []
  page.on('pageerror', (err) => issues.push(err.message))
  await page.addInitScript(() => {
    window.sent = []
    window.webkit = {
      messageHandlers: { genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body)) } },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const receive = (state) => page.evaluate((e) => window.genCypherDesktopReceive(e), state)
  const sent = () => page.evaluate(() => window.sent.at(-1))
  const id = 'b51a019452134522ed920389454d8205'
  const state = {
    kind: 'state',
    tpm: false,
    tpmStatus: 'permission',
    desktopRings: [],
    ring: null,
    rings: ['11111111'],
    key: '',
    profiles: [id, '7ede3204193b429184931d7b150937ea'],
    profile: null,
    files: [],
    message: '',
    error: false,
  }
  await receive(state)
  await button('Trousseaux').click()
  assert.ok(await button('Autoriser l’accès au TPM').isVisible())
  await page.screenshot({ path: 'target/visual/tpm.png', animations: 'disabled' })
  await button('Créer un trousseau').click()
  assert.ok(await page.getByRole('radio', { name: /Linux/ }).isChecked())
  assert.ok(await page.getByRole('radio', { name: /TPM/ }).isDisabled())
  await page.keyboard.type('Test')
  await button('Créer').click()
  assert.equal((await sent()).op, 'newDesktop')
  await button('Bibliothèque').click()
  await page.screenshot({ path: 'target/visual/profiles.png', animations: 'disabled' })
  await button('Créer un profil').click()
  await page.getByLabel('Nom du profil').fill('Documents')
  await button('Définir le schéma').click()
  assert.deepEqual(await sent(), { op: 'profileNew', name: 'Documents', id: '' })
  const groups = [
    { id: 'one', name: 'Personnel' },
    { id: 'two', name: 'Travail' },
  ]
  state.profile = {
    id,
    name: 'Documents',
    groups,
    files: [
      'Facture énergie.pdf.gcypher',
      'Notes de réunion.txt',
      'Dossier de voyage.pdf.gcypher',
      'Rapport annuel.pdf.gcypher',
    ].map((name, i) => ({
      name,
      id: 'file' + i,
      group: i === 1 ? 'two' : 'one',
      encrypted: i !== 1,
      size: 78210 + i * 188098,
      linked: true,
    })),
  }
  await receive(state)
  await page.getByRole('checkbox', { name: 'Sélectionner Notes de réunion.txt' }).check()
  await page.screenshot({ path: 'target/visual/library.png', animations: 'disabled' })
  await button('Déplacer').click()
  await page.locator('.library dialog select').selectOption('one')
  await page.locator('.library dialog .primary-button').click()
  assert.deepEqual(await sent(), { op: 'libraryMove', profile: id, id: 'one', ids: ['file1'], name: '' })
  await page.getByRole('searchbox').fill('Voyage')
  assert.equal(await page.locator('.entry').count(), 1)
  await page.getByRole('searchbox').fill('')
  await page.getByRole('button', { name: /Personnel/ }).click()
  assert.equal(await page.locator('.entry').count(), 3)
  await page.getByLabel('Tout sélectionner').check()
  await button('Charger dans Fichiers').click()
  assert.deepEqual((await sent()).ids, ['file0', 'file2', 'file3'])
  state.files = [
    { id: '42', name: 'Présentation.pdf', size: 9000, encrypted: false, status: 'pending', detail: '' },
  ]
  await receive(state)
  await button('Organiser').click()
  await page.locator('.library dialog select').selectOption('+')
  await page.getByLabel('Nom du groupe').fill('Archives')
  await page.screenshot({ path: 'target/visual/organize.png', animations: 'disabled' })
  await page.locator('.library dialog .primary-button').click()
  assert.deepEqual(await sent(), { op: 'librarySave', profile: id, id: '', name: 'Archives', ids: ['42'] })
  for (const width of [320, 390, 700, 860, 1160]) {
    await page.setViewportSize({ width, height: 780 })
    await page.screenshot({
      path: 'target/visual/library-' + width + '.png',
      fullPage: true,
      animations: 'disabled',
    })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
  }
  await button('Créer un groupe').click()
  await receive({ kind: 'locking' })
  assert.equal(await page.locator('.library').count(), 0)
  assert.doesNotMatch(await page.locator('body').innerText(), /Notes de réunion|Travail|Présentation.pdf/)
  assert.deepEqual(issues, [])
})

test('Network evidence, keyboard details and revocation without probing connectivity', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4500)
  const requests = []
  page.on('request', (req) => {
    if (/^https?:/.test(req.url())) requests.push(req.url())
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  await page.evaluate(() => document.fonts.ready)
  const toggle = page.locator('.network-toggle')
  const details = page.locator('#network-details')
  const receive = (message) => page.evaluate((e) => window.genCypherDesktopReceive(e), message)
  assert.equal(await toggle.getAttribute('aria-label'), 'Traitement local')
  assert.match(await toggle.getAttribute('title'), /Prévisualisation web/)
  const setLevel = (level, label) =>
    receive({
      kind: 'network',
      report: {
        level,
        label,
        lines: [
          'GTK · seccomp vérifié',
          'WebKit · contrôle des processus',
          'Visionneuse · contrôlée avant chaque aperçu',
        ],
        scope: 'Vérification locale du refus des sockets IPv4 et IPv6.',
      },
    })
  await toggle.focus()
  await page.keyboard.press('Enter')
  assert.ok(await details.isVisible())
  for (const [level, label] of [
    ['partial', 'Isolation partielle'],
    ['unavailable', 'Isolation indisponible'],
    ['isolated', 'Réseau isolé'],
  ]) {
    await setLevel(level, label)
    assert.equal(await toggle.getAttribute('aria-label'), label)
    assert.match(await toggle.getAttribute('title'), /IPv4 et IPv6/)
    assert.equal(await details.locator('strong').innerText(), label)
    for (const width of [320, 390, 500, 765, 980, 1100, 1160]) {
      await page.setViewportSize({ width, height: 730 })
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
      const box = await details.boundingBox()
      assert.ok(box && box.x >= 0 && box.x + box.width <= width)
    }
  }
  await page.keyboard.press('Escape')
  assert.ok(!(await details.isVisible()))
  await page.getByRole('button', { name: 'Sécurité', exact: true }).click()
  assert.match(await page.locator('.network-report').innerText(), /Réseau isolé/)
  await page.context().setOffline(true)
  assert.equal(await toggle.getAttribute('aria-label'), 'Réseau isolé')
  await receive({ kind: 'locking' })
  assert.equal(await toggle.getAttribute('aria-label'), 'Réseau isolé')
  await receive({ kind: 'fatal', message: 'Moteur arrêté' })
  await setLevel('isolated', 'Réseau isolé')
  assert.equal(await toggle.getAttribute('aria-label'), 'Isolation indisponible')
  assert.deepEqual(requests, [])
})
