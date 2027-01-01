# Your words

Names and terms that the model gets wrong go in `~/.config/ditando/words.json`, or on the **Words** page of the window:

```json
[{ "word": "Nasdaq" }, { "word": "Fair Value Gap", "heard": ["fair velho garp"] }]
```

What sounds almost the same as `word` is fixed on its own; `heard` is for what is too far off. This works with any
model, and also on the live text.
