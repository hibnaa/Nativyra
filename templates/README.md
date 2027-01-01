# Templates

Each folder is a complete program. Copy one to begin your own:

```
python tools/new_app.py data-grid ../my-app
```

| Template | Shows |
| --- | --- |
| `minimal` | One window, one button |
| `desktop` | Menu, form, unsaved changes, theme of the system |
| `multi-window` | Windows that share state |
| `data-grid` | Table with sorting, selection, editing, copying |
| `big-data` | Ten million lines without a control for each |
| `themed` | Own colors in a file that is reloaded while you edit it |
| `custom-widget` | A control that draws itself, with keyboard and accessibility |
| `chat` | Conversation of any length with Markdown that arrives bit by bit |
| `background` | Long work with progress and a way to stop |

`cargo run` starts one, `cargo run --features inspector` adds the inspector
that opens with Ctrl+Shift+I.
