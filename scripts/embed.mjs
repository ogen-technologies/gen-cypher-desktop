// Build one immutable document. No file:// permission, localhost server or runtime fetch.
import { readFileSync, writeFileSync, readdirSync } from 'node:fs'
import { createHash } from 'node:crypto'
const files = readdirSync('dist/assets')
function load(ext) {
  const matches = files.filter((f) => f.endsWith(ext))
  if (matches.length !== 1) throw new Error('Expected one ' + ext + ' bundle')
  return readFileSync('dist/assets/' + matches[0], 'utf8')
}
const js = load('.js').replaceAll(/<\/script/gi, '<\\/script')
const css = load('.css')
const hash = (data) => "'sha256-" + createHash('sha256').update(data).digest('base64') + "'"
const csp = [
  "default-src 'none'",
  'script-src ' + hash(js),
  'style-src ' + hash(css),
  'img-src data:',
  'font-src data:',
  "connect-src 'none'",
  "form-action 'none'",
  "base-uri 'none'",
  "object-src 'none'",
].join('; ')
const html = readFileSync('dist/index.html', 'utf8')
  .replace(/<script [^>]+><\/script>/, '')
  .replace(/<link [^>]+stylesheet[^>]*>/, '')
  .replace(
    '</head>',
    () =>
      '<meta http-equiv="Content-Security-Policy" content="' + csp + '"><style>' + css + '</style></head>',
  )
  .replace('</body>', () => '<script type="module">' + js + '</script></body>')
writeFileSync('dist/gen-cypher-desktop.html', html)
