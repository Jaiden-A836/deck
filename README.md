# Deck

Deck is a terminal presentation editor for creating, editing, and presenting slideshows. The document model is independent of the terminal. Ratatui and Crossterm draw the interface and handle keyboard, mouse, and resize events. Images use [ratatui-image](https://github.com/ratatui/ratatui-image), which picks Kitty, iTerm2, or Sixel when the terminal supports them and otherwise draws Unicode half-blocks.

## Build and run

Install a recent stable Rust toolchain (1.88 or newer).

```bash
cargo run
cargo run -- talk.deck
cargo run -- slides.pptx
```

```powershell
cargo run
cargo run -- talk.deck
```

Headless export, from a `.deck` or `.pptx` file:

```bash
cargo run -- talk.deck --export-pdf talk.pdf
cargo run -- talk.deck --export-png-dir slides
cargo run -- talk.deck --export-svg-dir slides
cargo run -- talk.deck --export-pptx talk.pptx
```

## Controls

The mouse selects thumbnails, toolbar buttons, and property rows. Drag an element to move it. Drag an edge or corner to resize it. Double-click text to edit it; a bar marks the cursor. A thumbnail drag reorders slides. `c` turns on crop mode: dragging an image changes its crop instead of its frame. The canvas is redrawn when input or autosave changes something.

| Key | Action |
| --- | --- |
| `t` / `s` / `i` / `c` | Add text, a shape, or an image path, or toggle crop mode |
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

Export paths use the extension: `.pdf`, `.pptx`, `.png` (current slide), `.svg` (writes SVG files next to that path). A path without an extension is a directory of PNG slides.

## File formats

`.deck` is a zip package, format version 1. `manifest.json` stores the title, theme, slides, element frames, text styles, shape fills, and image crops. Image bytes live under `assets/`. PNG, JPEG, GIF, WebP, and SVG can be inserted. GIF animation is not played; the first frame is used. SVG is rasterized for the canvas, PNG export, and PDF.

Saving a deck with unsaved edits also writes `name.deck.autosave` beside it. An untitled deck uses `deck-recovery.deck` in the system temp directory. Opening a project loads the autosave when it is newer than the project file.

PDF pages are rasterized slides. SVG export is vector text and shapes, with images embedded as PNG. PowerPoint export and import use the `pptx` crate. Exported files include text boxes, rectangles, ellipses, triangles, pictures, and a full-slide background shape. Import reads those same kinds of shapes. Charts, tables, animations, SmartArt, notes, transitions, and master placeholders are not preserved. Picture crops are baked into the exported PNG rather than stored as PowerPoint crop metadata.

`DECK_FONT` can point at a `.ttf` or `.ttc` file used when rasterizing text. Otherwise Deck loads a common system font path such as Arial, Helvetica, or DejaVu Sans. It does not use fontconfig. If no font file is found, PNG and PDF text can be missing while the SVG still contains the text.

## Terminal compatibility

Color depth follows `COLORTERM` and `TERM`. Truecolor is used when the terminal reports it; otherwise Crossterm quantizes the Industrial Forge palette. Mouse capture is requested and reported in the status line when it is unavailable. Graphics protocol detection queries the terminal after the alternate screen is enabled. Terminals that do not answer fall back to half-blocks. A TUI cannot force every emulator to show images, capture the mouse, or use the same fullscreen behavior.

The editor needs a terminal. Export flags work without one. Graphics detection reads the terminal for up to about two seconds at startup, so a keypress during that probe can be missed.

## Libraries

The interface is Ratatui and Crossterm. Image decoding uses the `image` crate. SVG rasterizing uses resvg. PDF writing uses printpdf. PowerPoint packages use `pptx`. DeckCraft and 900Slides are full desktop editors and are not linked in; Presenterm informed the separate slideshow mode, not the file format.
