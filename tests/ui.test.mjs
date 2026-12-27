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

// Keep names, identifiers and visual cues consistent across the guide.
function sampleKeyring() {
  return {
    id: 'e38c40403b424f7dbda62dfa219b93c1',
    name: 'Travail',
    desktop: true,
    keys: [
      { id: '92a5c4d48a158b1b10e117229c19aee5', name: 'Documents', bytes: 64, saved: true, covered: true },
      { id: '225c22af10a804951048b39aac301f92', name: 'Voyages', bytes: 32, saved: true, covered: true },
      { id: '461e9ca95612345678abcde124d69301', name: 'Archives', bytes: 64, saved: false, covered: false },
    ],
  }
}

// Capture real components from the bundled document. Only the data is synthetic.
async function guideShot(page, name, height) {
  const size = page.viewportSize()
  await page.setViewportSize({ width: 1240, height })
  await page.mouse.move(2, 2)
  await page.evaluate(async () => {
    await document.fonts.ready
    window.scrollTo(0, 0)
    await new Promise((ready) => requestAnimationFrame(() => requestAnimationFrame(ready)))
  })
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 1240)
  await page.screenshot({
    path: 'target/visual/' + name + '.png',
    animations: 'disabled',
    caret: 'hide',
    fullPage: true,
  })
  await page.setViewportSize(size)
}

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
      messageHandlers: {
        genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body).action) },
      },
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
  assert.equal(await page.getByRole('dialog').isVisible(), true)
  await page.keyboard.type('Test')
  await page.keyboard.press('Escape')
  assert.equal(await page.getByRole('dialog').isVisible(), false)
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
    name: 'Mobile',
    keyBytes: 32,
  })
  const ring = sampleKeyring()
  ring.keys[1].covered = false
  const unlocked = {
    kind: 'state',
    tpm: true,
    tpmStatus: 'ready',
    landlock: 8,
    swap: true,
    workers: 8,
    key: ring.keys[0].id,
    ring,
    rings: [],
    work: {
      common: [],
      added: ['one'],
      overrides: {},
      epoch: 'active',
      results: {},
      matches: { one: { state: 'ready', required: 1, found: [ring.keys[0].id] } },
    },
    desktopRings: [ring.id],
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
  }
  const receive = (state) => page.evaluate((e) => window.genCypherDesktopReceive(e), state)
  await receive(unlocked)
  assert.equal(await button('Consulter (1)').isEnabled(), true)
  await button('Consulter (1)').click()
  assert.equal(await page.evaluate(() => window.sent.at(-1).mode), 'preview')
  await page.setViewportSize({ width: 1160, height: 780 })
  await button('Trousseaux').click()
  assert.equal(await page.locator('.key-list li').count(), 3)
  assert.equal(await page.locator('.key-list').getByText('32 octets', { exact: true }).isVisible(), true)
  assert.match(await page.locator('.key-list').innerText(), /À retester/)
  await guideShot(page, 'trousseaux', 810)
  await button('Tester ma sauvegarde').click()
  assert.deepEqual(await page.evaluate(() => window.sent.at(-1)), { op: 'testBackup' })
  unlocked.ring.keys[1].covered = true
  unlocked.work.added = []
  await receive({ ...unlocked, backupTest: { recovered: 2, matching: 2 } })
  assert.equal(await page.locator('.key-list .backup.saved').count(), 2)
  assert.match(await page.locator('.test-result').innerText(), /Aucune clé ajoutée/)
  await guideShot(page, 'backup', 930)
  await receive(unlocked)
  assert.equal(await button('Trousseaux').getAttribute('aria-current'), 'page')
  const active = page.locator('.key-list li.active')
  await active.locator('summary').click()
  assert.match(await active.locator('details code').innerText(), /92A5 C4D4 8A15 8B1B 10E1 1722 9C19 AEE5/)
  const identities = await page
    .locator('.key-list .identity svg rect:first-child')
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
      messageHandlers: {
        genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body).action) },
      },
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
  await button('Atelier').click()
  assert.equal(await button('Bibliothèque').count(), 0)
  await button('Ouvrir un profil').click()
  await page.screenshot({ path: 'target/visual/profiles.png', animations: 'disabled' })
  await page.getByRole('dialog').getByRole('button', { name: 'Créer un profil' }).click()
  await page.getByLabel('Nom du profil').fill('Documents')
  await button('Définir le schéma').click()
  assert.deepEqual(await sent(), { op: 'profileNew', name: 'Documents' })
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
  state.ring = sampleKeyring()
  const [{ id: first }, { id: second }] = state.ring.keys
  state.work = {
    epoch: 'sample',
    common: [first, second],
    overrides: {},
    results: {},
    added: [],
    matches: {
      file0: { state: 'ready', found: [first], required: 1, complete: true },
      file2: { state: 'ready', found: [first, second], required: 2 },
      file3: { state: 'missing', found: [second], required: 2 },
    },
  }
  await receive(state)
  await page.getByRole('checkbox', { name: 'Sélectionner Notes de réunion.txt' }).check()
  await page.getByRole('checkbox', { name: /Voyages ·/ }).click()
  assert.ok(await button('Choisir la destination').isDisabled())
  assert.deepEqual((await sent()).keyIds, [first])
  state.work.common = [first]
  await receive(state)
  assert.ok(!(await page.getByRole('checkbox', { name: /Voyages ·/ }).isChecked()))
  await page.getByRole('checkbox', { name: /Voyages ·/ }).click()
  state.work.common = [first, second]
  await receive(state)
  await page.getByRole('button', { name: /Clés de Notes/ }).click()
  await page
    .getByRole('dialog')
    .getByRole('checkbox', { name: /Documents ·/ })
    .uncheck()
  await button('Appliquer').click()
  assert.deepEqual(await sent(), {
    op: 'assignKeys',
    mode: 'custom',
    ids: ['file1'],
    profile: id,
    epoch: 'sample',
    keyIds: [second],
  })
  await receive(state)
  assert.ok(await button('Choisir la destination').isDisabled())
  assert.ok(!(await page.getByRole('radio', { name: /Remplacer les originaux/ }).isChecked()))
  await page.getByRole('radio', { name: /Remplacer les originaux/ }).check()
  await button('Remplacer les originaux (1)').click()
  assert.equal((await sent()).mode, 'replace')
  assert.deepEqual((await sent()).ids, ['file1'])
  await page.getByRole('radio', { name: /Créer une copie chiffrée/ }).check()
  assert.ok(await button('Créer une copie chiffrée (1)').isEnabled())
  await guideShot(page, 'library', 990)
  await page.getByLabel('Sélectionner Notes de réunion.txt').uncheck()
  await page.getByLabel('Sélectionner Dossier de voyage.pdf.gcypher').check()
  assert.ok(await button('Consulter (1)').isEnabled())
  await guideShot(page, 'decrypt', 850)
  await page.getByLabel('Sélectionner Dossier de voyage.pdf.gcypher').uncheck()
  await page.getByLabel('Sélectionner Notes de réunion.txt').check()
  await button('Déplacer (1)').click()
  await page.locator('dialog[open] select').selectOption('one')
  await page.locator('dialog[open] .primary-button').click()
  assert.deepEqual(await sent(), { op: 'libraryMove', profile: id, id: 'one', ids: ['file1'] })
  await page.getByRole('searchbox').fill('Voyage')
  assert.equal(await page.locator('.entry').count(), 1)
  await page.getByRole('searchbox').fill('')
  await page.locator('.group').filter({ hasText: 'Personnel' }).click()
  assert.equal(await page.locator('.entry').count(), 3)
  await page.getByLabel('Tout sélectionner').check()
  await page.getByRole('button', { name: /^Déchiffrer/ }).click()
  await button('Revérifier les clés').click()
  assert.deepEqual((await sent()).ids, ['file0', 'file2', 'file3'])
  await page.getByLabel('Filtrer par clé').selectOption(first)
  assert.equal(await page.locator('.entry').count(), 2)
  await page.getByRole('checkbox', { name: 'Tout sélectionner' }).uncheck()
  state.work.added = ['42']
  state.files = [
    { id: '42', name: 'Présentation.pdf', size: 9000, encrypted: false, status: 'pending', detail: '' },
  ]
  await receive(state)
  await button('Organiser (1)').click()
  await page.locator('dialog[open] select').selectOption('+')
  await page.getByLabel('Nom du groupe').fill('Archives')
  await page.screenshot({ path: 'target/visual/organize.png', animations: 'disabled' })
  await page.locator('dialog[open] .primary-button').click()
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
  state.work.added = []
  state.files = []
  state.profile.files[1].recovery = {
    name: 'Notes de réunion.txt.gcypher',
    state: 'both',
    keys: state.ring.keys.slice(0, 2).map(({ id, bytes }) => ({ id, bytes })),
  }
  await receive(state)
  assert.ok(await button('Vérifier et réparer').isEnabled())
  await guideShot(page, 'recovery', 1190)
  await button('Créer un groupe').click()
  await receive({ kind: 'locking' })
  assert.equal(await page.locator('dialog[open]').count(), 0)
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

test('TPM enrollment, session rights and keyring identities stay in sync', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4000)
  const issues = []
  page.on('pageerror', (err) => issues.push(err.message))
  await page.addInitScript(() => {
    window.sent = []
    window.webkit = {
      messageHandlers: {
        genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body).action) },
      },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const receive = (e) => page.evaluate((event) => window.genCypherDesktopReceive(event), e)
  const sent = () => page.evaluate(() => window.sent.at(-1))
  const button = (name) => page.getByRole('button', { name, exact: true })
  const linux = 'e38c40403b424f7dbda62dfa219b93c1'
  const other = '3cba4be9e72bff70ae517049249ffce7'
  const tpm = 'd71e98cde238fac0537cf4ce21f4351a'
  const snapshot = (tpmStatus, ring = null, lockAck = false) =>
    receive({
      kind: 'state',
      lockAck,
      tpmStatus,
      tpm: tpmStatus === 'ready',
      desktopRings: [linux, other],
      rings: [tpm],
      ring,
      files: [],
      key: '',
      error: false,
      message: '',
    })
  const request = (step) => receive({ kind: 'tpmRequest', step })
  const authorize = button('Autoriser l’accès au TPM')
  const linuxOpen = button('Ouvrir le trousseau Linux E38C 4040 3B42')
  const hardwareOpen = button('Ouvrir le trousseau TPM 2.0 D71E 98CD E238')
  const status = page.locator('.device-info')
  const list = page.locator('.ring-list')
  await snapshot('permission')
  await button('Trousseaux').click()
  assert.equal(await list.locator('li').count(), 3)
  const badge = () =>
    list
      .locator('li > svg')
      .first()
      .evaluate((el) => el.innerHTML)
  const initial = await badge()
  assert.notEqual(
    initial,
    await list
      .locator('li > svg')
      .nth(1)
      .evaluate((el) => el.innerHTML),
  )
  assert.ok(await hardwareOpen.isDisabled())
  await authorize.focus()
  await page.keyboard.press('Enter')
  assert.equal((await sent()).op, 'tpmAccess')
  await request('pending')
  assert.match(await status.innerText(), /Autorisation en cours/)
  assert.ok(await status.getByRole('status').evaluate((node) => node === document.activeElement))
  assert.equal(await authorize.count(), 0)
  await request('failed')
  assert.ok(await authorize.isEnabled())
  await authorize.click()
  await request('pending')
  // An unrelated engine operation must not re-enable enrollment or swallow the refresh.
  await receive({ kind: 'busy', op: 'clear' })
  await request('refresh')
  assert.equal((await sent()).op, 'tpmAccess')
  await snapshot('permission')
  assert.equal((await sent()).op, 'init')
  assert.ok(await hardwareOpen.isDisabled())
  await receive({ kind: 'busy', op: 'init' })
  await snapshot('relogin')
  assert.match(await status.innerText(), /Reconnexion nécessaire/)
  assert.match(await status.innerText(), /clés temporaires/)
  assert.equal(await authorize.count(), 0)
  assert.ok(await linuxOpen.isEnabled())
  assert.ok(await hardwareOpen.isDisabled())
  await page.screenshot({ path: 'target/visual/tpm-relogin.png', animations: 'disabled' })
  await button('Créer un trousseau').click()
  assert.ok(await page.getByRole('radio', { name: /Après reconnexion/ }).isDisabled())
  assert.ok(await page.getByRole('radio', { name: /Linux/ }).isChecked())
  await page.keyboard.press('Escape')
  await button('Sécurité').click()
  assert.match(
    await page.locator('.diagnostic').filter({ hasText: 'TPM 2.0' }).innerText(),
    /Reconnexion nécessaire/,
  )
  await button('Trousseaux').click()
  assert.equal(await authorize.count(), 0)
  for (const width of [320, 390, 530, 600, 760, 800, 1024]) {
    await page.setViewportSize({ width, height: 820 })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    if (width === 390)
      await page.screenshot({ path: 'target/visual/tpm-mobile.png', fullPage: true, animations: 'disabled' })
  }
  await page.setViewportSize({ width: 1160, height: 780 })
  await button('Revérifier').click()
  assert.equal((await sent()).op, 'init')
  for (const result of ['blocked', 'restricted', 'absent', 'hidden', 'busy', 'error']) {
    await snapshot(result)
    assert.equal(await authorize.count(), 0)
    assert.ok(await hardwareOpen.isDisabled())
    if (result === 'blocked') assert.match(await status.innerText(), /groupe tss est actif/)
  }
  await snapshot('ready')
  assert.match(await status.innerText(), /Accès disponible/)
  assert.equal(await authorize.count(), 0)
  assert.equal(await badge(), initial)
  await page.mouse.move(6, 6)
  await guideShot(page, 'rings', 1000)
  await hardwareOpen.focus()
  await page.keyboard.press('Enter')
  assert.equal((await sent()).op, 'open')
  assert.equal((await sent()).id, tpm)
  await linuxOpen.click()
  assert.equal((await sent()).op, 'openDesktop')
  assert.equal((await sent()).id, linux)
  await snapshot('ready', { id: linux, desktop: true, name: 'Privé', keys: [] })
  assert.equal(await page.locator('.open-ring > svg').evaluate((el) => el.innerHTML), initial)
  assert.match(await page.locator('.open-ring').innerText(), /E38C 4040 3B42/)
  await receive({ kind: 'locking' })
  await snapshot('ready')
  assert.ok(await button('Trousseaux').isDisabled())
  await snapshot('ready', null, true)
  await button('Trousseaux').click()
  assert.equal(await page.getByText('Privé').count(), 0)
  assert.equal(await badge(), initial)
  assert.deepEqual(issues, [])
})

test('The Atelier rechecks individual files after a ring change and rejects stale matches', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4500)
  const errors = []
  page.on('pageerror', (err) => errors.push(err.message))
  await page.addInitScript(() => {
    window.sent = []
    window.webkit = {
      messageHandlers: {
        genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body).action) },
      },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const receive = (state) => page.evaluate((e) => window.genCypherDesktopReceive(e), state)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const last = () => page.evaluate(() => window.sent.at(-1))
  const ids = ['a'.repeat(24), 'b'.repeat(24)]
  const a = '1'.repeat(32)
  const b = '2'.repeat(32)
  const ring = {
    id: '7'.repeat(32),
    name: 'Voyage',
    keys: [{ id: a, name: 'Images', bytes: 32, saved: true, covered: true }],
  }
  const state = {
    kind: 'state',
    ring,
    key: a,
    rings: [],
    files: ids.map((id, i) => ({
      id,
      encrypted: true,
      name: 'image-' + i + '.gcypher',
      size: 3452,
    })),
    work: { epoch: 'first', common: [a], overrides: {}, added: ids, matches: {}, results: {} },
    error: false,
    message: '',
  }
  await receive(state)
  await page.waitForFunction(() => window.sent.at(-1).op === 'resolveKeys')
  assert.deepEqual(await last(), { op: 'resolveKeys', epoch: 'first', ids })
  state.work.added = []
  state.work.matches = {
    [ids[0]]: { state: 'ready', found: [a], required: 1 },
    [ids[1]]: { state: 'missing', found: [a], required: 2 },
  }
  await receive(state)
  assert.ok(await button('Choisir l’ouverture').isDisabled())
  assert.ok(!(await page.getByRole('radio', { name: /Restaurer une copie/ }).isChecked()))
  await button('Changer de trousseau').click()
  await button('Changer de trousseau').click()
  assert.equal((await last()).op, 'closeRing')
  await receive({
    ...state,
    ring: null,
    key: '',
    work: { ...state.work, epoch: '', common: [], matches: {} },
  })
  state.ring = {
    id: '8'.repeat(32),
    name: 'Mes archives',
    keys: [...ring.keys, { id: b, name: 'Albums', bytes: 64, saved: true, covered: true }],
  }
  state.work = { ...state.work, epoch: 'second', common: [], matches: {} }
  await receive(state)
  await button('Atelier').click()
  await page.waitForFunction(
    () => window.sent.at(-1).op === 'resolveKeys' && window.sent.at(-1).epoch === 'second',
  )
  assert.deepEqual((await last()).ids, ids)
  assert.ok(await button('Choisir l’ouverture').isDisabled())
  assert.ok(!(await page.getByRole('radio', { name: /Restaurer une copie/ }).isChecked()))
  state.work.matches = {
    [ids[0]]: { state: 'ready', found: [a], required: 1 },
    [ids[1]]: { state: 'ready', found: [a, b], required: 2 },
  }
  await receive(state)
  await page.getByRole('radio', { name: /Restaurer une copie/ }).check()
  await button('Restaurer en clair (2)').click()
  assert.deepEqual(await last(), {
    op: 'prepareBatch',
    mode: 'restore',
    epoch: 'second',
    ids,
  })
  await page.getByLabel('Tout sélectionner').uncheck()
  await page.getByLabel('Filtrer par clé').selectOption(b)
  assert.equal(await page.locator('.entry').count(), 1)
  await page.getByLabel('Tout sélectionner').check()
  await button('Consulter (1)').click()
  assert.deepEqual((await last()).ids, [ids[1]])
  // Progress between the picker and final batch state must never replay the import.
  const plain = ids.map((id, i) => ({ id, name: 'memo-' + i + '.txt', encrypted: false, size: 12 }))
  await receive({ ...state, files: plain, work: { ...state.work, added: ids, matches: {}, common: [a] } })
  const secondFile = page.getByRole('checkbox', { name: 'Sélectionner memo-1.txt' })
  await secondFile.uncheck()
  await receive({ kind: 'item', id: ids[0], detail: 'Copie vérifiée', status: 'done' })
  assert.ok(!(await secondFile.isChecked()))
  const saved = 'c'.repeat(32)
  await receive({
    ...state,
    files: [plain[1]],
    profile: {
      id: 'd'.repeat(32),
      name: 'Essai',
      groups: [],
      files: [{ ...plain[0], id: saved, linked: true, group: '' }],
    },
    work: {
      ...state.work,
      common: [a],
      matches: {},
      savedIds: { [ids[0]]: saved },
      overrides: { [saved]: [b] },
    },
  })
  assert.ok(await button('Choisir la destination').isDisabled())
  assert.ok(!(await page.getByRole('radio', { name: /Remplacer les originaux/ }).isChecked()))
  await page.getByRole('radio', { name: /Remplacer les originaux/ }).check()
  await button('Remplacer les originaux (1)').click()
  assert.deepEqual((await last()).ids, [saved])
  await page.getByRole('searchbox').fill('image')
  await receive({
    kind: 'state',
    lockAck: true,
    ring: null,
    key: '',
    files: [],
    rings: [],
    error: false,
    message: '',
  })
  assert.doesNotMatch(await page.locator('body').innerText(), /image-1|Albums/)
  await receive(state)
  assert.equal(await page.getByRole('searchbox').inputValue(), '')
  assert.ok(!(await page.getByLabel('Tout sélectionner').isChecked()))
  assert.deepEqual(errors, [])
})

test('Backup gates, recovery, progress and lock use the current revision only', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4000)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  await page.addInitScript(() => {
    window.framesSent = []
    window.webkit = {
      messageHandlers: {
        genCypherDesktop: { postMessage: (body) => window.framesSent.push(JSON.parse(body)) },
      },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const receive = (state) => page.evaluate((e) => window.genCypherDesktopReceive(e), state)
  const last = () => page.evaluate(() => window.framesSent.at(-1))
  const button = (name) => page.getByRole('button', { name, exact: true })
  const radio = (name) => page.getByRole('radio', { name })
  const id = 'a'.repeat(24)
  const keys = Array.from({ length: 6 }, (_, i) => ({
    id: String(i + 1).repeat(32),
    bytes: 32,
    saved: true,
    covered: i > 0,
    name: 'Clé ' + (i + 1),
  }))
  const muted = {
    kind: 'state',
    revision: 42,
    ring: null,
    files: [],
    key: '',
    rings: [],
    message: '',
    error: false,
  }
  const state = {
    ...muted,
    key: keys[0].id,
    ring: { id: 'temp', name: 'Temporaire', keys },
    files: [{ id, name: 'photo.png', size: 2000, encrypted: false }],
    work: {
      epoch: 'e'.repeat(32),
      common: [keys[0].id],
      matches: {},
      overrides: {},
      added: [id],
      results: {},
    },
  }
  await receive(state)
  assert.ok(await button('Sauvegarder maintenant').isVisible())
  await page.getByLabel('Rechercher une clé').fill('Clé 6')
  assert.match(await page.locator('.picked').innerText(), /Clé 1/)
  assert.equal(await page.locator('[name=destination]:checked').count(), 0)
  await radio(/Remplacer les originaux/).check()
  assert.ok(await button('Remplacer les originaux (1)').isDisabled())
  await radio(/Créer une copie chiffrée/).check()
  assert.ok(await button('Créer une copie chiffrée (1)').isEnabled())
  await radio(/Remplacer les originaux/).check()
  await button('Tester ma sauvegarde').evaluate((b) => {
    b.click()
    b.click()
  })
  assert.equal(
    await page.evaluate(() => window.framesSent.filter((f) => f.action.op === 'testBackup').length),
    1,
  )
  const check = await last()
  assert.deepEqual(check.action, { op: 'testBackup' })
  assert.equal(check.revision, 42)
  keys[0].covered = true
  state.work.added = []
  await receive({ ...state, revision: 43, backupTest: { matching: 1, recovered: 2 } })
  assert.match(await page.locator('.test-result').innerText(), /Aucune clé ajoutée/)
  assert.ok(await button('Remplacer les originaux (1)').isEnabled())
  await button('Remplacer les originaux (1)').click()
  const plan = await last()
  assert.equal(plan.revision, 43)
  assert.ok(plan.requestId > check.requestId)
  assert.deepEqual(plan.action, { op: 'prepareBatch', ids: [id], mode: 'replace', epoch: state.work.epoch })
  await receive({ kind: 'busy', op: 'replace' })
  const progress = {
    kind: 'progress',
    id,
    ms: 1500,
    elapsed: 5000,
    processed: 5000,
    size: 7000,
    count: 2,
    position: 2,
    total: 2000,
  }
  for (const [phase, done, expected] of [
    ['encrypt', 2000, 1.5],
    ['index', 1, 1.5],
    ['verify', 1000, 1.75],
    ['commit', 2000, 2],
  ]) {
    await receive({ ...progress, phase, done })
    assert.equal(await page.getByLabel('Progression du lot').evaluate((el) => el.value), expected)
    const details = await page.locator('.processing').innerText()
    if (phase === 'commit') assert.doesNotMatch(details, /Lot · environ/)
    else assert.match(details, /Lot · environ 1 s/)
  }
  const saved = 'd'.repeat(32)
  const profile = {
    id: 'c'.repeat(32),
    name: 'Exemple',
    groups: [],
    files: [
      {
        id: saved,
        name: 'archive.txt',
        size: 700,
        encrypted: false,
        linked: true,
        group: '',
        recovery: { name: 'archive.txt.gcypher', state: 'both', keys: [{ id: keys[0].id, bytes: 32 }] },
      },
    ],
  }
  const summary = {
    mode: 'replace',
    processed: 0,
    size: 2700,
    elapsed: 340,
    rows: [
      { id, status: 'error', retry: true, detail: 'Espace insuffisant' },
      { id: saved, status: 'waiting', detail: 'Non traité', retry: false },
    ],
  }
  await receive({ ...state, revision: 44, profile, work: { ...state.work, summary } })
  assert.match(await page.locator('.repair').innerText(), /Les deux versions/)
  await page.locator('.recap summary').click()
  await button('Resélectionner les échecs (1)').click()
  assert.ok(await page.getByLabel('Sélectionner photo.png').isChecked())
  assert.ok(!(await page.getByLabel('Sélectionner archive.txt').isChecked()))
  await button('Vérifier et réparer').click()
  assert.deepEqual((await last()).action, { op: 'recover', profile: profile.id, id: saved })
  await receive({ kind: 'locking' })
  await receive({ ...state, revision: 45 })
  await receive({ ...state, revision: 46, lockAck: true })
  assert.doesNotMatch(await page.locator('body').innerText(), /photo\.png|archive\.txt/)
  await receive({ ...muted, revision: 47, lockAck: true })
  await receive({ ...state, revision: 43 })
  await receive({ ...state, revision: 47 })
  assert.doesNotMatch(await page.locator('body').innerText(), /photo\.png|archive\.txt/)
  // Preserve the selection, but require a new decision when an override changes.
  await receive({ ...state, revision: 48, work: { ...state.work, added: [id] } })
  await radio(/Remplacer les originaux/).check()
  await receive({ ...state, revision: 49, work: { ...state.work, overrides: { [id]: [keys[1].id] } } })
  assert.ok(await page.getByLabel('Sélectionner photo.png').isChecked())
  assert.ok(!(await radio(/Remplacer les originaux/).isChecked()))
  assert.ok(await button('Choisir la destination').isDisabled())
  await radio(/Remplacer les originaux/).check()
  await button('Remplacer les originaux (1)').click()
  assert.ok(!(await radio(/Remplacer les originaux/).isChecked()))
  await receive({ kind: 'fatal', message: 'Arrêt du moteur' })
  await receive({ ...state, revision: 50 })
  assert.match(await page.getByRole('alert').innerText(), /Arrêt du moteur/)
  assert.equal(await page.locator('main button, dialog').count(), 0)
  assert.doesNotMatch(await page.locator('body').innerText(), /photo\.png|archive\.txt/)
  assert.deepEqual(errors, [])
})
