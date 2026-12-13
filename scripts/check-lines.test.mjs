import assert from 'node:assert/strict'
import test from 'node:test'
import { execFileSync, spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { countLines, exceedsBudget, isCode } from './check-lines.mjs'

test('baris kosong, komentar, CRLF dan baris akhir tanpa newline tetap dihitung', () => {
  assert.equal(countLines(''), 0)
  assert.equal(countLines('a\n'), 1)
  assert.equal(countLines('a\r\n\r\n// b'), 3)
  assert.equal(countLines('a\nb\n'), 2)
  assert.equal(countLines('<script setup>\n</script>\n<template/>\n<style/>'), 4)
})

test('batas tepat 400 dan pengecualian sementara hanya untuk file lama tanpa pertumbuhan', () => {
  assert.equal(exceedsBudget(countLines('x\n'.repeat(400))), false)
  assert.equal(exceedsBudget(countLines('x\n'.repeat(401))), true)
  assert.equal(exceedsBudget(401, 400), true)
  assert.equal(exceedsBudget(410, 411), false)
  assert.equal(exceedsBudget(410, 410), false)
  assert.equal(exceedsBudget(411, 410), true)
})

test('kode aplikasi, CLI, skrip, simulasi dan tes masuk dalam cakupan', () => {
  for (const file of ['page.vue', 'main.rs', 'a.test.ts', 'style.css', 'index.html', 'test.mjs',
    'assets/cli/bin/kova', 'run.ps1', 'review/demo.js', 'inspect.php', 'ci.yml', 'app.sh']) {
    assert.ok(isCode(file), file)
  }
  for (const file of ['Cargo.lock', 'package-lock.json', 'notes.md', 'icon.png', 'data.ndjson']) {
    assert.ok(!isCode(file), file)
  }
})

test('pemeriksaan repo menolak pertumbuhan, file baru dan pemindahan utang', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'kova-lines-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  const git = (...args) => execFileSync('git', args, { cwd })
  git('init', '-q')
  mkdirSync(join(cwd, 'scripts'))
  const script = join(cwd, 'scripts/check-lines.mjs')
  copyFileSync(new URL('./check-lines.mjs', import.meta.url), script)
  const write = (file, count) => writeFileSync(join(cwd, file), 'x\n'.repeat(count))
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { cwd, encoding: 'utf8' })
  const commit = () => {
    git('add', '.')
    git('-c', 'user.name=Test', '-c', 'user.email=test@example.test', 'commit', '-qm', 'fixture')
  }
  write('legacy.ts', 450)
  commit()
  assert.equal(run().status, 1)
  assert.equal(run('--report').status, 0)
  assert.equal(run('--base', 'HEAD').status, 0)
  renameSync(join(cwd, 'legacy.ts'), join(cwd, 'moved.ts'))
  assert.equal(run('--base', 'HEAD').status, 1)
  renameSync(join(cwd, 'moved.ts'), join(cwd, 'legacy.ts'))
  write('legacy.ts', 451)
  assert.equal(run('--base', 'HEAD').status, 1)
  write('legacy.ts', 405)
  assert.equal(run('--base', 'HEAD').status, 0)
  commit()
  write('legacy.ts', 406)
  assert.equal(run('--base', 'HEAD').status, 1)
  write('legacy.ts', 400)
  assert.equal(run().status, 0)
  write('new module.ts', 401)
  assert.match(run('--base', 'HEAD').stdout, /401\tnew module.ts/)
  git('add', '.')
  assert.equal(run('--base', 'HEAD').status, 1)
})
