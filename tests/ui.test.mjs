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
    color: 'auto',
    desktop: true,
    keys: [
      {
        id: '92a5c4d48a158b1b10e117229c19aee5',
        name: 'Documents',
        color: 'auto',
        bytes: 64,
        saved: true,
        covered: true,
      },
      {
        id: '225c22af10a804951048b39aac301f92',
        name: 'Voyages',
        color: 'auto',
        bytes: 32,
        saved: true,
        covered: true,
      },
      {
        id: '461e9ca95612345678abcde124d69301',
        name: 'Archives',
        color: 'auto',
        bytes: 64,
        saved: false,
        covered: false,
      },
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
  assert.match(await page.locator('.key-list').innerText(), /Déjà sauvegardée/)
  const mainAction = page.locator('.keyring-page button.primary-button')
  assert.equal(await mainAction.innerText(), 'Exporter le trousseau')
  assert.match(await page.locator('.backup-plan').innerText(), /1 clé à sauvegarder/)
  await guideShot(page, 'trousseaux', 810)
  await button('Tester ma sauvegarde').click()
  assert.deepEqual(await page.evaluate(() => window.sent.at(-1)), { op: 'testBackup' })
  unlocked.ring.keys[1].covered = true
  unlocked.work.added = []
  await receive({ ...unlocked, backupTest: { recovered: 2, matching: 2 } })
  assert.equal(await page.locator('.key-list .backup.saved').count(), 2)
  assert.match(await page.locator('.test-result').innerText(), /Aucune clé ajoutée/)
  assert.equal(await button('Sauvegarder maintenant').count(), 0)
  assert.equal(await button('Exporter une autre copie').count(), 0)
  await guideShot(page, 'backup', 930)
  const showKeys = (keys) => receive({ ...unlocked, ring: { ...ring, keys }, key: '' })
  await showKeys(ring.keys.slice(0, 2))
  assert.equal(await mainAction.innerText(), 'Retour à l’atelier')
  await page.locator('.key-list .remove').first().click()
  assert.deepEqual(await page.evaluate(() => window.sent.at(-1)), {
    op: 'delete',
    epoch: 'active',
    id: ring.keys[0].id,
  })
  await showKeys([{ ...ring.keys[0], covered: false }])
  assert.equal(await mainAction.innerText(), 'Retour à l’atelier')
  await showKeys([{ ...ring.keys[0], covered: false, tracked: true }])
  assert.equal(await mainAction.innerText(), 'Revérifier les copies')
  await mainAction.click()
  assert.equal(await page.evaluate(() => window.sent.at(-1).op), 'init')
  await showKeys([])
  assert.equal(await mainAction.innerText(), 'Créer une clé')
  await page.setViewportSize({ width: 320, height: 685 })
  await showKeys(ring.keys)
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320)
  await page.setViewportSize({ width: 1160, height: 780 })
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
      copyable: true,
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
  assert.equal(await page.locator('.entry .copy-text').count(), 4)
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
  await page.getByRole('button', { name: 'Filtrer par clé' }).click()
  await page.locator('dialog[open] [data-key-id="' + first + '"]').click()
  assert.equal(await page.locator('.entry').count(), 2)
  await page.getByRole('checkbox', { name: 'Tout sélectionner' }).uncheck()
  state.work.added = ['42']
  state.files = [
    {
      id: '42',
      name: 'Présentation.pdf',
      size: 9000,
      encrypted: false,
      copyable: true,
      status: 'pending',
      detail: '',
    },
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
  state.profile.files[1].copyable = false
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
      .locator('.ring-row > svg')
      .first()
      .evaluate((el) => el.innerHTML)
  const initial = await badge()
  assert.notEqual(
    initial,
    await list
      .locator('.ring-row > svg')
      .nth(1)
      .evaluate((el) => el.innerHTML),
  )
  assert.ok(await hardwareOpen.isDisabled())
  const removeHardware = button('Supprimer le trousseau TPM 2.0 D71E 98CD E238')
  assert.ok(await removeHardware.isEnabled())
  await removeHardware.focus()
  await page.keyboard.press('Enter')
  assert.deepEqual(await sent(), { op: 'prepareRingRemoval', desktop: false, id: tpm, epoch: '' })
  await receive({ kind: 'busy', op: 'prepareRingRemoval' })
  assert.ok(await removeHardware.isDisabled())
  await snapshot('permission')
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
  assert.ok(await button('Créer un trousseau').evaluate((el) => !el.classList.contains('primary-button')))
  const cue = linuxOpen.locator('.open-cue')
  assert.ok(
    await cue.evaluate(
      (el) => getComputedStyle(el).backgroundImage.includes('linear-gradient') && el.clientHeight >= 40,
    ),
  )
  await linuxOpen.locator('b').click()
  assert.deepEqual(await sent(), { op: 'openDesktop', id: linux })
  await receive({
    kind: 'state',
    tpm: true,
    tpmStatus: 'ready',
    desktopRings: [linux, other, ...['a', 'b', 'c', 'd'].map((c) => c.repeat(32))],
    rings: [tpm],
    files: [],
    ring: null,
    key: '',
    message: '',
    error: false,
  })
  const filter = page.getByLabel('Rechercher un trousseau')
  await filter.fill('3CBA 4BE9')
  await filter.press('Enter')
  assert.deepEqual(await sent(), { op: 'openDesktop', id: other })
  await filter.fill('')
  await snapshot('ready')
  await hardwareOpen.focus()
  await page.keyboard.press('Enter')
  assert.equal((await sent()).op, 'open')
  assert.equal((await sent()).id, tpm)
  await linuxOpen.click()
  assert.equal((await sent()).op, 'openDesktop')
  assert.equal((await sent()).id, linux)
  await snapshot('ready', { id: linux, desktop: true, name: 'Privé', keys: [] })
  assert.equal(
    await page.locator('.open-ring .badge-button > svg[data-color]').evaluate((el) => el.innerHTML),
    initial,
  )
  assert.match(await page.locator('.open-ring').innerText(), /E38C 4040 3B42/)
  const removeActive = button('Supprimer le trousseau…')
  assert.ok(await removeActive.isEnabled())
  await snapshot('ready', sampleKeyring())
  assert.ok(await removeActive.isDisabled())
  await snapshot('ready', { ...sampleKeyring(), keys: sampleKeyring().keys.slice(0, 2) })
  await removeActive.click()
  assert.deepEqual(await sent(), { op: 'prepareRingRemoval', desktop: true, id: linux, epoch: '' })
  const temp = { id: 'temp', name: 'Session temporaire', keys: sampleKeyring().keys.slice(0, 2) }
  await snapshot('ready', temp)
  assert.equal(await removeActive.count(), 0)
  assert.equal(await page.locator('.keyring-page p.warning').count(), 0)
  await snapshot('ready', { ...temp, keys: sampleKeyring().keys })
  assert.match(await page.locator('.keyring-page p.warning').innerText(), /jamais été sauvegardées/)
  await snapshot('ready', { ...temp, keys: [{ ...temp.keys[0], covered: false, tracked: true }] })
  assert.equal(await page.locator('.keyring-actions .primary-button').innerText(), 'Tester ma sauvegarde')
  await snapshot('ready', { ...temp, keys: [] })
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
  await button('Gérer les trousseaux').click()
  await button('Verrouiller ce trousseau').click()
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
  await page.getByRole('button', { name: 'Filtrer par clé' }).click()
  await page.locator('dialog[open] [data-key-id="' + b + '"]').click()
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
  await receive({ ...state, revision: 41, ring: { ...state.ring, keys: [{ ...keys[0], saved: false }] } })
  assert.ok(await button('Sauvegarder maintenant').isVisible())
  await receive(state)
  assert.equal(await button('Sauvegarder maintenant').count(), 0)
  assert.ok(await button('Contrôler la copie').isVisible())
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
  assert.equal(await button('Sauvegarder maintenant').count(), 0)
  assert.ok(await button('Exporter une autre copie').isVisible())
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

test('Badge colors preview, reset, track the open ring and disappear on lock', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1160, height: 780 } })
  page.setDefaultTimeout(4500)
  const issues = []
  page.on('pageerror', (err) => issues.push(err.message))
  page.on('console', (m) => {
    if (m.type() === 'error') issues.push(m.text().slice(0, 250))
  })
  await page.addInitScript(() => {
    window.framesSent = []
    window.webkit = {
      messageHandlers: {
        genCypherDesktop: {
          postMessage: (msg) => window.framesSent.push(JSON.parse(msg)),
        },
      },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const receive = (state) => page.evaluate((e) => window.genCypherDesktopReceive(e), state)
  const last = () => page.evaluate(() => window.framesSent.at(-1))
  const ring = sampleKeyring()
  const key = ring.keys[0]
  const profile = { id: '39'.repeat(16), name: 'Local', files: [], groups: [] }
  const work = {
    epoch: 'c1'.repeat(16),
    common: [key.id],
    overrides: {},
    results: {},
    matches: {},
    added: [],
  }
  const state = {
    kind: 'state',
    profile,
    profiles: [profile.id],
    desktopRings: [ring.id],
    rings: [],
    ring,
    work,
    key: ring.keys[1].id,
    tpmStatus: 'ready',
    files: [{ id: 'one', name: 'Notes.txt', size: 24, encrypted: false, status: 'pending' }],
    message: '',
    error: false,
  }
  await receive({ ...state, revision: 1 })
  await button('Trousseaux').click()
  const edit = button('Changer la couleur de la clé Documents')
  const editRing = button('Changer la couleur du trousseau Travail')
  const dialog = page.getByRole('dialog')
  const radio = (name) => dialog.getByRole('radio', { name })
  const badge = edit.locator('[data-color]')
  assert.equal(await badge.getAttribute('data-color'), 'violet')
  await edit.focus()
  await page.keyboard.press('Enter')
  assert.equal(await radio(/Automatique/).isChecked(), true)
  assert.ok(await button('Appliquer').isDisabled())
  await page.keyboard.press('ArrowLeft')
  assert.ok(await radio('Corail').isChecked())
  assert.equal(await dialog.locator('.preview [data-color]').getAttribute('data-color'), 'coral')
  await page.keyboard.press('Escape')
  assert.equal(await dialog.count(), 0)
  assert.ok(await edit.evaluate((el) => el === document.activeElement))
  assert.equal((await last()).action.op, 'init')
  await edit.click()
  await radio('Menthe').check()
  assert.equal(await badge.getAttribute('data-color'), 'violet')
  await guideShot(page, 'colors', 860)
  for (const width of [320, 390, 760]) {
    await page.setViewportSize({ width, height: 620 })
    assert.ok(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth))
    if (width === 320) await page.screenshot({ path: 'target/visual/colors-320.png', animations: 'disabled' })
  }
  await page.setViewportSize({ width: 1160, height: 780 })
  await button('Appliquer').click()
  assert.deepEqual((await last()).action, {
    op: 'setKeyColor',
    id: key.id,
    color: 'mint',
    profile: profile.id,
    epoch: work.epoch,
  })
  assert.equal((await last()).revision, 1)
  key.color = 'mint'
  await receive({ ...state, revision: 2 })
  assert.equal(await badge.getAttribute('data-color'), 'mint')
  assert.match(await page.locator('.key-list li.active').innerText(), /Voyages/)
  await editRing.click()
  await radio('Ambre').check()
  await button('Appliquer').click()
  assert.deepEqual((await last()).action, {
    op: 'setRingColor',
    id: ring.id,
    color: 'amber',
    profile: profile.id,
    epoch: work.epoch,
  })
  ring.color = 'amber'
  await receive({ ...state, revision: 3 })
  await button('Atelier').click()
  assert.equal(await page.locator('.ring-name [data-color]').getAttribute('data-color'), 'amber')
  assert.equal(await page.locator('.picker .options [data-color]').first().getAttribute('data-color'), 'mint')
  assert.equal(await page.locator('.tags .dots [data-color]').first().getAttribute('data-color'), 'mint')
  await button('Trousseaux').click()
  await edit.click()
  await radio(/Automatique/).check()
  assert.equal(await dialog.locator('.preview [data-color]').getAttribute('data-color'), 'violet')
  await button('Appliquer').click()
  assert.equal((await last()).action.color, 'auto')
  await receive({ ...state, revision: 4 })
  await editRing.click()
  await receive({ ...state, revision: 5 })
  assert.equal(await dialog.count(), 0)
  await edit.click()
  await radio('Rose').check()
  await page.keyboard.press('Control+l')
  assert.equal((await last()).action.op, 'lock')
  await receive({ kind: 'locking' })
  assert.equal(await dialog.count(), 0)
  await receive({
    kind: 'state',
    revision: 6,
    lockAck: true,
    ring: null,
    desktopRings: [ring.id],
    rings: [],
    files: [],
    key: '',
    ringColors: [{ id: ring.id, desktop: true, color: 'amber' }],
  })
  await button('Trousseaux').click()
  assert.equal(await page.locator('.ring-list [data-color]').getAttribute('data-color'), 'amber')
  assert.equal(await page.locator('.key-list').count(), 0)
  assert.deepEqual(issues, [])
})

test('Desktop workspace keeps controls visible, the operation stable and the key identity consistent', async (t) => {
  const browser = await chromium.launch({ executablePath: chrome })
  t.after(() => browser.close())
  const page = await browser.newPage({ viewport: { width: 1152, height: 703 } })
  page.setDefaultTimeout(3500)
  const issues = []
  page.on('pageerror', (err) => issues.push(err.message))
  await page.addInitScript(() => {
    window.sent = []
    window.webkit = {
      messageHandlers: {
        navigation: { postMessage: () => {} },
        genCypherDesktop: { postMessage: (body) => window.sent.push(JSON.parse(body).action) },
      },
    }
  })
  await page.goto(pathToFileURL(resolve('dist/gen-cypher-desktop.html')).href)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const receive = (e) => page.evaluate((event) => window.genCypherDesktopReceive(event), e)
  const key = (id, name) => ({
    name,
    id: 'a'.repeat(31) + id,
    color: 'mint',
    bytes: 32,
    covered: false,
    saved: true,
  })
  const keys = [key('5', 'Projets'), key('6', 'Dossiers')]
  const ring = { ...sampleKeyring(), keys }
  const files = ['Planning.txt', 'Notes.txt'].map((name, i) => ({
    name,
    id: String(i + 1).repeat(24),
    size: 129,
    encrypted: false,
  }))
  const profile = { id: 'ab73'.repeat(8), name: 'Atelier de la coopérative', groups: [], files: [] }
  const work = {
    epoch: 'f'.repeat(32),
    common: [keys[0].id],
    overrides: { [files[1].id]: [keys[1].id] },
    added: [files[0].id],
    matches: {},
    results: {},
  }
  const state = {
    kind: 'state',
    profile,
    profiles: [profile.id],
    desktopRings: [ring.id],
    ring,
    files,
    work,
    message: '',
    error: false,
  }
  const fits = async () => {
    const bounds = await page.evaluate(async () => {
      await document.fonts.ready
      await new Promise((resolve) => requestAnimationFrame(resolve))
      const outside = [
        '.atelier h1',
        '.profile-card',
        '.settings .action',
        '.center .bottom',
        '.workshop-footer',
      ].filter((selector) => {
        const box = document.querySelector(selector).getBoundingClientRect()
        return box.top < 0 || box.bottom > innerHeight + 1 || !box.width
      })
      return [
        document.documentElement.scrollHeight - innerHeight,
        document.documentElement.scrollWidth - innerWidth,
        ...outside,
      ]
    })
    assert.deepEqual(bounds, [0, 0])
  }
  const atHeight = async (height) => {
    await page.setViewportSize({ width: 1146, height })
    await fits()
    return page.locator('.settings-body .options').evaluate((list) => ({
      height: list.clientHeight,
      visible: [...list.querySelectorAll('label')].filter(
        (item) => item.getBoundingClientRect().bottom <= list.getBoundingClientRect().bottom + 1,
      ).length,
    }))
  }
  await receive({ ...state, revision: 1 })
  await page.keyboard.press('Control+4')
  assert.ok(await page.getByRole('dialog').isVisible())
  await page.keyboard.press('Escape')
  const shapes = async (selector) =>
    page
      .locator(selector + ' svg[data-color][data-shape]')
      .evaluateAll((nodes) => nodes.map((node) => [node.dataset.color, node.dataset.shape]))
  const ids = await shapes('.picker .options')
  assert.equal(ids.length, 2)
  assert.equal(ids[0][0], ids[1][0])
  assert.notEqual(ids[0][1], ids[1][1])
  assert.deepEqual(await shapes('.tags .dots'), ids)
  const radio = page.getByRole('radio', { name: /Remplacer les originaux/ })
  await radio.check()
  await fits()
  assert.ok(await button('Remplacer les originaux (1)').isDisabled())
  await page.mouse.move(2, 2)
  await page.screenshot({ path: 'target/visual/workshop-backup.png' })
  await button('Tester ma sauvegarde').click()
  keys[0].covered = true
  work.added = []
  await receive({
    ...state,
    revision: 2,
    backupTest: { matching: 1, recovered: 1 },
    message: 'Sauvegarde vérifiée',
  })
  await fits()
  assert.equal(await page.locator('.notice').count(), 0)
  await button('Remplacer les originaux (1)').click()
  await receive({ kind: 'busy', op: 'replace' })
  const done = files[0]
  done.encrypted = true
  done.name += '.gcypher'
  work.matches[done.id] = { state: 'ready', found: [keys[0].id], required: 1, complete: true }
  work.results[done.id] = 'Chiffré et vérifié'
  work.summary = {
    mode: 'replace',
    processed: 129,
    size: 129,
    elapsed: 560,
    rows: [{ id: done.id, status: 'done', detail: 'Chiffré et vérifié', retry: false }],
  }
  await receive({ ...state, revision: 3, message: 'Terminé' })
  await fits()
  assert.equal(await page.getByRole('button', { name: /^Chiffrer/ }).getAttribute('aria-pressed'), 'true')
  assert.equal(await page.locator('.entry input:checked').count(), 0)
  assert.equal(await page.locator('.notice').count(), 0)
  assert.equal(await page.locator('[name=destination]:checked').count(), 0)
  await page.getByLabel('Sélectionner Notes.txt').check()
  assert.ok(await button('Choisir la destination').isDisabled())
  await page.screenshot({ path: 'target/visual/workshop-complete.png' })
  await page.locator('.recap summary').click()
  await button('Voir dans Déchiffrer (1)').click()
  assert.ok(await button('Consulter (1)').isEnabled())
  assert.equal(await page.locator('input[value=restore]:checked').count(), 0)
  await button('Filtrer par clé').click()
  assert.deepEqual(await shapes('.filter-options'), ids.slice(0, 1))
  await page.locator('dialog[open] [data-key-id]').click()
  assert.equal(await page.locator('.entry').count(), 1)
  await button('Effacer le filtre par clé').click()
  assert.equal(await page.locator('.entry').count(), 2)
  await button('Filtrer par clé').click()
  await receive({ kind: 'locking' })
  assert.equal(await page.getByRole('dialog').count(), 0)
  await receive({ kind: 'state', revision: 4, files: [], key: '', lockAck: true })
  assert.doesNotMatch(await page.locator('body').innerText(), /Planning.txt|Projets/)
  ring.keys = [...keys, key('7', 'Factures'), key('8', 'Voyages')]
  await receive({ ...state, revision: 5 })
  const compact = await atHeight(703)
  const normal = await atHeight(848)
  assert.ok(normal.height > compact.height, JSON.stringify({ compact, normal }))
  assert.equal(normal.visible, 4)
  await page.screenshot({ path: 'target/visual/workshop-four-keys.png' })
  ring.keys.push(key('9', 'Archives'))
  await receive({ ...state, revision: 6 })
  const tall = await atHeight(1040)
  assert.equal(tall.visible, 5)
  assert.ok(tall.height > normal.height)
  ring.keys = Array.from({ length: 64 }, (_, i) => ({
    ...key('1', 'Équipe ' + i),
    id: i.toString(16).padStart(32, '0'),
  }))
  await receive({ ...state, revision: 7 })
  await atHeight(703)
  await page.getByLabel('Rechercher une clé').fill('Équipe 63')
  assert.equal(await page.locator('.settings-body .options label').count(), 1)
  assert.deepEqual(issues, [])
})

test('Multiple open keyrings, distinct keys, scoped management and direct copy', async (t) => {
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
  const first = { ...sampleKeyring(), order: 0 }
  const a = first.keys[0].id
  const b = '18ac2085ecee471cbc31e95b038c930c'
  const second = {
    ...first,
    id: '54ebed1a07e34406aa4da11936f42ab0',
    order: 1,
    name: 'Personnel',
    color: 'mint',
    keys: [
      { ...first.keys[1], id: b, name: 'Identité', color: 'amber' },
      { ...first.keys[0], name: 'Documents partagés' },
    ],
  }
  const doc = 'd'.repeat(24)
  const files = [
    { id: doc, name: 'Notes de réunion.txt', encrypted: false, size: 4850, copyable: true },
    { id: 'e'.repeat(24), name: 'Vue du port.jpg', encrypted: false, size: 1532984, copyable: false },
    {
      id: 'a'.repeat(24),
      name: 'Contrat.pdf.gcypher',
      encrypted: true,
      size: 219855,
      copyable: true,
      recorded: [
        { id: a, bytes: 64 },
        { id: b, bytes: 32 },
      ],
    },
  ]
  const state = {
    kind: 'state',
    ring: second,
    otherRings: [first],
    key: b,
    desktopRings: [first.id, second.id],
    rings: [],
    files,
    work: { epoch: 'all', common: [a, b], overrides: {}, added: [doc], matches: {}, results: {} },
    error: false,
    message: '',
  }
  await receive(state)
  state.work.added = []
  const picked = page.getByRole('checkbox', { name: 'Sélectionner Notes de réunion.txt' })
  assert.ok(await picked.isChecked())
  assert.equal(await page.locator('.picker .options label').count(), 4)
  assert.equal(await page.locator('.picker .options input:checked').count(), 2)
  assert.match(
    await page.locator('.key-source').first().getAttribute('title'),
    /Personnel · Documents partagés/,
  )
  assert.match(await page.locator('.key-source').last().innerText(), /Personnel/)
  assert.equal(await page.locator('.copy-text').count(), 2)
  await page.getByRole('radio', { name: /Créer une copie chiffrée/ }).check()
  // Show the saved catalog alongside the temporary selection. The two
  // encrypted references have different authentication states.
  const profileId = 'b51a019452134522ed920389454d8205'
  const group = '1234'.repeat(8)
  const travel = '5678'.repeat(8)
  const invoice = 'f'.repeat(32)
  const catalog = {
    id: profileId,
    name: 'Mes documents',
    groups: [
      { id: group, name: 'Démarches' },
      { id: travel, name: 'Voyages' },
    ],
    files: [
      { ...files[2], id: '3'.repeat(32), group, linked: true },
      {
        id: invoice,
        group: travel,
        name: 'Billets.pdf.gcypher',
        encrypted: true,
        linked: true,
        copyable: true,
        size: 341821,
        recorded: [{ id: first.keys[1].id, bytes: 32 }],
      },
    ],
  }
  await receive({
    ...state,
    profile: catalog,
    profiles: [profileId],
    files: files.slice(0, 2),
    work: {
      ...state.work,
      matches: { [invoice]: { state: 'ready', found: [first.keys[1].id], required: 1, complete: true } },
    },
  })
  await picked.check()
  await page.getByRole('radio', { name: /Créer une copie chiffrée/ }).check()
  assert.equal(await page.locator('.entry .copy-text').count(), 3)
  await guideShot(page, 'multi-rings', 1030)
  await receive(state)
  await picked.check()
  await button('Agrandir la liste des clés').click()
  const modal = page.getByRole('dialog')
  await modal.getByRole('searchbox').fill('Personnel')
  assert.equal(await modal.locator('.options label').count(), 2)
  assert.match(await modal.innerText(), /Documents partagés/)
  await modal.screenshot({ path: 'target/visual/key-sources.png', animations: 'disabled', caret: 'hide' })
  await modal.locator('.options label').first().click()
  await button('Appliquer au lot').click()
  assert.deepEqual(await last(), { op: 'assignKeys', mode: 'common', keyIds: [b], epoch: 'all' })
  await receive(state)
  await button('Copier le texte de Contrat.pdf.gcypher').click()
  assert.deepEqual(await last(), { op: 'copyText', id: files[2].id, epoch: 'all' })
  await receive({ ...state, clipboardMs: 30000 })
  await receive({ kind: 'clipboardCleared', revision: 42 })
  assert.ok(await button('Effacer la copie').isVisible())
  await receive({ kind: 'clipboardCleared', revision: 0 })
  assert.equal(await button('Effacer la copie').count(), 0)
  assert.ok(await picked.isChecked())
  await receive({ ...state, clipboardMs: 30000 })
  await button('Effacer la copie').click()
  assert.deepEqual(await last(), { op: 'clearClipboard' })
  await receive(state)
  assert.ok(await picked.isChecked())
  await page.locator('.entry .tags').last().click()
  const details = await page.getByRole('dialog').innerText()
  assert.match(details, /Travail/)
  assert.match(details, /Personnel/)
  assert.match(details, /Documents partagés/)
  await modal.screenshot({ path: 'target/visual/file-keys.png', animations: 'disabled', caret: 'hide' })
  await page.keyboard.press('Escape')
  await button('Ouvrir un autre trousseau').click()
  assert.equal(await page.locator('.ring-strip button').count(), 2)
  await page.locator('.ring-strip button').first().click()
  assert.deepEqual(await last(), { op: 'focusRing', desktop: true, id: first.id, epoch: 'all' })
  await receive({ ...state, ring: first, otherRings: [second], key: a })
  assert.equal(await page.locator('.key-list li').count(), 3)
  await guideShot(page, 'open-rings', 1020)
  await page.keyboard.press('Control+1')
  assert.ok(await picked.isChecked())
  assert.equal(await page.locator('.picker .options input:checked').count(), 2)
  await receive({ ...state, otherRings: [], work: { ...state.work, epoch: 'remaining', common: [] } })
  assert.ok(await picked.isChecked())
  assert.doesNotMatch(await page.locator('body').innerText(), /Travail/)
  assert.equal(await page.locator('.picker .options input:checked').count(), 0)
  assert.match(await page.locator('.entry .tags').last().innerText(), /Clés mémorisées/)
  assert.deepEqual(errors, [])
})

test('Resume is scoped to the local profile and the suspended screen hides the entire workspace', async (t) => {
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
  const last = () => page.evaluate(() => window.sent.at(-1))
  const profile = { id: 'a'.repeat(32), name: 'Mes contrats', groups: [], files: [] }
  const ring = sampleKeyring()
  const common = {
    kind: 'state', ring: null, key: '', files: [], rings: [], desktopRings: [], profiles: [],
    profile: null, message: '', error: false,
  }
  const state = {
    ...common, sessionPhase: 'unlocked', profile, profiles: [profile.id], desktopRings: [ring.id],
  }
  await receive({ ...state, revision: 1 })
  await button('Trousseaux').click()
  const strict = page.getByRole('button', { name: /^Ouvrir en mode strict/ })
  const withResume = page.getByRole('button', { name: /^Ouvrir avec reprise/ })
  for (const width of [320, 540, 860, 1160]) {
    await page.setViewportSize({ width, height: 780 })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
    assert.ok(await strict.isVisible() && await withResume.isVisible())
  }
  await guideShot(page, 'session-opening', 800)
  await strict.click()
  assert.deepEqual(await last(), { op: 'openDesktop', id: ring.id })
  await receive({ kind: 'notice', message: '', error: false })
  await withResume.click()
  assert.deepEqual(await last(), { op: 'openResumable', id: ring.id, profile: profile.id, desktop: true })
  const epoch = 'c'.repeat(32)
  const opened = {
    ...state, ring, key: ring.keys[0].id,
    work: { epoch, common: [], overrides: {}, matches: {}, added: [], results: {} },
  }
  await receive({ ...opened, revision: 2 })
  assert.ok(await button('Autoriser la reprise').isVisible())
  await page.keyboard.press('Control+1')
  assert.equal(await button('Suspendre').count(), 0)
  await button('Activer la reprise').click()
  assert.deepEqual(await last(), { op: 'authorizeResume', epoch, profile: profile.id, id: ring.id, desktop: true })
  await receive({ kind: 'notice', message: '', error: false })
  await button('Verrouillage après 5 min').click()
  await button('Autoriser la reprise de Travail').click()
  assert.deepEqual(await last(), { op: 'authorizeResume', epoch, profile: profile.id, id: ring.id, desktop: true })
  await receive({ ...opened, revision: 3, resumeReady: true, ring: { ...ring, resumeApproved: true } })
  await guideShot(page, 'session-policy', 820)
  assert.ok(await button('Suspendre maintenant').isEnabled())
  await page.keyboard.press('Control+1')
  assert.ok(await button('Suspension après 5 min').isVisible())
  for (const width of [320, 920, 1160]) {
    await page.setViewportSize({ width, height: 780 })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
  }
  await button('Suspendre').click()
  assert.deepEqual(await last(), { op: 'suspend' })
  await receive({ kind: 'locking' })
  assert.equal(await page.locator('.atelier').count(), 0)
  const paused = { ...common, sessionPhase: 'suspended', resumeSeconds: 1480, resumeAttempts: 3 }
  await receive({ ...paused, revision: 4, profiles: [profile.id], lockAck: true })
  assert.equal(await button('Reprendre avec le schéma').count(), 0)
  for (const extra of [
    { work: { ...opened.work, epoch: '', common: [ring.keys[0].id] } },
    { work: { ...opened.work, epoch: '', results: { private: 'stale' } } },
    { resumeReady: true },
    { sessionPhase: 'unlocked' },
  ]) {
    await receive({ ...paused, revision: 4, lockAck: true, ...extra })
    assert.equal(await button('Reprendre avec le schéma').count(), 0)
    assert.equal(await page.locator('.atelier').count(), 0)
  }
  await receive({ ...paused, revision: 4, lockAck: true })
  const resume = button('Reprendre avec le schéma')
  assert.ok(await resume.isVisible())
  assert.ok(await button('Trousseaux').isDisabled())
  assert.doesNotMatch(await page.locator('body').textContent(), /Mes contrats|Travail|Voyages/)
  await guideShot(page, 'suspended', 800)
  await page.setViewportSize({ width: 320, height: 700 })
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320)
  await page.keyboard.press('Control+o')
  assert.deepEqual(await last(), { op: 'suspend' })
  await resume.click()
  assert.deepEqual(await last(), { op: 'resume' })
  await receive({ ...paused, revision: 5, resumeAttempts: 2, error: true, message: 'Schéma incorrect.' })
  assert.match(await page.getByRole('alert').innerText(), /2 essais/)
  await page.keyboard.press('Control+l')
  assert.deepEqual(await last(), { op: 'lock' })
  const reason = 'Verrouillage après 5 min sans activité.'
  await receive({ ...common, revision: 6, sessionPhase: 'locked', lockAck: true, message: reason })
  assert.equal(await resume.count(), 0)
  await page.waitForTimeout(3600)
  assert.ok(await page.getByText(reason, { exact: true }).isVisible())
  const feedback = page.locator('.lock-feedback')
  assert.equal(await page.locator('.notice').count(), 0)
  const controls = await page.locator('.segmented-control').first().boundingBox()
  assert.ok((await feedback.boundingBox()).y >= controls.y + controls.height)
  await feedback.getByRole('button', { name: 'Fermer' }).click()
  assert.equal(await feedback.count(), 0)

  const other = { ...ring, id: 'b'.repeat(32), name: 'Autre', order: 1 }
  const multi = { ...opened, otherRings: [other], desktopRings: [ring.id, other.id] }
  await receive({ ...multi, revision: 7 })
  assert.equal(await button('Activer la reprise').count(), 0)
  const before = await last()
  await button('Gérer la reprise · 0/2').click()
  assert.deepEqual(await last(), before)
  for (const width of [320, 920, 1160]) {
    await page.setViewportSize({ width, height: 780 })
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width)
  }
  await button('Autoriser la reprise de Autre').click()
  assert.deepEqual(await last(), { op: 'authorizeResume', epoch, profile: profile.id, id: other.id, desktop: true })
  await receive({ ...multi, revision: 8, otherRings: [{ ...other, resumeApproved: true }] })
  await page.keyboard.press('Control+1')
  assert.ok(await button('Gérer la reprise · 1/2').isVisible())
  assert.equal(await button('Suspendre').count(), 0)
  await receive({ ...opened, revision: 9, otherRings: [{ ...other, id: 'temp', keys: [] }] })
  assert.match(await page.locator('.session-note').innerText(), /pour permettre la reprise/)
  assert.equal(await button('Activer la reprise').count(), 0)
  await receive({ ...opened, profile: null, revision: 10 })
  await button('Reprise par schéma').click()
  assert.ok(await page.getByRole('dialog').isVisible())
  assert.deepEqual(issues, [])
})
