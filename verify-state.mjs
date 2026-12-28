// Run with Node.js 22+ in an empty directory containing the two downloaded assets.
// No network, credentials, real accounts, or server involvement.
import {readFileSync} from 'node:fs';
import {createHash,randomBytes} from 'node:crypto';
import assert from 'node:assert/strict';
function checked(name, digest) {
  const data=readFileSync(new URL(name,import.meta.url));
  assert.equal(createHash('sha256').update(data).digest('hex'),digest,'Different release: '+name);
  return data;
}
const js=checked('mx12_mls_r1.js','0195bb4ea5d8fc860f5d03f4be138f2c29e097ba61b0ffc92c74819b821eec56');
const wasm=checked('mx12_mls_r1_bg.wasm','b94375ec9d729cd42ed5959a5e629ee7b6193c1173e6b8b13a9f7515bc76d8fb');
const {initSync,WasmMlsClient:Client}=await import('data:text/javascript;base64,'+js.toString('base64'));
initSync({module:wasm});
// Functional lifecycle checks. Use fresh in-memory fixtures for every suite.
for (const suite of [1, 79]) {
  const group = randomBytes(32);
  const alice = new Client(Buffer.from('Fixture A'));
  const bob = new Client(Buffer.from('Fixture B'));
  const clients = [alice, bob];
  const reload = client => {
    const next = Client.restore(client.snapshot());
    clients.push(next);
    assert.deepEqual(next.signature_public_key(), client.signature_public_key());
    assert.equal(next.epoch(group), client.epoch(group));
    return next;
  };
  const exchange = (from, to) => {
    const plain = randomBytes(32);
    const msg = JSON.parse(to.process_message(group, from.encrypt(group, plain)));
    assert.equal(msg.kind, 'application');
    assert.deepEqual(Buffer.from(msg.plaintext), plain);
  };
  try {
    alice.create_group(group, suite);
    const kp = JSON.parse(bob.generate_key_package(bob.credential_identity(), suite));
    const invitation = JSON.parse(alice.add_member(group, Uint8Array.from(kp.key_package)));
    bob.join_from_welcome(Uint8Array.from(invitation.welcome), Uint8Array.from(invitation.ratchet_tree));
    const epoch = alice.epoch(group);
    assert.equal(bob.epoch(group), epoch);
    alice.stage_rotation(group);
    const resumed = reload(alice);
    assert.ok(resumed.has_rotation(group));
    resumed.cancel_rotation(group);
    assert.equal(resumed.has_rotation(group), false);
    assert.equal(resumed.epoch(group), epoch);
    exchange(resumed, bob);
    const update = JSON.parse(resumed.stage_rotation(group));
    bob.process_message(group, Uint8Array.from(update.commit));
    resumed.complete_rotation(group);
    const a = reload(resumed), b = reload(bob);
    for (const c of [a, b]) {
      assert.equal(c.epoch(group), epoch + 1n);
      assert.equal(c.has_rotation(group), false);
    }
    exchange(a, b);
    exchange(b, a);
    console.log('PASS', suite, 'Cancel / Restart both / Bidirectional');
  } finally {
    for (const client of clients) client.free();
  }
}
