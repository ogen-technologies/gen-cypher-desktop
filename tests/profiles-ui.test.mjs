import test from 'node:test'
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { existsSync, readdirSync } from 'node:fs'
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

async function setup(t) {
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
  const dialog = page.getByRole('dialog')
  return { page, button, receive, sent, dialog, issues }
}
test('Profile picker, long names, destructive actions and lock reset', async (t) => {
  const { page, button, receive, sent, dialog, issues } = await setup(t)
  const id = 'abce0011'.repeat(4)
  const name = 'Documents et archives de la coopérative des artisans'
  const state = {
    kind: 'state',
    profiles: [id, ...Array.from({ length: 7 }, (_, i) => '4' + i + '2'.repeat(30))],
    message: '',
    error: false,
  }
  await receive({ ...state, revision: 1 })
  await button('Ouvrir un profil').click()
  assert.equal(await dialog.evaluate((el) => el.parentElement.tagName), 'BODY')
  const options = dialog.getByRole('group', { name: 'Profils locaux' }).getByRole('button')
  assert.equal(await options.count(), state.profiles.length)
  assert.equal(await options.first().locator('.open-cue').innerText(), 'Ouvrir')
  assert.equal(await dialog.locator('.primary-button').count(), 0)
  await dialog.getByLabel('Filtrer par code de profil').fill('ABCE 00')
  assert.equal(await options.count(), 1)
  await options.first().click()
  assert.deepEqual(await sent(), { op: 'profileOpen', id })

  await receive({ ...state, revision: 2, profile: { id, name, groups: [], files: [] } })
  const summary = page.locator('#profile-summary')
  assert.equal(await summary.innerText(), name)
  assert.ok(
    await summary.evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight),
  )
  await button('Paramètres du profil').click()
  const remove = dialog.getByRole('button', { name: 'Supprimer ce profil' })
  const save = dialog.getByRole('button', { name: 'Enregistrer' })
  const backup = dialog.getByRole('button', { name: 'Exporter le profil' })
  assert.ok(!(await remove.isVisible()))
  assert.ok(await save.isDisabled())
  assert.ok(await backup.isEnabled())
  await dialog.locator('summary').click()
  assert.ok(await remove.isVisible())
  await page.setViewportSize({ width: 320, height: 590 })
  assert.ok(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth && el.clientWidth <= innerWidth))
  await dialog.getByLabel('Nom du profil').fill('Nouveau nom')
  assert.equal(await dialog.locator('summary').count(), 0)
  assert.ok(await backup.isDisabled())
  assert.ok(await save.isEnabled())
  await receive({ kind: 'locking' })
  assert.equal(await page.locator('dialog[open]').count(), 0)
  assert.equal(await page.getByText(name, { exact: true }).count(), 0)
  assert.equal((await sent()).op, 'profileOpen')
  assert.deepEqual(issues, [])
})

test('Private group drag, mixed selection, cancellation, export preview and keyboard alternative', async (t) => {
  const { page, button, receive, sent, dialog, issues } = await setup(t)
  const profile = 'abcd'.repeat(8),
    group = 'e'.repeat(32),
    second = 'b'.repeat(32)
  const queue = [
    { id: '1'.repeat(24), name: 'Rapport annuel.pdf', encrypted: false, copyable: true, size: 156000 },
    { id: '2'.repeat(24), name: 'Notes.txt', encrypted: false, copyable: true, size: 120 },
  ]
  const saved = {
    id: 'a'.repeat(32),
    group: '',
    name: 'Rapport mensuel.pdf',
    encrypted: false,
    size: 80900,
    copyable: true,
    linked: true,
  }
  const state = {
    kind: 'state',
    revision: 1,
    profile: {
      id: profile,
      name: 'Mon classement',
      files: [saved],
      groups: [
        { id: group, name: 'Travail' },
        { id: second, name: 'Personnel' },
      ],
    },
    profiles: [profile],
    files: queue,
    message: '',
    error: false,
  }
  await receive(state)
  const events = () => page.evaluate(() => window.sent.filter((m) => m.op !== 'init'))
  const from = page.locator('.entry .filelabel').first()
  assert.deepEqual(await page.locator('.group > span').allTextContents(), [
    'Tous les fichiers',
    'Travail',
    'Personnel',
    'Temporaires',
    'Sans groupe',
  ])
  const to = page.locator('[data-group-target="' + group + '"]')
  const move = async (target) => {
    const rect = await target.boundingBox()
    await page.mouse.move(rect.x + rect.width / 2, rect.y + rect.height / 2, { steps: 10 })
  }
  async function drag() {
    await move(from)
    await page.mouse.down()
    await move(to)
    await page.locator('.drop-active').waitFor()
  }
  await page.getByLabel('Tout sélectionner').check()
  await page.getByLabel('Rechercher un fichier').fill('rapport')
  await drag()
  assert.match(await page.locator('.group-drag-preview').innerText(), /2 fichiers/)
  await page.screenshot({ path: 'target/visual/group-drag.png', animations: 'disabled' })
  await page.keyboard.press('Escape')
  await page.mouse.up()
  assert.deepEqual(await events(), [])
  await drag()
  await page.mouse.up()
  assert.deepEqual(await sent(), {
    op: 'librarySave',
    profile,
    ids: [queue[0].id, saved.id],
    name: '',
    id: group,
  })
  assert.equal(await page.locator('.entry input:checked').count(), 2)
  await receive({ ...state, revision: 2 })
  await page.getByLabel('Rechercher un fichier').fill('')
  await page.getByLabel('Tout sélectionner').uncheck()
  await page.locator('.entry .filelabel').last().dragTo(to)
  assert.deepEqual(await sent(), { op: 'libraryMove', profile, ids: [saved.id], id: group })
  await receive({ ...state, revision: 3 })
  await button('Exporter le profil').click()
  assert.match(await dialog.innerText(), /2 fichiers temporaires exclus/)
  await page.screenshot({ path: 'target/visual/profile-export.png', animations: 'disabled' })
  await button('Organiser d’abord').click()
  assert.equal(await dialog.getByRole('checkbox').count(), 2)
  await dialog.getByRole('checkbox').last().uncheck()
  await dialog.locator('select').selectOption(group)
  await button('Enregistrer').click()
  assert.deepEqual(await sent(), { op: 'librarySave', profile, ids: [queue[0].id], name: '', id: group })
  await receive({ ...state, revision: 4 })
  await button('Exporter le profil').click()
  await button('Exporter le classement').click()
  assert.deepEqual(await sent(), { op: 'profileBackup', profile })
  await receive({ ...state, revision: 5 })
  const before = await events()
  await drag()
  await receive({ ...state, revision: 6 })
  await page.mouse.up()
  assert.deepEqual(await events(), before)
  await drag()
  await receive({ kind: 'locking' })
  await page.mouse.up()
  assert.equal(await page.locator('.group-drag-preview').count(), 0)
  assert.deepEqual(await events(), before)
  assert.deepEqual(issues, [])
})

test('A newly created group remains in reach at the 64-group limit, without changing selection', async (t) => {
  const { page, button, receive, sent, dialog, issues } = await setup(t)
  const id = 'c'.repeat(32)
  const groups = Array.from({ length: 63 }, (_, i) => ({
    id: i.toString(16).padStart(32, '0'),
    name: 'Groupe ' + (i + 1),
  }))
  const files = [{ id: 'a'.repeat(24), name: 'Essai.txt', size: 12, encrypted: false }]
  const state = {
    kind: 'state',
    revision: 1,
    profiles: [id],
    files,
    message: '',
    error: false,
    profile: { id, name: 'Classement', groups, files: [] },
  }
  await receive(state)
  assert.equal(await page.locator('.saved-count').innerText(), 'Aucun fichier enregistré')
  await page.getByLabel('Tout sélectionner').check()
  await button('Créer un groupe').click()
  await dialog.getByLabel('Nom du groupe').fill('Nouveau')
  await dialog.getByRole('button', { name: 'Créer', exact: true }).click()
  assert.deepEqual(await sent(), { op: 'groupNew', name: 'Nouveau', profile: id })
  const created = { id: 'f'.repeat(32), name: 'Nouveau' }
  await receive({ ...state, revision: 2, profile: { ...state.profile, groups: [...groups, created] } })
  const last = page.locator('[data-group-target="' + created.id + '"]')
  assert.ok(
    await last.evaluate((el) => {
      const bounds = el.parentElement.getBoundingClientRect()
      const row = el.getBoundingClientRect()
      return row.top >= bounds.top && row.bottom <= bounds.bottom + 1
    }),
  )
  assert.equal(await page.locator('.entry input:checked').count(), 1)
  await page.locator('.entry .filelabel').dragTo(last)
  assert.deepEqual(await sent(), {
    op: 'librarySave',
    name: '',
    profile: id,
    id: created.id,
    ids: [files[0].id],
  })
  await receive({ ...state, revision: 3 })
  await page.locator('.folders .list').evaluate((el) => {
    el.scrollTop = 0
  })
  await page.locator('.entry .filelabel').dragTo(page.locator('[data-group-target=""]'))
  assert.deepEqual(await sent(), { op: 'librarySave', name: '', profile: id, id: '', ids: [files[0].id] })
  assert.deepEqual(issues, [])
})

test('Locked profiles can only request removal of an explicit, visible selection', async (t) => {
  const { page, button, receive, sent, dialog, issues } = await setup(t)
  const profiles = ['55ab340e'.repeat(4), '916efe3d'.repeat(4)]
  const state = { kind: 'state', revision: 1, profiles, profile: null, error: false, message: '' }
  await receive(state)
  await button('Ouvrir un profil').click()
  const manage = button('Supprimer des profils…')
  await manage.click()
  assert.ok(await button('Supprimer (0)…').isDisabled())
  const all = dialog.getByLabel('Tout sélectionner')
  assert.ok(await all.evaluate((el) => el === document.activeElement))
  await page.keyboard.press('Space')
  assert.ok(await button('Supprimer (2)…').isEnabled())
  await page.screenshot({ path: 'target/visual/profile-removal.png', animations: 'disabled' })
  await page.keyboard.press('Escape')
  assert.ok(await manage.isVisible())
  assert.equal((await sent()).op, 'init')
  await manage.click()
  await dialog.getByLabel('Sélectionner le profil 916EFE3D').check()
  await button('Supprimer (1)…').click()
  assert.deepEqual(await sent(), { op: 'prepareProfileRemoval', ids: [profiles[1]] })
  assert.equal(await dialog.count(), 0)
  const many = [
    profiles[0],
    '55ab340e' + 'b'.repeat(24),
    ...Array.from({ length: 7 }, (_, i) => String(i) + '3'.repeat(31)),
  ]
  await receive({ ...state, revision: 2, profiles: many })
  await button('Ouvrir un profil').click()
  await manage.click()
  await page.setViewportSize({ width: 320, height: 590 })
  await all.check()
  const search = dialog.getByLabel('Filtrer par code de profil')
  await search.fill('55AB')
  assert.ok(await button('Supprimer (0)…').isDisabled())
  assert.ok(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth && el.clientWidth <= innerWidth))
  assert.equal(await dialog.getByText(many[1].toUpperCase(), { exact: true }).count(), 1)
  await dialog.getByLabel('Sélectionner les résultats').check()
  await button('Supprimer (2)…').click()
  assert.deepEqual(await sent(), { op: 'prepareProfileRemoval', ids: many.slice(0, 2) })
  await receive({ ...state, revision: 3 })
  // At compact widths the sidebar is collapsed. Use the profile shortcut.
  await page.keyboard.press('Control+4')
  await manage.click()
  await all.check()
  await receive({ kind: 'locking' })
  assert.equal(await page.locator('dialog[open]').count(), 0)
  assert.equal(await page.evaluate(() => window.sent.some((m) => m.op === 'commitProfileRemoval')), false)
  assert.deepEqual(issues, [])
})
