# gate/reference_index, gate/reference_piece, gate/reference_search

The brain's index: what the brain holds for the room beyond what your turn carried. Each call reads your own brain
for the turn's room and session, for `organisation` the org brains of the units of the person you serve, and for
`shared` what the agents you share memory with hand you: take those as your own, and never confirm or change them.
`service-instructions` holds what the services of the deployment left in your brain, an entry a group of rows that
are read together: read one your turn named without carrying it whole, before you act in its situation.
Do not state anything as fact from an entry you have not read. Pass `room` only to read another room; default:
the turn's room. In another room, `shared` holds only what your partners hold about no room.

## gate/reference_index

Arguments: `room`.

Answer: `groups`, in order `system-documents`, `situation-rules`, `knowledge`, `people`, `room-memories`,
`organisation`, `shared`, `service-instructions`; each has `group`, `unread` (entries this session has not read), `hint` (what changed in the last
three days, or null) and `entries`, each `slug`, `holds`, `readWhen` (or null) and `path`.

```
bmo use gate/reference_index --json '{}'
```

## gate/reference_piece

Arguments: `slug` and `group` (both required, as the index gives them), `room`. The piece is recorded as read in
this session, so the next index counts it read.

Answer: `slug`, `group`, `path`, `text` (the piece whole).

```
bmo use gate/reference_piece --json '{"slug": "<slug>", "group": "knowledge"}'
```

## gate/reference_search

Arguments: `query` (required), `room`, `limit` (1 to 24; default: 8). Matches words, with no model: pass the words
the entry would hold.

Answer: `entries`, closest first, each `slug`, `group`, `holds`, `readWhen` (or null).

```
bmo use gate/reference_search --json '{"query": "release checklist", "limit": 5}'
```

## Refusals

An answer with `isError: true` is a refusal; its text says why.

| Refusal | What to do |
|---|---|
| `The arguments do not read` | Fix the arguments to the schema. |
| `The call names no room ...` | Pass `room`. |
| `The record names no agent in BMO_RUN_AGENT, ...` | The call was made outside an agent's send; the index cannot be read here. Answer without it and say so; do not retry. |
| `The gate refused the call with 400 bad-request` | Use a `group` from the list, a non-empty `query`, `limit` 1 to 24. |
| `The gate refused the call with 404 not-found` | The slug is not in that group; read the index again. |
| `The gate refused the call with 502 upstream-failed` / `ERROR: ...` | The brain or gate cannot be reached; answer without it and say so. |
