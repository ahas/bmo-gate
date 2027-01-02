# gate/reference_index, gate/reference_piece, gate/reference_search

The brain's index: what the brain holds for the room beyond what your turn carried. Each call reads your own brain
for the turn's room and session, for `organisation` the org brains of the units of the person you serve, and for
`shared` what the agents you share memory with hand you: take those as your own, and never confirm or change them.
`service-instructions` holds what the services of the deployment left in your brain, an entry a group of rows that
are read together: read one your turn named without carrying it whole, before you act in its situation.
Do not state anything as fact from an entry you have not read. Pass `room` only to read another room; default:
the turn's room. In another room, `shared` holds only what your partners hold about no room.

## gate/reference_index

Arguments: `group` (the one group to list), `from` (how many of its entries to skip; only beside `group`), `room`.

Answer: `groups`, in order `system-documents`, `situation-rules`, `knowledge`, `people`, `room-memories`,
`organisation`, `shared`, `service-instructions`, or the one `group` named; each has `group`, `unread` (entries this
session has not read), `hint` (what changed in the last three days, or null), `total` (entries it holds), `more` and
`entries`, each `slug`, `holds`, `readWhen` (or null) and `path`.

One answer holds at most 28,000 characters as `bmo use` prints it. `more` is null where nothing is left, else `left` (how many entries
follow) and `readOn`, the arguments of the call that lists them. Without `group` every group stands and long ones are
cut short. A `holds` or `readWhen` ending in `…` is cut: read the piece for the whole.

```
bmo use gate/reference_index --json '{}'
bmo use gate/reference_index --json '{"group": "service-instructions"}'
bmo use gate/reference_index --json '{"group": "room-memories", "from": 40}'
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
| `` `from` counts the entries of one group ... `` | Pass the `group` too, or drop `from`. |
| `The record names no agent in BMO_RUN_AGENT, ...` | The call was made outside an agent's send; the index cannot be read here. Answer without it and say so; do not retry. |
| `The gate refused the call with 400 bad-request` | Use a `group` from the list, a non-empty `query`, `limit` 1 to 24. |
| `The gate refused the call with 404 not-found` | The slug is not in that group; read the index again. |
| `The gate refused the call with 502 upstream-failed` / `ERROR: ...` | The brain or gate cannot be reached; answer without it and say so. |
