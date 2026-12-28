import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import test from 'node:test'

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..')
const source = path.join(root, 'npm/rust-anything')
const keys = [
  'darwin-arm64',
  'darwin-x64',
  'linux-arm64',
  'linux-arm64-musl',
  'linux-x64',
  'linux-x64-musl',
  'win32-x64',
]
const skip = process.platform === 'win32'

function fixture(t) {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'npm-launcher-'))
  t.after(() => fs.rmSync(temp, { recursive: true, force: true }))
  const main = path.join(temp, 'node_modules/rust-anything')
  fs.mkdirSync(path.join(main, 'bin'), { recursive: true })
  fs.copyFileSync(path.join(source, 'bin/rust-anything.js'), path.join(main, 'bin/rust-anything.js'))
  const pkg = JSON.parse(fs.readFileSync(path.join(source, 'package.json'), 'utf8'))
  pkg.optionalDependencies = Object.fromEntries(keys.map((key) => [`rust-anything-${key}`, '1.0.0']))
  fs.writeFileSync(path.join(main, 'package.json'), JSON.stringify(pkg, null, 2) + '\n')
  for (const key of keys) {
    const dir = path.join(temp, 'node_modules', `rust-anything-${key}`)
    fs.mkdirSync(dir, { recursive: true })
    fs.writeFileSync(
      path.join(dir, 'package.json'),
      JSON.stringify({ name: `rust-anything-${key}`, version: '1.0.0' }) + '\n',
    )
    const exe = path.join(dir, 'rust-anything')
    fs.writeFileSync(exe, `#!/bin/sh\necho ${key} "$@"\n`)
    fs.chmodSync(exe, 0o755)
  }
  const preload = path.join(temp, 'preload.cjs')
  fs.writeFileSync(
    preload,
    [
      "Object.defineProperty(process, 'platform', { value: process.env.TEST_PLATFORM })",
      "Object.defineProperty(process, 'arch', { value: process.env.TEST_ARCH })",
      'process.report.getReport = () => ({ header: { glibcVersionRuntime: process.env.TEST_GLIBC || undefined } })',
      '',
    ].join('\n'),
  )
  return {
    run(env, args = []) {
      const childEnv = { ...process.env, ...env }
      delete childEnv.NODE_OPTIONS
      if (!('TEST_GLIBC' in env)) delete childEnv.TEST_GLIBC
      if (!('RUST_ANYTHING_LIBC' in env)) delete childEnv.RUST_ANYTHING_LIBC
      return spawnSync(process.execPath, ['--require', preload, path.join(main, 'bin/rust-anything.js'), ...args], {
        encoding: 'utf8',
        env: childEnv,
      })
    },
  }
}

test('selects the glibc or musl binary for the host', { skip }, (t) => {
  const { run } = fixture(t)
  const cases = [
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'x64', TEST_GLIBC: '2.39', RUST_ANYTHING_LIBC: 'typo' }, 'linux-x64'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'x64', RUST_ANYTHING_LIBC: 'typo' }, 'linux-x64-musl'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'x64', TEST_GLIBC: '2.39' }, 'linux-x64'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'x64' }, 'linux-x64-musl'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'x64', RUST_ANYTHING_LIBC: 'glibc' }, 'linux-x64'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'arm64', TEST_GLIBC: '2.39' }, 'linux-arm64'],
    [{ TEST_PLATFORM: 'linux', TEST_ARCH: 'arm64' }, 'linux-arm64-musl'],
    [{ TEST_PLATFORM: 'darwin', TEST_ARCH: 'arm64' }, 'darwin-arm64'],
    [{ TEST_PLATFORM: 'darwin', TEST_ARCH: 'arm64', RUST_ANYTHING_LIBC: 'musl' }, 'darwin-arm64'],
  ]
  for (const [env, key] of cases) {
    const result = run(env, ['hello', 'world'])
    assert.equal(result.status, 0, `${JSON.stringify(env)}: ${result.stderr}`)
    assert.equal(result.stdout, `${key} hello world\n`)
  }
})

test('RUST_ANYTHING_LIBC=musl chooses the musl binary on glibc', { skip }, (t) => {
  const { run } = fixture(t)
  const result = run(
    { TEST_PLATFORM: 'linux', TEST_ARCH: 'x64', TEST_GLIBC: '2.28', RUST_ANYTHING_LIBC: 'musl' },
    ['hello'],
  )
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, 'linux-x64-musl hello\n')
})
