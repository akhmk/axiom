// Pure model, no filesystem or editor. Run with Node 24.
import assert from 'node:assert/strict'
const pairs = {
  edit: ['old', 'new'], create: ['absent', 'new'], delete: ['old', 'absent']
}
const results = new Map()
function decide(valid, before, after, observed) {
  if (!valid) return 'review'
  let old = 0, next = 0
  for (let i = 0; i < observed.length; i++) {
    if (observed[i] === before[i]) old++
    else if (observed[i] === after[i]) next++
    else return 'conflict'
  }
  return old === observed.length ? 'abortable' :
    next === observed.length ? 'verify' : 'mixed'
}
for (const [a,b] of Object.values(pairs)) {
  for (const [c,d] of Object.values(pairs)) {
    const from = [a,c], to = [b,d]
    // Third state includes an unexpected absence or a different identity.
    for (const x of [a,b,'other']) for (const y of [c,d,'other']) {
      for (const valid of [false,true]) {
        const obs = [x,y], answer = decide(valid,from,to,obs)
        results.set(answer, (results.get(answer) ?? 0) + 1)
        assert.equal(decide(valid,from,to,obs), answer)
        if (!valid) assert.equal(answer,'review')
        else if (obs.includes('other')) assert.equal(answer,'conflict')
        else if (answer === 'abortable') assert.deepEqual(obs,from)
        else if (answer === 'verify') assert.deepEqual(obs,to)
        else {
          assert.equal(answer,'mixed')
          assert.notDeepEqual(obs,from)
          assert.notDeepEqual(obs,to)
        }
      }
    }
    // Crash after first write but before its progress record.
    assert.equal(decide(true,from,to,[b,c]),'mixed')
    assert.notEqual(decide(true,from,to,[b,c]),decide(true,from,to,from))
  }
}
assert.deepEqual(Object.fromEntries(results),
  {review:81, abortable:9, mixed:18, conflict:45, verify:9})
console.log(Object.fromEntries(results))
