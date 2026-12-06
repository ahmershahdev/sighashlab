const labels = {
  version: 'Version', witness_marker: 'Witness marker', witness_flag: 'Witness flag',
  input_count: 'Input count', previous_txid: 'Previous transaction ID', previous_vout: 'Previous output index',
  script_sig_length: 'scriptSig length', script_sig: 'scriptSig', sequence: 'Sequence',
  output_count: 'Output count', output_value: 'Value', script_pubkey_length: 'scriptPubKey length',
  script_pubkey: 'scriptPubKey', witness_count: 'Witness item count', witness_item_length: 'Witness item length',
  witness_item: 'Witness item', lock_time: 'Lock time',
};

type WireField = {
  kind: keyof typeof labels;
  start: number;
  end: number;
  index: number | null;
  item: number | null;
  committed: boolean | null;
};
export type WireLayout = { fields: WireField[]; truncated: boolean };

function label(field: WireField) {
  if (field.index === null) return labels[field.kind];
  const output = field.kind === 'output_value' || field.kind.startsWith('script_pubkey');
  const name = (output ? 'Output ' : 'Input ') + field.index + ' / ' + labels[field.kind];
  return field.item === null ? name : name + ' ' + field.item;
}

const pageSize = 24;

export function ByteMap({ layout, rawHex, selected, setSelected }: {
  layout: WireLayout;
  rawHex: string;
  selected: number;
  setSelected: (index: number) => void;
}) {
  const page = Math.floor(selected / pageSize);
  const first = page * pageSize;
  const field = layout.fields[selected] ?? layout.fields[0];
  if (!field) return null;
  const size = rawHex.length / 2;
  const start = Math.max(0, field.start - 8);
  const end = Math.min(size, field.end + 8, start + 72);
  const status = field.committed === null ? null : field.committed ? 'Committed' : 'Excluded';

  return <section className="wire-map" aria-labelledby="wire-map-title">
    <h3 id="wire-map-title">Transaction bytes</h3>
    <p className="wire-help">Choose a field to highlight its zero-based byte range. The end offset is exclusive.</p>
    <div className="wire-preview" aria-live="polite">
      <strong>{label(field)}</strong>
      <span>Bytes [{field.start}, {field.end}){status && ' / ' + status}</span>
      {field.start === field.end && <span>Empty field</span>}
      <code className="wire-bytes">
        {start > 0 && <span aria-hidden="true">…</span>}
        {Array.from({ length: end - start }, (_, index) => {
          const offset = start + index;
          return <span key={offset} data-highlighted={offset >= field.start && offset < field.end}>{rawHex.slice(offset * 2, offset * 2 + 2)}</span>;
        })}
        {end < size && <span aria-hidden="true">…</span>}
      </code>
    </div>
    {status && <p className="wire-help">Commitments include fields covered through subhashes. Supplied scriptCode, spent outputs and an annex are separate from the raw fields shown here.</p>}
    <div className="wire-fields" aria-label="Wire fields">
      {layout.fields.slice(first, first + pageSize).map((entry, i) => {
        const name = label(entry);
        return <button key={first + i} type="button" aria-label={name} aria-pressed={selected === first + i}
          data-committed={entry.committed ?? undefined} onClick={() => setSelected(first + i)}>
          <span>{name}</span>
          <span className="wire-field-range">{entry.start}–{entry.end}</span>
          {entry.committed !== null && <span className="wire-status">{entry.committed ? 'Committed' : 'Excluded'}</span>}
        </button>;
      })}
    </div>
    {layout.fields.length > pageSize && <div className="wire-pagination">
      <button className="quiet" type="button" disabled={page === 0} onClick={() => setSelected(first - pageSize)}>Previous fields</button>
      <span>{first + 1}–{Math.min(first + pageSize, layout.fields.length)} of {layout.fields.length}</span>
      <button className="quiet" type="button" disabled={first + pageSize >= layout.fields.length} onClick={() => setSelected(first + pageSize)}>Next fields</button>
    </div>}
    {layout.truncated && <p className="wire-help">The byte map shows the first 4,096 fields. The transaction was decoded in full.</p>}
  </section>;
}
