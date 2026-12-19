// Independent UTF-8 / UTF-16 oracle for later differential tests.
import assert from 'node:assert/strict'
const inputs = ['','a\r\nb\n','a\rb','e\u0301','😀\t👩🏽‍💻','עברית العربية','🇫🇷\n中\r\n']
let valid = 0, split = 0, surrogate = 0
for (const text of inputs) {
  const buf = Buffer.from(text)
  const map = new Map()
  let byte = 0, row = 0, col = 0
  for (const scalar of text) {
    if (byte && buf[byte-1] === 13 && buf[byte] === 10) split++
    else map.set(byte,[row,col])
    byte += Buffer.byteLength(scalar)
    if (scalar === '\n') {row++; col = 0}
    else col += scalar.length
    if (scalar.length === 2) surrogate++
  }
  map.set(byte,[row,col])
  const lines = text.split('\n')
  for (const [offset,[line,units]] of map) {
    const prefix = lines.slice(0,line).map(s=>s+'\n').join('') +
      lines[line].slice(0,units)
    assert.deepEqual(Buffer.from(prefix), buf.subarray(0,offset))
    valid++
  }
  assert.equal(new Set([...map.values()].map(x=>x.join(','))).size,map.size)
}
assert.equal(split,2)
console.log({valid,split,surrogate})
