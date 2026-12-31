// Assemble the attribution files shipped with the local dependencies.
// No network or browser access is needed during this step.
import { dirname, join } from 'node:path'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'

const metadata = JSON.parse(readFileSync(0, 'utf8'))
let result = 'Gen-Cypher Desktop · GPL-3.0-or-later · See LICENSE\nGen-Cypher Desktop · Composants tiers\n'
const seen = new Map()
function notice(name, license, root) {
  result += '\n\n' + name + ' · ' + license + '\n'
  const files = readdirSync(root, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(license|licence|copying|notice)([-._]|$)/i.test(f.name))
    .map((f) => f.name)
    .sort()
  for (const f of files) {
    const text = readFileSync(join(root, f), 'utf8').trim()
    if (seen.has(text)) result += f + ' — ' + seen.get(text) + '\n'
    else {
      seen.set(text, name + ' / ' + f)
      result += '\n' + f + '\n' + text + '\n'
    }
  }
}
for (const dep of metadata.packages)
  if (dep.name !== 'gen-cypher-desktop')
    notice(dep.name + ' ' + dep.version, dep.license ?? '', dirname(dep.manifest_path))
for (const dep of ['vue', '@vue/runtime-core', '@vue/runtime-dom', '@vue/shared', '@vue/reactivity']) {
  const root = join('node_modules', dep)
  const { version, license } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
  notice(dep + ' ' + version, license, root)
}
notice('DM Sans', 'OFL', 'ui/assets/fonts/dm-sans')
notice('Manrope', 'OFL', 'ui/assets/fonts/manrope')
notice('Lucide & Feather', 'ISC + MIT', 'ui/assets/icons')
writeFileSync(process.argv[2], result)
