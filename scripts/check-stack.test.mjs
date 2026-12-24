import assert from 'node:assert/strict'
import test from 'node:test'
import { stackReserve } from './check-stack.mjs'

function pe(stack, magic = 0x20b) {
  const b = Buffer.alloc(512)
  b.writeUInt32LE(0x80, 0x3c)
  b.write('PE\0\0', 0x80, 'latin1')
  b.writeUInt16LE(magic, 0x80 + 24)
  b.writeBigUInt64LE(BigInt(stack), 0x80 + 24 + 72)
  return b
}

test('reads the stack reserve of a 64-bit exe', () => {
  assert.equal(stackReserve(pe(8 * 1024 * 1024)), 8388608)
})

test('rejects other files', () => {
  assert.throws(() => stackReserve(Buffer.alloc(512)), /not a PE file/)
  assert.throws(() => stackReserve(pe(1, 0x10b)), /64-bit/)
})
