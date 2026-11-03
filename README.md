# Deck

Deck is a lightweight, cross-platform terminal presentation editor for creating, editing, and presenting slides. The document model is independent of the terminal. Ratatui and Crossterm draw the interface and handle keyboard, mouse, and resize events. Images use [ratatui-image](https://github.com/ratatui/ratatui-image), which picks Kitty, iTerm2, or Sixel when the terminal supports them and otherwise draws Unicode half-blocks. Audio and video are linked, not played or copied into the deck.

Import services are separate from the editor. Built-in services read `.pptx`, `.ics` / `.ical`, and Markdown outlines. `DECK_SERVICES` can point at a JSON file of extra programs. Deck does not open network connections itself.

## Build and run

Install a recent stable Rust toolchain (1.88 or newer).

```bash
cargo run
cargo run -- talk.deck
cargo run -- slides.pptx
cargo run -- meetings.ics
cargo run -- outline.md
cargo run -- --list-services
```

```powershell
cargo run
cargo run -- talk.deck
cargo run -- --list-services
```

Headless export, from a `.deck`, `.pptx`, `.ics`, or `.md` file:

```bash
cargo run -- talk.deck --export-pdf talk.pdf
cargo run -- talk.deck --export-png-dir slides
cargo run -- talk.deck --export-svg-dir slides
cargo run -- talk.deck --export-pptx talk.pptx
cargo run -- talk.deck --export-ics talk.ics
```

## Controls

The mouse selects thumbnails, toolbar buttons, and property rows. Drag an element to move it. Drag an edge or corner to resize it. Double-click text to edit it; a bar marks the cursor. A thumbnail drag reorders slides. `c` turns on crop mode: dragging an image changes its crop instead of its frame. The canvas is redrawn when input or autosave changes something.

| Key | Action |
| --- | --- |
| `t` / `s` / `i` / `u` / `c` | Add text, a shape, an image path, or a media path, or toggle crop mode |
| Arrows | Move the selection, or change slides when nothing is selected |
| Ctrl+arrows | Resize the selection |
| Enter | Edit the selected text |
| Esc | Leave text edit, a prompt, help, or the slideshow |
| Ctrl+S / Ctrl+O / Ctrl+E | Save, open, or export |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Ctrl+N / Ctrl+D | New slide / duplicate slide |
| `d` | Duplicate the selected element |
| Delete | Delete the selection, or the slide when nothing is selected |
| `l` / `m` | Next layout / next theme |
| F5 or `p` | Start the slideshow |
| `?` | Help |
| `q` | Quit, writing an autosave when the deck is dirty |

In a slideshow, arrows, space, and clicks move between slides. The click target is the right half for next and the left half for previous. Esc returns to the editor.

Export paths use the extension: `.pdf`, `.pptx`, `.ics`, `.png` (current slide), `.svg` (writes SVG files next to that path). A path without an extension is a directory of PNG slides. An `.ics` export keeps a slide's stored start, end, and location when the slide came from a calendar. Other slides become all-day events, one day apart from the export date.

## Themes

`m` cycles the built-in themes: Industrial Forge, Paper, Night, and Slate. Extra themes are JSON files in `DECK_THEMES`, or in `~/.deck/themes` when that directory exists. Each file has `id`, `name`, and `#RRGGBB` colors for `background`, `title`, `body`, `accent`, and `shape`. Ids that match a built-in theme are rejected. A deck that uses a custom theme stores that theme in `manifest.json`, so the file still opens on another machine.

## Calendars and external services

Opening `.ics` or `.ical` builds one slide per event. Opening `.md` builds one slide per heading. `cargo run -- --list-services` prints the active importers.

`DECK_SERVICES` is a path to a JSON array. Each entry has `id`, `name`, `extensions`, `program`, and optional `args`. Deck runs `program` with those args and the file path, with no shell, and reads a JSON document from stdout:

```json
{"title":"Imported","slides":[{"title":"Standup","body":"Monday","start":"20261102T150000Z","location":"Room 4"}]}
```

Stdout is limited to 1 MB. A failing program's stderr is shown as the error. Built-in extensions win when a configured service uses the same one.

## File formats

`.deck` is a zip package, format version 1. `manifest.json` stores the title, theme, optional embedded custom theme, slides, element frames, text styles, shape fills, image crops, linked media paths, and calendar fields. Image bytes live under `assets/`. PNG, JPEG, GIF, WebP, and SVG can be inserted. Audio, video, and other media files are stored as paths only; the terminal does not play them, and export turns them into a label plus that path. GIF animation is not played; the first frame is used. SVG is rasterized for the canvas, PNG export, and PDF.

Saving a deck with unsaved edits also writes `name.deck.autosave` beside it. An untitled deck uses `deck-recovery.deck` in the system temp directory. Opening a project loads the autosave when it is newer than the project file.

PDF pages are rasterized slides. SVG export is vector text and shapes, with images embedded as PNG. PowerPoint export and import use the `pptx` crate. Exported files include text boxes, rectangles, ellipses, triangles, pictures, and a full-slide background shape. Import reads those same kinds of shapes. Charts, tables, animations, SmartArt, notes, transitions, and master placeholders are not preserved. Picture crops are baked into the exported PNG rather than stored as PowerPoint crop metadata.

`DECK_FONT` can point at a `.ttf` or `.ttc` file used when rasterizing text. Otherwise Deck loads a common system font path such as Arial, Helvetica, or DejaVu Sans. It does not use fontconfig. If no font file is found, PNG and PDF text can be missing while the SVG still contains the text.

## Terminal compatibility

Color depth follows `COLORTERM` and `TERM`. Truecolor is used when the terminal reports it; otherwise Crossterm quantizes the Industrial Forge palette. Mouse capture is requested and reported in the status line when it is unavailable. Graphics protocol detection queries the terminal after the alternate screen is enabled. Terminals that do not answer fall back to half-blocks. A TUI cannot force every emulator to show images, capture the mouse, or use the same fullscreen behavior.

The editor needs a terminal. Export flags work without one. Graphics detection reads the terminal for up to about two seconds at startup, so a keypress during that probe can be missed.

## Libraries

The interface is Ratatui and Crossterm. Image decoding uses the `image` crate. SVG rasterizing uses resvg. PDF writing uses printpdf. PowerPoint packages use `pptx`. DeckCraft and 900Slides are full desktop editors and are not linked in; Presenterm informed the separate slideshow mode, not the file format.
