import { useEffect, useState, type FormEvent, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { signedExample } from './signedExample';
import { ByteMap, type WireLayout } from './ByteMap';
import './style.css';

const transactionExample = '01000000011111111111111111111111111111111111111111111111111111111111111111020000000151ffffffff0150c3000000000000015100000000';
const blockExample = '01000000' + '00'.repeat(32) + '3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a' + '29ab5f49ffff001d1dac2b7c01' +
  '0100000001' + '00'.repeat(32) + 'ffffffff4d04ffff001d0104455468652054696d65732030332f4a616e2f32303039204368616e63656c6c6f72206f6e206272696e6b206f66207365636f6e64206261696c6f757420666f722062616e6b73ffffffff0100f2052a01000000434104678afdb0fe5548271967f1a67130b7105cd6a828e03909a67962e0ea1f61deb649f6bc3f4cef38c4f35504e51ec112de5c384df7ba0b8d578a4c702b6bf11d5fac00000000';
const templateExample = JSON.stringify([
  { txid: '01'.repeat(32), fee: 100, weight: 400, parents: [] },
  { txid: '02'.repeat(32), fee: 2100, weight: 400, parents: ['01'.repeat(32)] },
  { txid: '03'.repeat(32), fee: 900, weight: 400, parents: [] },
], null, 2);

const themes = {
  brass: { name: 'Graphite & Brass', color: '#121110' },
  silver: { name: 'Midnight Silver', color: '#10141d' },
  ivory: { name: 'Ivory & Gold', color: '#f6f0e5' },
} as const;

type Theme = keyof typeof themes;

function savedTheme(): Theme {
  try {
    const value = localStorage.getItem('sighashlab-theme');
    if (value && Object.hasOwn(themes, value)) return value as Theme;
  } catch {
    return 'brass';
  }
  return 'brass';
}

type Mode = 'transaction' | 'block' | 'template';
type Operation = 'decode' | 'digest' | 'verify';
type Input = { txid: string; vout: number; sequence: number; script: string; witness: string[] };
type Output = { value: string; script: string };
type Transaction = { version: number; lockTime: number; size: number; hasWitness: boolean; inputs: Input[]; outputs: Output[]; digest: string | null; verified: number | null; rawHex: string; layout: WireLayout | null; explanation: { preimage: string | null; hashFunction: string } | null };
type Block = { version: number; previousBlock: string; merkleRoot: string; time: number; bits: number; nonce: number; transactions: number };
type Template = { transactions: string[]; fee: string; weight: number };
type Result = { mode: 'transaction'; data: Transaction } | { mode: 'block'; data: Block } | { mode: 'template'; data: Template };

const tools: { id: Mode; title: string; subtitle: string }[] = [
  { id: 'transaction', title: 'Transactions', subtitle: 'Decode fields, calculate signature hashes and verify spends.' },
  { id: 'block', title: 'Blocks', subtitle: 'Read a block header and count its decoded transactions.' },
  { id: 'template', title: 'Block templates', subtitle: 'Select candidates by ancestor feerate within a weight budget.' },
];

function Field({ label, children }: { label: string; children: ReactNode }) {
  return <div className="field"><dt>{label}</dt><dd>{children}</dd></div>;
}

function CopyValue({ value, copyLabel = 'Copy value' }: { value: string; copyLabel?: string }) {
  const [message, setMessage] = useState('');
  return <div className="copy-value"><span>{value.length > 1536 ? value.slice(0, 1536) + '…' : value}</span>
    <button type="button" className="quiet" aria-label={copyLabel} onClick={async () => {
      try { await navigator.clipboard.writeText(value); setMessage('Copied'); }
      catch { setMessage('Select the value to copy it.'); }
    }}>Copy</button>
    <span role="status" className="copy-status">{message}</span>
  </div>;
}

function Amount({ value }: { value: string }) {
  return <>{BigInt(value).toLocaleString('en-US')} <span className="unit">sat</span></>;
}

function outputs(text: string) {
  const rows = text.trim().split(/\r?\n/).filter(line => line.trim());
  if (!rows.length) throw new Error('Enter the spent outputs in input order.');
  return rows.map(line => {
    const [value, script = '', extra] = line.trim().split(/\s+/);
    if (extra || !/^\d+$/.test(value) || !/^(?:[0-9a-f]{2})*$/i.test(script)) {
      throw new Error('Enter one spent output per line, with satoshis followed by scriptPubKey hex.');
    }
    return { value, script };
  });
}

function integer(text: string, name: string, maximum: number) {
  const value = Number(text);
  if (!/^(?:\d+|0x[0-9a-f]+)$/i.test(text) || !Number.isSafeInteger(value) || value > maximum) {
    throw new Error(name + ' must be an integer from 0 to ' + maximum + '.');
  }
  return value;
}

function Results({ result, selectedField, setSelectedField }: {
  result: Result;
  selectedField: number;
  setSelectedField: (index: number) => void;
}) {
  if (result.mode === 'block') {
    const block = result.data;
    return <dl className="facts">
      <Field label="Transactions">{block.transactions}</Field><Field label="Version">{block.version}</Field>
      <Field label="Timestamp (UTC)">{new Date(block.time * 1000).toISOString()}</Field>
      <Field label="Difficulty bits">0x{block.bits.toString(16).padStart(8, '0')}</Field>
      <Field label="Nonce">{block.nonce}</Field>
      <Field label="Previous block">{block.previousBlock}</Field><Field label="Merkle root">{block.merkleRoot}</Field>
    </dl>;
  }
  if (result.mode === 'template') {
    const template = result.data;
    return <>
      <dl className="facts"><Field label="Selected">{template.transactions.length}</Field><Field label="Total fee"><Amount value={template.fee} /></Field><Field label="Weight">{template.weight.toLocaleString('en-US')} WU</Field></dl>
      {template.transactions.length ? <><h3>Block order</h3><ol className="tx-order">{template.transactions.map(txid => <li key={txid}>{txid}</li>)}</ol></> : <p>No candidate packages fit the weight limit.</p>}
    </>;
  }
  const tx = result.data;
  return <>
    <dl className="facts"><Field label="Encoding">{tx.hasWitness ? 'SegWit' : 'Legacy'}</Field><Field label="Version">{tx.version}</Field><Field label="Lock time">{tx.lockTime}</Field><Field label="Size">{tx.size} bytes</Field></dl>
    {tx.digest && <dl className="digest"><Field label="Signature hash"><CopyValue key={tx.digest} value={tx.digest} /></Field></dl>}
    {tx.explanation && <details className="preimage">
      <summary>Sighash preimage</summary>
      {tx.explanation.preimage === null ? <p>Legacy SINGLE with no matching output returns the historical constant digest. There is no preimage.</p> : <>
        <p>{tx.explanation.hashFunction === 'tagged_sha256'
          ? 'Tagged SHA-256 input, including the two TapSighash tag hashes and the epoch byte.'
          : 'Input bytes for the first of two SHA-256 rounds.'}</p>
        <CopyValue key={tx.explanation.preimage} value={tx.explanation.preimage} copyLabel="Copy preimage" />
      </>}
    </details>}
    {tx.layout && <ByteMap layout={tx.layout} rawHex={tx.rawHex} selected={selectedField} setSelected={setSelectedField} />}
    {tx.verified !== null && <p className="verified" role="status">{tx.verified} input{tx.verified === 1 ? '' : 's'} verified</p>}
    <div className="result-columns">
      <div><h3>Inputs <span>{tx.inputs.length}</span></h3>{tx.inputs.map((input, index) => <article key={index}>
        <h4>Input {index}</h4><dl><Field label="Previous transaction ID">{input.txid}</Field><Field label="Output index">{input.vout}</Field><Field label="Sequence">{input.sequence}</Field><Field label="scriptSig">{input.script || 'Empty'}</Field><Field label="Witness">{input.witness.length ? <ol>{input.witness.map((item, i) => <li key={i}>{item || 'Empty item'}</li>)}</ol> : 'Empty'}</Field></dl>
      </article>)}</div>
      <div><h3>Outputs <span>{tx.outputs.length}</span></h3>{tx.outputs.map((output, index) => <article key={index}>
        <h4>Output {index}</h4><dl><Field label="Value"><Amount value={output.value} /></Field><Field label="scriptPubKey">{output.script || 'Empty'}</Field></dl>
      </article>)}</div>
    </div>
  </>;
}

function App() {
  const [theme, setTheme] = useState(savedTheme);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', themes[theme].color);
    try {
      localStorage.setItem('sighashlab-theme', theme);
    } catch {}

  }, [theme]);

  const [mode, setMode] = useState<Mode>('transaction');
  const [operation, setOperation] = useState<Operation>('decode');
  const [kind, setKind] = useState('legacy');
  const [hashMode, setHashMode] = useState('0x01');
  const [selectedField, setSelectedField] = useState(0);
  const [prevouts, setPrevouts] = useState('');
  const [drafts, setDrafts] = useState({ transaction: '', block: '', template: '' });
  const [result, setResult] = useState<Result | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const tool = tools.find(tool => tool.id === mode)!;
  const examples = { transaction: transactionExample, block: blockExample, template: templateExample };
  const action = mode === 'block' ? 'Decode block' : mode === 'template' ? 'Build template' :
    { decode: 'Decode transaction', digest: 'Calculate digest', verify: 'Verify inputs' }[operation];

  function edit(value: string) {
    setDrafts(current => ({ ...current, [mode]: value }));
    setSelectedField(0);
    setResult(null);
    setError('');
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const get = (name: string) => String(form.get(name) ?? '').trim();
    setBusy(true);
    setError('');
    setResult(null);
    try {
      let body: Record<string, unknown>;
      if (mode === 'template') {
        let candidates: unknown;
        try { candidates = JSON.parse(drafts.template); } catch {throw new Error('Candidate data must be a valid JSON array.'); }
        if (!Array.isArray(candidates)) throw new Error('Candidate data must be a JSON array.');
        body = { template: { weight_limit: integer(get('weight'), 'Weight limit', 4_000_000), candidates } };
      } else {
        body = { hex: drafts[mode].replace(/\s/g, ''), block: mode === 'block', explain: mode === 'transaction' };
        if (mode === 'transaction' && operation === 'verify') body.verify = outputs(get('prevouts'));
        if (mode === 'transaction' && operation === 'digest') {
          const fields = { kind, index: integer(get('index'), 'Input index', 0xffffffff), hash_type: integer(get('hashMode') === 'custom' ? get('hashType') : get('hashMode'), 'Hash type', kind === 'taproot' ? 255 : 0xffffffff) };
          body.digest = kind === 'taproot' ? { ...fields, prevouts: outputs(get('prevouts')), annex: get('annex') || null } :
            { ...fields, script: get('script'), value: get('value') };
        }
      }
      const response = await fetch('/api/inspect', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error || 'SighashLab could not complete the request.');
      if (mode === 'transaction') setResult({ mode, data: { ...data, rawHex: body.hex } });
      else setResult({ mode, data });
    } catch (error) {
      setError(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  return <main>
    <header className="masthead">
      <div className="brand"><img className="mark" src="/favicon.svg" alt="" width="36" height="36" />SighashLab</div>
      <div className="header-controls">
        <span className="network">REGTEST / SIGNET</span>
        <label className="theme-picker"><span>Theme</span>
          <select value={theme} onChange={event => setTheme(event.target.value as Theme)}>
            {Object.entries(themes).map(([id, option]) => <option key={id} value={id}>{option.name}</option>)}
          </select>
        </label>
      </div>
    </header>
    <div className="hero"><h1>Bitcoin protocol <em>workbench.</em></h1><p>Inspect raw transactions and blocks, verify signatures, and explore how transactions make it into a block.</p></div>
    <nav className="tool-nav" aria-label="Workbench tools">{tools.map(item => <button disabled={busy} type="button" aria-pressed={mode === item.id} key={item.id} onClick={() => {
      if (item.id !== mode) { setMode(item.id); setResult(null); setError(''); }
    }}>{item.title}</button>)}</nav>
    <div className="workspace">
      <section className="panel" aria-labelledby="tool-title">
        <div className="panel-heading"><h2 id="tool-title">{tool.title}</h2><p>{tool.subtitle}</p></div>
        <form onSubmit={submit} onChange={() => { setResult(null); setError(''); }}>
          <fieldset disabled={busy} key={mode}>
            <div className="field-heading"><label htmlFor="raw">{mode === 'transaction' ? 'Raw transaction hex' : mode === 'block' ? 'Raw block hex' : 'Candidates JSON'}</label>
              <button className="quiet" type="button" onClick={() => {
                if (mode === 'transaction' && operation === 'verify') {
                  edit(signedExample.hex);
                  setPrevouts(signedExample.prevouts);
                } else {
                  edit(examples[mode]);
                }
              }}>Load example</button></div>
            <textarea id="raw" rows={mode === 'template' ? 9 : 5} value={drafts[mode]} spellCheck={false} required
              placeholder={mode === 'template' ? '[{ "txid": "...", "fee": 100, "weight": 400, "parents": [] }]' : 'Paste hexadecimal data'} onChange={event => edit(event.target.value)} />
            {mode === 'template' && <><p className="hint">Use transaction IDs, fees in satoshis, weights in WU, and IDs of unconfirmed parents.</p>
              <label>Weight limit (WU)<input name="weight" inputMode="numeric" defaultValue="800" required /></label></>}
            {mode === 'transaction' && <label>Operation<select value={operation} onChange={event => setOperation(event.target.value as Operation)}>
              <option value="decode">Decode fields</option><option value="digest">Calculate signature hash</option><option value="verify">Verify input signatures</option>
            </select></label>}
            {mode === 'transaction' && operation === 'digest' && <><div className="options">
              <label>Algorithm<select value={kind} onChange={event => { setKind(event.target.value); setHashMode(event.target.value === 'taproot' ? '0x00' : '0x01'); }}><option value="legacy">Legacy</option><option value="segwit">SegWit v0</option><option value="taproot">Taproot key path</option></select></label>
              <label>Input index<input name="index" inputMode="numeric" defaultValue="0" required /></label>
              <label>Sighash mode<select name="hashMode" value={hashMode} onChange={event => {
                const mode = event.target.value;
                setHashMode(mode);
                if (mode !== 'custom' && result?.mode === 'transaction' && result.data.digest) {
                  event.currentTarget.form?.requestSubmit();
                }
              }}>
                {kind === 'taproot' && <option value="0x00">DEFAULT</option>}
                <option value="0x01">ALL</option><option value="0x02">NONE</option><option value="0x03">SINGLE</option>
                <option value="0x81">ALL | ANYONECANPAY</option><option value="0x82">NONE | ANYONECANPAY</option><option value="0x83">SINGLE | ANYONECANPAY</option>
                <option value="custom">Custom</option>
              </select></label>
            </div>
              {hashMode === 'custom' && <label>Hash type<input name="hashType" placeholder="0x01" required /></label>}
              {kind === 'taproot' ? <label key="annex">Annex hex (optional)<input name="annex" spellCheck={false} /></label> :
                <label key="script">scriptCode hex<input name="script" spellCheck={false} /></label>}
              {kind === 'segwit' && <label>Spent output value (satoshis)<input name="value" inputMode="numeric" required /></label>}
            </>}
            {mode === 'transaction' && (operation === 'verify' || (operation === 'digest' && kind === 'taproot')) && <label>Spent outputs in input order
              <textarea name="prevouts" value={prevouts} onChange={event => setPrevouts(event.target.value)} rows={3} placeholder="50000 0014..." spellCheck={false} required />
              <span className="hint">One output per line. Enter satoshis, then scriptPubKey hex.</span>
            </label>}
            <button className="primary" type="submit">{busy ? 'Working…' : action} <span aria-hidden="true">↗</span></button>
          </fieldset>
        </form>
        {error && <p role="alert" className="error">{error}</p>}
      </section>
      <section className="panel results" aria-labelledby="results-title" aria-busy={busy}>
        <div className="panel-heading"><h2 id="results-title">Results</h2></div>
        {result ? <Results result={result} selectedField={selectedField} setSelectedField={setSelectedField} /> : <p className="empty" role="status">{busy ? 'Processing input…' : 'Results appear here after you run a tool.'}</p>}
      </section>
    </div>
  </main>;
}

createRoot(document.getElementById('root')!).render(<App />);
