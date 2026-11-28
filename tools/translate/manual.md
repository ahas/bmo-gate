# gate/translate

Translates texts into one language through the gate's translator.

## Arguments

- `language` (required): the language tag to translate into. The translator takes the languages the gate's policy
  names (as it ships: `en`, `ko`, `ja`, `zh-CN`).
- `texts` (required): one to sixteen texts. Put several texts for one language in one call.

## Answer

`readings`, one for each text in the order given:

- `text`: the text in the language asked for. A text already wholly in that language comes back as it was.
- `whole`: `false` where a part could not be rendered; that part is left in its original, and the next call asks
  the translator again.

A text translated before into the same language is answered from what was kept. Use the readings as they came
back; do not translate them again yourself.

## Examples

```
bmo use gate/translate --json '{"language": "ko", "texts": ["The build finished and the release is live."]}'
bmo use gate/translate --json '{"language": "en", "texts": ["<first text>", "<second text>"]}'
```

Answer: `{"readings": [{"text": "<first reading>", "whole": true}, {"text": "<second reading>", "whole": true}]}`

## Refusals

An answer with `isError: true` is a refusal; its text says why.

| Refusal | What to do |
|---|---|
| `The arguments do not read` | Pass `language` and one to sixteen `texts`. |
| `The gate refused the translation with 422 language-unknown` | Use a language tag the translator takes. |
| `The gate refused the translation with 400 too-many-originals` | Split into calls of at most sixteen texts. |
| `ERROR: ...`, or another gate refusal | The gate or translator cannot be reached; tell the reader the text could not be translated, and do not translate it yourself. |
