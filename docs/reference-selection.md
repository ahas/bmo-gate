# Reference selection

What a chat turn is given to read beside the conversation, and how the agent reads the rest of its brain. The
pieces themselves live in the brain, and the system documents among them are the ones the deployment ships.

- **No model chooses a turn's reference.** `POST /reference/selected` carries what attaches by a fact of the row
  alone, and asks no gate.
- **The agent chooses what it reads** from the brain's index, which a turn names as each group's count of unread
  entries, through the index, piece and search routes and the tools that call them (「The index an agent reads」).

## Whose reference it is

Every supervisor is filed under an account or under an organisation unit, each with a brain of its own, and a
supervisor's reference shows another supervisor's memories and people only where the two are paired to share
memory (「What a partner shares」), and never its rooms.

- **A reference is one supervisor's, read from its own brain** and, beside it, from the org brains of the units it
  stands under and from the platform's base (「What an organisation hands its members」), and what its partners'
  brains share (「What a partner shares」); no other brain is read. The supervisor is
  the agent the caller
  names: the situation's agent on a chat turn, the envelope's `agent` on a turn with no situation, and `agent` on
  the index, a piece and a search. A turn with no situation is a supervisor's instruction outside any room, a
  job's first prompt or its double's, and names the supervisor it is read for in `agent`; an envelope carrying both
  names one agent in each, and one naming two is refused.
- **Nothing is read for an agent nobody names.** A turn whose envelope names no agent, by its situation or its
  `agent`, and an index, a piece or a search asked with no `agent` are refused, and never answered from the chat
  agent's brain.
- **The supervisor's filing decides the brain.** The gate asks the agency whom the supervisor is filed under, its
  `ownerAccount` or its `ownerUnit` (`docs/boundary-api.md`, 「bmo-agency」), and reads one brain by the answer.
  A supervisor filed under an account reads the one brain filed under that account and its name (the brain's
  `docs/design.md`, 「Whose a brain is」): the account's key is the owning user's id. A supervisor filed under a
  unit is named to the brain by its own key alone, since the agency files a unit's supervisor's brain under an
  account it tells no one else: the one brain of that key answers, and a name standing on the brains of more than
  one account reads none of them, because the gate never picks one.
- **Nothing is read for a supervisor nobody stands under.** A supervisor the agency files under neither an account
  nor a unit, and a name the agency holds no supervisor of, are read from no brain: no brain is asked, no base and
  no org brain is read, a turn is handed nothing, and an index, a piece and a search naming one are refused
  404 `not-found`. Nothing stands in their place: not another account's brain of the same name, not the platform's
  base, not the chat agent's.
- **No brain, no memory index.** An agent the brain keeps no brain for is handed nothing from a brain on a turn,
  org brains among them, and its index answers no group at all; a piece of it is not found and a search finds
  nothing.
- **The room narrows, never widens.** A room picks among the supervisor's own rows, those about that room or about
  no room, and the people its own brain knows facts of; no room named brings in a row of another agent's brain that
  is about another room. So a supervisor reads its own rooms' memories and people alone. The org brains are read by the supervisor's subject
  (「What an organisation hands its members」), never by the room, and hold no memory about a person.
- **The system documents meant for every supervisor** are the shipped reference documents `docs/reference-index.md`
  lists, and no other. A note about the deployment's machines, its credentials or the owner's own work is never one
  of them: it is a memory of the owner's brain, and reaches the owner's supervisor alone. The `system-documents`
  group's lore is the supervisor's own brain's.

## What an organisation hands its members

An org brain holds what holds for everyone in one unit of an organisation, a company or a unit under it (the brain's
`docs/design.md`, 「Org brains」), and the base holds what holds for any agent anywhere (its 「The base」). A
supervisor's reference reads the base and the org brains of the units its subject stands in, so what the platform, a
company, a division or a team says reaches every member's agent and every unit's. A reading's **subject** is the
person of the account a supervisor is filed under, or the unit it is filed under.

```mermaid
flowchart TD
  S["the supervisor"] --> F["its filing"]
  F -->|"an account"| O["the person it serves"]
  F -->|"a unit"| U["the unit it stands under"]
  O --> P["that person's units: posts, then the company down to the home unit"]
  U --> Q["that unit: the company down to it"]
  P --> B["each unit's org brain"]
  Q --> B
  B --> T["what stands for the subject, by topic"]
  T --> H["the org sheet on a turn"]
  B --> I["the organisation group of the index"]
```

- **Whose organisation it is.** The subject is what the supervisor is filed under (「Whose reference it is」): the
  person of its `ownerAccount`, or the unit of its `ownerUnit`. Where the account service holds no such subject, or
  places the person in no unit, no org brain is read, and a deployment whose settings name no account service places
  no subject in a unit.
- **Which layers the subject reads is the delegation chain's**, judged by the platform mode (the brain's
  `docs/design.md`, 「The layers a reading takes」; `docs/boundary-api.md`, 「Configuration」). In standalone mode
  every layer is read and nothing is asked. In console mode the gate resolves `brain.organisation` and `brain.global`
  for the subject on the account service as it reads (`docs/boundary-api.md`, 「The account service」), and reads the
  org brains only where the first resolves to true and the base only where the second does; a kind or a subject the
  service does not hold, or a service unnamed, holding no credential or not answering, reads neither.
- **The base is the farthest unit.** It is the brain's org brain keyed `platform` and `platform`, read where the
  brain keeps one, named first, ahead of every unit of the subject's, so a unit's word on a topic stands in place of
  the base's and a topic the base locks stands over every unit's. Its name in a line and an entry is the policy's
  name for it. A memory of the base raised from the supervisor's own brain, its `sourceBrainId` label naming that
  brain, is left out wherever the base is read: the supervisor holds its source.
- **No layer, no organisation.** Where neither the base nor an org brain is read, the turn carries no org sheet and
  the `organisation` group stands empty.
- **The subject's units, the farthest first.** For a person the account service answers their home unit with the
  path from the company down to it, and the posts they hold in other units of the company, each with its own path
  (`docs/boundary-api.md`, 「The account service」); for a unit it answers the unit with the path from its company
  down to it, and a unit holds no posts. The units are named in the order the brain reads them by: first
  the units of the posts' paths that stand on no other path named, the posts in the order answered and each path
  from the top down, then the company and each unit under it down to the subject's own unit. So the home path wins a
  topic over a post, and a nearer unit over a farther one.
- **A unit's org brain** is the brain of the kind `org` filed under the company's number as its account and the
  unit's number as its agent, each written as its digits. A unit the brain keeps no org brain for is passed over.
- **What stands for the subject** is the brain's answer for those org brains in that order (the brain's
  `GET /org-topics`): for each topic, the memories of the one unit whose word on it holds, the farthest holding a
  locked one, else the nearest holding one. A proposal and an episode never stand, and an org memory with no topic
  stands for nobody: it is read through the index alone.
- **Read for the room's audience.** An org memory may be internal-only, kept from a room where someone outside the
  company sits (the brain's `docs/design.md`, 「Org brains」), so every org brain is read for one of two audiences:
  `external` where someone outside the company of the supervisor's subject sits in the room, `internal` where everyone
  there is of it. The caller names it, the receiver on a turn's envelope (`docs/api.md`, 「Reference」). An envelope
  naming none is read `external` where it carries a situation, a room's chat turn, and `internal` where it carries
  none, a turn read in no room. An index, a piece or a search naming none reads the room's audience as the receiver
  answers it for the supervisor, asked only where an org brain is read, and `external` where the receiver cannot say
  (`docs/boundary-api.md`, 「bmo-receiver」).
- **What `external` leaves out:** every org memory marked internal-only, and every one the brain does not mark
  either way. What stands for the subject is asked of the brain for that audience, which leaves them out once each
  topic's unit is decided, and the gate leaves out any it still answers; the `organisation` group, its pieces and a
  search over it leave them out too, so a piece of one is not found. `internal` leaves nothing out.
- **The org sheet** is one entry, under the path `organisation/sheet.md`, of the source `memory`: a head line saying
  what it is, then one line a standing memory, its number, its unit's name, its topic, a mark where it is locked,
  and its words. The lines go in the brain's order, the farthest unit first and the home unit last, each topic's
  memories by importance.
- **The org sheet is held to 2,000 characters.** The head line always stands. Where the lines do not all fit, they
  are kept one at a time while they fit, a locked one first, then the nearer unit's, then the more important, the
  brain's order breaking a tie; the lines kept stand in the brain's order. Nothing standing, or no line fitting,
  carries no org sheet. Like a person's sheet it is held to its own ceiling and is not counted in the turn's total.
- **The `organisation` group** of the index is every other live org memory of the subject's units: the brain's
  active rows of their org brains that are neither a proposal nor an episode, the unit's order and then the brain's,
  less those the org sheet carried and those of a topic another unit's word holds. An entry's slug is `org-<memory
  id>`, what it holds the unit's name and the first line of its words, when to read it the memory's recall
  condition, and its path `organisation/<unit>/<memory id>`, `organisation/platform/<memory id>` for the base's. A piece is the memory's words under the name of the unit
  it is from, so the agent tells which unit said what where two disagree.

## What a partner shares

Two supervisors paired on the agency read, of each other's brains, what the brain's shared reading answers (the
brain's `docs/design.md`, 「Shared reading」): nothing about another room. Nothing is merged or copied, and nothing
is written or counted in the partner's brain.

- **Whom it reads** is the agency's answer on every read, the `reads` of the supervisor's memory shares
  (`docs/boundary-api.md`, 「bmo-agency」), each partner's brain the one filed under its owner's account and its name.
  An agent keeping no brain of its own reads no partner.
- **On a turn,** for each speaker and each partner, one entry under
  `rooms/<room>/people/<user id>/shared/<partner>.md`: a head line saying whose memory it is, then what the partner
  knows of the person there, every name and the eight most important facts in the shape of a sheet, held to the
  ceiling of a speaker's own head. A partner that knows nothing of the person has none.
- **In the index,** the `shared` group: each partner's shared `knowledge`, `situation`, `check` and `state` memories
  in the room, each slug `shared-<memory id>`, path `shared/<partner>/<memory id>`, what it holds the partner's name
  and the first line of its words. Facts and tips stand in no index and reach the agent through recall.
- **A partner's memory of a room is read in that room alone.** A tool call naming another room than its turn's own,
  or any room on a turn in none, says so (`elsewhere`), and the `shared` group, its pieces and a search over it
  then read what partners share of no room.
- **A failure takes only the shared part:** an answer that does not come in two seconds, a refusal or a missing
  route hands nothing of that partner, and the agent's own reference stands whole.

## What a turn is given

- **The head of the standing sheet of everyone who spoke this turn,** what the brain knows of that person in
  this room as the brain renders it from their names and facts, every name first and then the most important
  facts, held to the sheet's ceiling, under the path `rooms/<room>/people/<user id>/sheet.md`, the turn's agent's
  own; a person the brain knows no name and no fact of in the room has none.
- **The room's due memories,** the errands whose event has come, the latest come first and at most three, as one
  entry under `memories/<room>`; a turn on which nothing is due carries no memories entry. The brain's standing rows
  are read as one listing of every standing type that records no use of the rows it answers, and only the rows the
  entry carries are recorded as handed out, behind the turn (the brain's `POST /brains/{brainId}/hits`). The
  listing is kept between turns while the gate follows the brain's events: any event of the brain lets it go, and
  a brain whose event stream is down is read again on every turn (the brain's `GET /events`).
- **The rows the turn's events wake,** by the event alone (the brain's `docs/memories.md`, 「A row with an
  event」).
- **The org sheet,** what the organisation of the supervisor's subject holds for it on every topic, read
  for the room's audience (「What an organisation hands its members」); a supervisor of no organisation has none.
- **The instructions its words match,** on a turn that names a room and carries `lines`: the gate asks the
  brain's recall for instructions alone (the brain's `docs/design.md`, 「Recall」) by the lines, the room and the
  speakers, recording nothing, and hands each row it picks as an entry of its own under `holders/<id>.md`: a row a
  holder left, a rule or a situation row. A recalled row a holder left brings its whole group (below); where the
  rows holders left cannot be read, the recalled ones are all that is known of a group. Those groups
  are taken first, then the rest, all under a ceiling of 12,000 characters; the names of what does not stand whole
  go under `holders/rest.md`, a rule left out is logged, and the rows carried are recorded as handed out. A rule an
  event of the turn already woke is not handed again.
- **What the services of the deployment left,** on a turn with no room or no lines, and on one whose recall fails or
  gives no answer in two seconds: every row a holder left standing in the turn's agent's own brain (the brain's
  `docs/design.md`, 「What a holder leaves」), as one sheet under `holders/sheet.md`: a head line naming it, then one
  line a row — its holder's key, the row's number and its words — the rows ordered by holder, then by the key the
  holder gave the row, then by its number. The same ceiling of 12,000 characters holds it. A service's usage skill is one of these rows:
  the line carried into the turn says when to reach for the whole of it, and the whole stands in the same brain under
  the same key, which the agent reads with its own memory tools. A session's launch, a turn with no room and no
  lines, leaves out of the sheet each row its holder declared on nodes and not tied to the node of every turn, since the recall
  of the session's prompts brings it (the brain's `docs/design.md`, 「Recall」); a tie a move gave leaves a row in the
  sheet. A group is left out only where each of its rows would be, and the closing line counts it. Where that node
  cannot be read no row is left out.
- **Rows that are read together.** One holder's rows where one row's key continues another's after a dot are one
  group, named by the topmost key, a row with no key alone under its number; a name two holders bear is written
  `holder:name`. A group stands whole or not at all. Where not every group fits, each holder's groups are counted
  from the shortest up, and all are given room in the order of what their holder's come to with them: first the
  shorter of the whole group and a line naming it, its holder and the situations its rows declare (else its first
  words), then the whole group where that still fits. A last line counts the groups not even named and those left to
  the recall, and points to the index's `service-instructions` group, which holds every one.
- **What its partners know of each speaker** (「What a partner shares」).
- **Nothing else.** No knowledge, no lore, no other person's sheet and no undue memory attaches
  to a turn outside the instructions above: each stands in the index, for the agent to read where the turn needs it. What a room holds for its
  turns is the brain's, kept as the room's own rows and reached through that index.
- **Every turn is one designated agent's,** the agent its situation names, else its `agent`, and everything is
  read from that agent's own brain, the org brains of the subject it stands under and what its partners share (「Whose
  reference it is」). An agent
  keeping no brain is given no sheet and no memory, never the chat agent's.
- **The sheet's head is every name line first, then the eight most important fact lines,** the policy's count,
  as the brain renders the person's subject with the room's subject as its room (the brain's `docs/design.md`,
  「A person is a subject」). The name lines are what the person is called, one line a live name, those about this
  room ahead of those about no room; the policy's count cuts the fact lines alone, so a head never leaves out a
  name. The fact lines are the person's facts about no room and their facts about this room, one line a fact, the
  most important first. The head is held to 14,000 characters by its lines from the top. The brain keeps no sheet
  as a row, and no memory of type `sheet` is read. The rest of a speaker's facts reach the agent through its own
  reading of the index.
- **The memories go as one entry,** under `memories/<room>`: a head naming it and how many open rows the room
  holds, one line a row — its number, kind, when it was written and moved, whom it is for, the item it was left
  open by and its words — and a closing line saying how many more stand and how the agent lists them. The entry
  carries data alone: how it is read, how an item is checked off and how a state is moved stand in the room block
  the session already carries (the receiver's `docs/bmo-window.md`, 「What every turn carries」).
- **What a turn carries together is held to 30,000 characters,** the memories entry and the woken rows; the rows
  the events wake are held to 12,000 between them, and a row that does not fit is passed over and logged with its
  name and size. Over the total the largest piece goes first, the path breaking a tie. A sheet is held to its own
  ceiling and is not counted.
- **The reference block** stands before the message blocks as a `Reference for this message (N): ... END OF
  REFERENCE` block, the shape of the message blocks, so reference text never passes for something a person said
  (the receiver's `docs/bmo-window.md`).

## The index an agent reads

| Route | Query | Answer |
|---|---|---|
| `GET /reference/index` | `session?`, `room`, `agent`, `audience?`, `elsewhere?`, `group?` | `groups`, each `group`, `unread`, `hint` and `entries` (each `slug`, `holds`, `readWhen`, `path`) |
| `GET /reference/pieces/{slug}` | `room`, `group`, `session?`, `agent`, `audience?`, `elsewhere?` | `slug`, `group`, `path`, `text` |
| `GET /reference/search` | `q`, `room`, `limit?`, `agent`, `audience?`, `elsewhere?` | `entries`, each `slug`, `group`, `holds`, `readWhen` |

- **Eight groups, in this order:** `system-documents` (the lore of the agent's brain, in a room that reads it; the
  brain holds no row of a shipped reference document, so no index lists one), `situation-rules` (every rule the
  room's turns are read under that waits on a condition: the room's own rows and the global ones that reach it,
  each standing for its condition and what to do when it holds), `knowledge`, `people` (everyone
  the brain knows facts of in the room), `room-memories` (the room's standing memories), `organisation` (the org memories of the agent's subject beyond its org
  sheet, read for the room's audience, 「What an organisation hands its members」), `shared` (「What a partner
  shares」) and `service-instructions` (every group of rows a holder left, 「What a turn is given」, each read
  whole). Every other group is the named
  agent's own brain's (「Whose reference it is」), and the audience changes nothing of it; an agent keeping no brain is
  answered no group at all.
- **One group** is answered alone where `group` names it, and only that one is read. The route answers every entry
  whole; `gate/reference_index` cuts its answer to a size read in one call (`docs/api.md`, 「The tools a tool host
  places」).
- **An entry** is the row's `slug`, what it `holds`, when to read it, `readWhen`, and its `path`, the path a piece
  read of it is recorded under among the session's loads, which is how a caller names what a session read. A knowledge piece's or a
  document's title is split where it says when it is needed — at "; needed", "; consulted" and their kin up to the
  "when" that follows — what stands before being `holds` and the rest `readWhen`; a title that says no such thing
  is all `holds`, with `readWhen` null. A situation rule holds its action and is read when its condition holds; a
  memory holds its words and is read when its condition holds; a person holds their name, and is read when they
  speak or are spoken of; an org memory holds its unit's name and its words, and is read when its recall condition
  holds.
- **`unread`** counts a group's entries whose path the session's loads do not hold (the agency's
  `GET /session-loads/{sessionId}`); with no session named, every entry is unread. **`hint`** is one sentence saying how many of the group's entries changed in
  the last three days, and null where none did.
- **A piece** is read by its slug within its group: its path and its whole text, a person as their sheet held to
  its ceiling, a memory and a situation rule as the row carries them, an org memory as its words under its unit's
  name. Where `session` is given, the piece is
  recorded among the session's loads at its version (the agency's `PUT /session-loads/{sessionId}`), so the next
  index counts it read. A slug the group does not hold is 404 `not-found`.
- **A search** matches the words of `q` against every group's entries, their slugs, what they hold and when they
  are read, with no model; the entries holding the most of the words come first, at most `limit`, 8 where absent
  and never more than 24.
- **The tools.** `gate/reference_index`, `gate/reference_piece` and `gate/reference_search` call the three routes
  for an agent, under the one capability `gate.reference` (`docs/api.md`, 「The tools a tool host places」).

## Loaded once per session

### One full load per version

- **Every document the reference attaches goes to a chat session in full once per version**, and as a
  one-line mark on every later turn of that session that attaches the same version: the memories entry, the
  standing sheets, the org sheet and the woken rows.
- **Why:** a chat session is a continuing conversation, so a document loaded once stays in that session's
  context and is read on later turns too. Sending the same text again buys nothing but its size.
- **What a version is:** the attached text itself. One changed character is a new version, and a new version
  goes in full again. An index filtered for one room is a different version from the same file filtered for
  another.

### What stands on every turn

- **Only the body is replaced by the mark.** What says where a reference came from stands on every turn,
  whether the document went in full or as a mark:
  - the chat id and the room's title, which every turn prompt carries in its own head;
  - the document's path, on the line that heads it in the reference block. A person-book document's path
    holds the user id whose document it is.
- **The mark is that heading line with `(already loaded)` after the path**, and nothing else: the chat and
  the path it would repeat already stand on the page.
- **How the session reads a mark:** from the version already in its own context.
- **What a mark means is said once, in the chat agent's system prompt** (the agency's `prompts/agents/chat/manual.md`,
  where the reference block is described), together with the rule that the reference outranks the
  session's own memory. The turn's reference block carries neither sentence.
- **The total counts the full text,** measured before it is known which entries will go as marks.

### The record

- **What was loaded is recorded per session in the brain** (its `/sessions/loads`), one line per session,
  document path and version.
- **When:** after the session answered the request that carried the full text, under the name of the session
  that answered. A mark points at a text the continued session holds, so a session answering under a new name
  is recorded with only what went out in full.
- **Failures record nothing,** so the next turn sends the same version in full again.
- **Survives restarts:** the record is the brain's.

### Full or mark is decided late

- **At prompt-building time** it is not known whether the session will simply continue: just before the
  request it may be summarised and handed over, or the road may change.
- **So each document goes into the prompt wrapped**, and the comparison with the record happens at the last
  point, where it is settled which session the request continues.
- **No session to continue:** a request with none, and every request on a sessionless road, carries every
  document in full and records nothing.

### When the record empties

- **New sessions:** a newly opened session, a session summarised and handed over, and one opened anew because
  the road or model changed have no record under their names, so they load everything from the start.
- **Folding:** a fold keeps the session's name and loses the detail, so its record is deleted the moment it
  is folded.
- **Room switches:** restating the room's context on a switch empties nothing.
- **The room's context shares the record.** Each room's context block stands in it under a path of its
  own, `room-context/<chatId>`, versioned by the block's fingerprint, so a room returned to later in the
  session is restated by a one-line mark rather than in full (the receiver's `docs/unified-bmo.md`, 「The system prompt
  and the room switch」). A fold empties it with the rest.
- **A changed document:** the moment a reload notice is queued for a document the reference attaches, every
  session's record of that path is deleted, so no session is left marked as holding a version of it. The
  next turn that attaches it sends the current version in full.

### Rooms sharing one session

- **Only the room's own entries stand on its turn,** full or mark, so a room-only document never stands on
  another room's turn in either form.
- **The record holds whole paths,** so one room's document can never be read as another's.
- **A person's sheet is not shared:** it is read per room, under the room's path.

### Notices carry only the path

- **A notice about a changed document the reference attaches names it and carries no text**: what the session
  remembers of it is stale, and the current version comes in full with the next turn that attaches it. So
  the new version is neither loaded twice, by the notice and by the reference, nor missed.
- **Which documents those are**, read off the path:
  - in the brain: a knowledge chunk and the knowledge index, and everything under a room's `situations/` and
    `people/`, a person's sheet in the room among them. A lore piece is the brain's too,
    under its memory's path, and a changed piece is a new memory under a path of its own;
  - shipped: the system reference index. A system document itself is announced to no session at all, so it
    needs no rule here.
- **Every other document's notice** carries its current text.

### What the log and the console show

- **The selection line names what was put forward** — `reference: chat <id> selected …` — before the session
  is settled.
- **The timing line says how long each read took** — `reference: chat <id>: the supervisor's filing … ms, then its
  events, memories, people, organisation and holders …` — so a turn the gate held names the read that held it.
- **The send line says which went in full and which as a mark**, once the request is opened for its session:
  `reference: chat <id> in full: …; already loaded: …`.
- **The turn's own log writes each reference document as a context line in the state it went in**:
  `attached` where the full text went, `held` where the mark did. The room's context carries `held` where
  its mark went and nothing where it went in full; the stretches of the room's record read back carry
  neither.
- **A document that went as a mark is not counted as attached.** The console's documents-read count leaves it out,
  and the list under it marks each document with which of the two it was (the web unit's `docs/web.md`).
