import test from 'node:test'
import { existsSync, mkdtempSync, rmSync, mkdirSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { execFileSync } from 'node:child_process'
import { setTimeout as delay } from 'node:timers/promises'
const tools = resolve('target/test-tools')
const bin = resolve('target/release/gen-cypher-desktop')
const packaged = resolve('release/bin/gen-cypher-desktop-bin')
const launcher =
  existsSync(packaged) && existsSync(bin) && readFileSync(packaged).equals(readFileSync(bin))
    ? resolve('release/bin/gen-cypher-desktop')
    : bin
const available =
  existsSync(bin) &&
  existsSync('/usr/bin/gnome-keyring-daemon') &&
  (existsSync(join(tools, 'Xvfb')) || existsSync('/usr/bin/Xvfb'))
// Use a clean home and bus for both backends. Never connect to the user's display.
async function runDesktop(backend, command, args, timeout) {
  const home = mkdtempSync(join(tmpdir(), 'gen-cypher-desktop-display-'))
  mkdirSync('target/visual', { recursive: true })
  const env = {
    PATH: tools + ':/usr/bin:/bin',
    LD_LIBRARY_PATH: tools,
    HOME: home,
    LANG: 'C.UTF-8',
    XDG_DATA_HOME: home + '/data',
    XDG_CACHE_HOME: home + '/cache',
    XDG_CONFIG_HOME: home + '/config',
    XDG_RUNTIME_DIR: home,
    GDK_BACKEND: backend,
    GIO_USE_VFS: 'local',
    GIO_USE_VOLUME_MONITOR: 'unix',
    GSK_RENDERER: 'cairo',
    GTK_A11Y: 'none',
    LIBGL_ALWAYS_SOFTWARE: '1',
  }
  try {
    execFileSync(command, args, { env, stdio: 'inherit', timeout })
  } finally {
    // The D-Bus document portal can still be releasing its FUSE mount after
    // dbus-run-session exits. Wait for it before traversing the temporary home.
    const root = home.replaceAll(' ', '\\040') + '/'
    for (let attempt = 0; ; attempt++) {
      const mounted = readFileSync('/proc/self/mountinfo', 'utf8')
        .split('\n')
        .some((line) => line.split(' ')[4]?.startsWith(root))
      if (!mounted) break
      if (attempt === 100) throw new Error('Temporary desktop still has a mounted filesystem')
      await delay(50)
    }
    rmSync(home, { force: true, recursive: true, maxRetries: 5 })
  }
}

const viewerIdle = process.env.GCD_TEST_IDLE === 'viewer'
const realIdle = viewerIdle || process.env.GCD_TEST_IDLE === '1'
const resumeTimeout = realIdle ? 355000 : 45000
test(
  'Native profile-bound suspension, pattern resume and priority lock' + (realIdle ? ' after real inactivity' : ''),
  {
    skip: !available && 'Build the release binary and install Xvfb and GNOME Keyring',
    timeout: resumeTimeout + 5000,
  },
  async () =>
    runDesktop(
      'x11',
      'xvfb-run',
      [
        '-a',
        '-s',
        '-screen 0 1240x880x24 -nolisten tcp',
        'dbus-run-session',
        '--',
        'python3',
        '-B',
        'tests/resume.py',
        bin,
        ...(realIdle ? ['--idle'] : []),
        ...(viewerIdle ? ['--viewer'] : []),
      ],
      resumeTimeout,
    ),
)

test(
  'Native selections and direct text and PDF clipboard on a private display',
  {
    skip: !available && 'Build the release binary and install the X11 viewer test tools',
    timeout: 115000,
  },
  async () =>
    runDesktop(
      'x11',
      'xvfb-run',
      [
        '-a',
        '-s',
        '-screen 0 1240x880x24 -nolisten tcp',
        'dbus-run-session',
        '--',
        'python3',
        '-B',
        'tests/selection.py',
        bin,
      ],
      110000,
    ),
)

const compositor = ['/usr/bin/weston', '/usr/bin/gnome-shell'].find((p) => existsSync(p))
test(
  'Wayland publishes the launcher ID for the dock',
  {
    skip: (!compositor || !existsSync(bin)) && 'Build the release binary and install Weston or GNOME Shell',
    timeout: 45000,
  },
  async () =>
    runDesktop(
      'wayland',
      'dbus-run-session',
      ['--', 'python3', '-B', 'tests/wayland.py', launcher, compositor],
      35000,
    ),
)
test(
  'GTK and WebKitGTK in an isolated virtual display',
  { skip: !available && 'Build the release binary and install Xvfb and GNOME Keyring', timeout: 195000 },
  async () => {
    return runDesktop(
      'x11',
      'xvfb-run',
      [
        '-a',
        '-s',
        '-screen 0 1240x880x24 -nolisten tcp',
        'dbus-run-session',
        '--',
        'python3',
        '-B',
        'tests/display.py',
        bin,
        launcher,
      ],
      185000,
    )
  },
)
for (const [version, width] of [
  ['0.1.0', 64],
  ['0.1.1', 32],
  ['0.2.1', 32],
  ['0.2.1', 64],
  ['before-rename', 32],
  ['before-rename', 64],
  ['before-atelier', 32],
  ['before-atelier', 64],
  ['1.4.0', 'update'],
]) {
  const legacy = resolve('target/compat/' + version)
  test(
    width === 'update'
      ? 'Update a ' + version + ' keyring backup and recover both keys in both versions'
      : 'K' + width * 8 + ' backups and files interoperate with the previous build ' + version,
    {
      timeout: 90000,
      skip: (!existsSync(legacy) || !existsSync(bin)) && 'Trusted local compatibility binary unavailable',
    },
    () => {
      execFileSync('python3', ['-B', 'tests/compat.py', legacy, bin, String(width)], {
        stdio: 'inherit',
        timeout: 85000,
      })
    },
  )
}

for (const initial of [bin, resolve('target/compat/0.2.1'), resolve('target/compat/before-rename')]) {
  test(
    'Secret Service and isolated profile catalogs' +
      (initial === bin ? '' : ' upgraded from ' + initial.split('/').pop()),
    {
      skip:
        !existsSync(bin) || !existsSync('/usr/bin/gnome-keyring-daemon')
          ? 'Release or Secret Service unavailable'
          : !existsSync(initial) && 'Trusted local compatibility binary unavailable',
      timeout: 155000,
    },
    () => {
      const home = mkdtempSync(join(tmpdir(), 'gen-cypher-desktop-profiles-'))
      try {
        execFileSync('dbus-run-session', ['--', 'python3', '-B', 'tests/profiles.py', bin, initial], {
          env: {
            PATH: '/usr/bin:/bin',
            HOME: home,
            LANG: 'C.UTF-8',
            XDG_DATA_HOME: home + '/data',
            XDG_CONFIG_HOME: home + '/config',
            XDG_CACHE_HOME: home + '/cache',
            XDG_RUNTIME_DIR: home,
          },
          stdio: 'inherit',
          timeout: 150000,
        })
      } finally {
        rmSync(home, { force: true, recursive: true, maxRetries: 5 })
      }
    },
  )
}
