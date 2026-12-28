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
const js=checked('mx12_rotate30.js','e6b6c396c37ea98b0f7b1b3687cdcbc916bf9a7e9fb80ebec9ba4d7395c35d5a');
const wasm=checked('mx12_rotate30_bg.wasm','12a13142630134901cfbb4fc3b7a69e792c6053d906303217ee5ce3aec769c4c');
const {initSync,WasmMlsClient:Client}=await import('data:text/javascript;base64,'+js.toString('base64'));
initSync({module:wasm});
for(const suite of [1,79]){
  const alice=new Client(Buffer.from('QA Alice')), bob=new Client(Buffer.from('QA Bob'));
  const group=randomBytes(32);
  alice.create_group(group,suite);
  const kp=JSON.parse(bob.generate_key_package(bob.credential_identity(),suite));
  const join=JSON.parse(alice.add_member(group,Uint8Array.from(kp.key_package)));
  const gid=bob.join_from_welcome(Uint8Array.from(join.welcome),Uint8Array.from(join.ratchet_tree));
  assert.deepEqual(Buffer.from(gid),group);
  const send=(sender,receiver)=>{
    const marker=randomBytes(48);
    const wire=sender.encrypt(group,marker);
    assert(!Buffer.from(wire).includes(marker));
    const msg=JSON.parse(receiver.process_message(group,wire));
    assert.equal(msg.kind,'application');
    assert.deepEqual(Buffer.from(msg.plaintext),marker);
  };
  send(alice,bob);
  const prev=alice.epoch(group);
  const update=JSON.parse(alice.stage_rotation(group));
  const restored=Client.restore(alice.snapshot());
  assert.deepEqual(JSON.parse(restored.stage_rotation(group)),update);
  bob.process_message(group,Uint8Array.from(update.commit));
  restored.complete_rotation(group);
  assert.equal(restored.epoch(group),prev+1n);
  assert.equal(bob.epoch(group),restored.epoch(group));
  send(bob,restored);
  console.log('PASS',suite,'Welcome / Application / Restore / Commit / Reply');
  for(const c of [alice,bob,restored])c.free();
}
