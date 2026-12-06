import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { setTimeout } from 'node:timers/promises';

const [coreBin, baseUrl = 'http://127.0.0.1:4173'] = process.argv.slice(2);
if (!coreBin) throw new Error('Usage: node scripts/regtest.mjs <Bitcoin Core bin directory> [visualiser URL]');

const datadir = mkdtempSync(join(tmpdir(), 'sighashlab-regtest-'));
const suffix = process.platform === 'win32' ? '.exe' : '';
const common = ['-regtest', '-datadir=' + datadir];
const probe = createServer();
await new Promise((resolve, reject) => {
  probe.once('error', reject);
  probe.listen(0, '127.0.0.1', resolve);
});
const port = probe.address().port;
await new Promise(resolve => probe.close(resolve));
const node = spawn(join(coreBin, 'bitcoind' + suffix), [
  ...common, '-server', '-fallbackfee=0.0002', '-listen=0', '-connect=0', '-rpcport=' + port, '-printtoconsole=0',
], { stdio: 'ignore', windowsHide: true });
const exited = new Promise(resolve => {
  node.once('exit', resolve);
  node.once('error', resolve);
});
function rpc(...args) {
  const result = execFileSync(join(coreBin, 'bitcoin-cli' + suffix), [
    ...common, '-rpcport=' + port, ...args,
  ], { encoding: 'utf8', windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] }).trim();
  try { return JSON.parse(result); } catch { return result; }
}

let ready = false;
try {
  const cookie = join(datadir, 'regtest', '.cookie');
  for (let attempt = 0; !existsSync(cookie) && attempt < 100; attempt++) {
    if (node.exitCode !== null) throw new Error('Bitcoin Core exited during startup');
    await setTimeout(100);
  }
  rpc('-rpcwait', '-rpcwaittimeout=30', 'getblockchaininfo');
  ready = true;
  rpc('createwallet', 'sighashlab');
  const address = rpc('getnewaddress', '', 'bech32');
  const blocks = rpc('generatetoaddress', '101', address);
  const blockHash = blocks.at(-1);
  const coreBlock = rpc('getblock', blockHash);
  const blockResult = await fetch(baseUrl + '/api/inspect', {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ hex: rpc('getblock', blockHash, '0'), block: true }),
  });
  assert.equal(blockResult.status, 200);
  assert.deepEqual(await blockResult.json(), {
    version: coreBlock.version, previousBlock: coreBlock.previousblockhash, merkleRoot: coreBlock.merkleroot,
    time: coreBlock.time, bits: Number.parseInt(coreBlock.bits, 16), nonce: coreBlock.nonce,
    transactions: coreBlock.nTx,
  });
  console.log('Regtest block header and transaction count match Bitcoin Core');
  for (const type of ['legacy', 'bech32', 'bech32m']) {
    const destination = rpc('getnewaddress', '', type);
    const fundingId = rpc('sendtoaddress', destination, '1');
    rpc('generatetoaddress', '1', address);
    const funding = rpc('gettransaction', fundingId, 'false', 'true').decoded;
    const output = funding.vout.find(output => output.scriptPubKey.address === destination);
    assert.ok(output);
    const raw = rpc('createrawtransaction', JSON.stringify([{ txid: fundingId, vout: output.n }]), JSON.stringify({ [address]: 0.999 }));
    const signed = rpc('signrawtransactionwithwallet', raw);
    assert.equal(signed.complete, true);
    assert.equal(rpc('testmempoolaccept', JSON.stringify([signed.hex]))[0].allowed, true);
    const core = rpc('decoderawtransaction', signed.hex);
    const response = await fetch(baseUrl + '/api/inspect', {
      method: 'POST', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ hex: signed.hex, verify: [{ value: '100000000', script: output.scriptPubKey.hex }] }),
    });
    assert.equal(response.status, 200);
    const lab = await response.json();
    assert.equal(lab.verified, 1);
    assert.equal(lab.version, core.version);
    assert.equal(lab.lockTime, core.locktime);
    assert.equal(lab.size, core.size);
    assert.equal(lab.hasWitness, type !== 'legacy');
    assert.deepEqual(lab.inputs, core.vin.map(input => ({
      txid: input.txid, vout: input.vout, sequence: input.sequence,
      script: input.scriptSig.hex, witness: input.txinwitness ?? [],
    })));
    assert.deepEqual(lab.outputs, core.vout.map(output => ({
      value: String(Math.round(output.value * 100_000_000)), script: output.scriptPubKey.hex,
    })));
    const unlocking = Buffer.from(core.vin[0].scriptSig.hex, 'hex');
    const signature = type === 'legacy'
      ? unlocking.subarray(1, 1 + unlocking[0]).toString('hex')
      : core.vin[0].txinwitness[0];
    const altered = Buffer.from(signature, 'hex');
    altered[12] ^= 1;
    const corrupted = signed.hex.replace(signature, altered.toString('hex'));
    assert.notEqual(corrupted, signed.hex);
    const rejected = await fetch(baseUrl + '/api/inspect', {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ hex: corrupted, verify: [{ value: '100000000', script: output.scriptPubKey.hex }] }),
    });
    assert.equal(rejected.status, 400);
    console.log(type + ' spend matches Bitcoin Core and its signature verifies');
  }
  const fundingAddress = rpc('getnewaddress', '', 'bech32');
  const fundingId = rpc('sendtoaddress', fundingAddress, '1');
  rpc('generatetoaddress', '1', address);
  const funding = rpc('gettransaction', fundingId, 'false', 'true').decoded;
  const vout = funding.vout.find(output => output.scriptPubKey.address === fundingAddress).n;
  function spend(txid, vout, amount) {
    const raw = rpc('createrawtransaction', JSON.stringify([{ txid, vout }]), JSON.stringify({ [address]: amount }));
    const signed = rpc('signrawtransactionwithwallet', raw);
    assert.equal(signed.complete, true);
    return rpc('sendrawtransaction', signed.hex);
  }
  const parent = spend(fundingId, vout, 0.999998);
  const child = spend(parent, 0, 0.999948);
  const coreTemplate = rpc('getblocktemplate', '{"rules":["segwit"]}').transactions;
  assert.deepEqual(coreTemplate.map(tx => tx.txid), [parent, child]);
  const template = {
    weight_limit: coreTemplate.reduce((weight, tx) => weight + tx.weight, 0),
    candidates: coreTemplate.map(tx => ({
      txid: tx.txid, fee: tx.fee, weight: tx.weight,
      parents: tx.depends.map(index => coreTemplate[index - 1].txid),
    })).reverse(),
  };
  const response = await fetch(baseUrl + '/api/inspect', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ template }) });
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), {
    transactions: [parent, child], fee: '5200', weight: template.weight_limit,
  });
  console.log('CPFP package order, fee, and weight match Bitcoin Core');
} finally {
  try { if (ready) rpc('stop'); else node.kill(); } catch { node.kill(); }
  if (await Promise.race([exited.then(() => false), setTimeout(5000, true, { ref: false })])) {
    node.kill();
    await exited;
  }
  const parent = realpathSync(tmpdir()).toLowerCase();
  const root = realpathSync(datadir).toLowerCase();
  if (!root.startsWith(join(parent, 'sighashlab-regtest-'))) throw new Error('Unexpected temporary directory');
  rmSync(datadir, { recursive: true, force: true, maxRetries: 3 });
}
