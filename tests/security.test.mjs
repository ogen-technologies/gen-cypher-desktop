import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'

test('The embedded document only authorizes its own two exact bundles', () => {
  const page = readFileSync('dist/gen-cypher-desktop.html', 'utf8')
  const policy = page.match(/<meta http-equiv="Content-Security-Policy" content="([^"]+)">/)
  assert.ok(policy)
  const code = [...page.matchAll(/<script type="module">([\s\S]*?)<\/script>/g)]
  const css = [...page.matchAll(/<style>([\s\S]*?)<\/style>/g)]
  assert.equal(code.length, 1)
  assert.equal(css.length, 1)
  const hash = (data) => "'sha256-" + createHash('sha256').update(data).digest('base64') + "'"
  assert.deepEqual(policy[1].split('; '), [
    "default-src 'none'",
    'script-src ' + hash(code[0][1]),
    'style-src ' + hash(css[0][1]),
    'img-src data:',
    'font-src data:',
    "connect-src 'none'",
    "form-action 'none'",
    "base-uri 'none'",
    "object-src 'none'",
  ])
  const markup = page
    .replace(code[0][0], '')
    .replace(css[0][0], '')
    .replace(/<link rel="icon" type="image\/svg\+xml" href="data:image\/svg\+xml,[^"]+">/, '')
  assert.ok(!/<(?:base|script|link|iframe|object|embed|form|style)\b|\s(?:src|href)\s*=/i.test(markup))
  assert.ok(!/@import\b/i.test(css[0][1]))
  for (const match of css[0][1].matchAll(/url\(([^)]+)\)/g)) assert.ok(/^["']?data:/.test(match[1]))
})

test('Native WebKit settings, permissions and navigation stay fail-closed', () => {
  const shell = readFileSync('native/shell.c', 'utf8')
  for (const setting of [
    'enable-developer-extras',
    'enable-html5-local-storage',
    'enable-html5-database',
    'allow-file-access-from-file-urls',
    'enable-media-stream',
    'enable-webrtc',
    'enable-webgl',
  ])
    assert.ok(shell.includes('"' + setting + '", FALSE'), setting)
  for (const entry of [
    'webkit_network_session_new_ephemeral()',
    'webkit_web_view_load_html(view, html, NULL)',
    '"permission-request", G_CALLBACK(deny_permission)',
    'webkit_permission_request_deny(r)',
    '"decide-policy", G_CALLBACK(policy)',
    '!g_strcmp0(uri, "about:blank")',
    'webkit_policy_decision_ignore(decision)',
    '"web-process-terminated", G_CALLBACK(web_stopped)',
  ])
    assert.ok(shell.includes(entry), entry)
  assert.doesNotMatch(shell, /webkit_permission_request_allow|webkit_web_view_load_uri/)
})
