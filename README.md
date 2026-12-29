# bd-viewer

<img align="right" src="assets/icons/hicolor/256x256/apps/org.babydragon.viewer.png" width="112" height="112" alt="Baby Dragon Viewer mark">

**A native Linux image and PDF viewer for quick browsing, zooming and inspecting files without modifying them.**

Part of [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon), built in Rust using GPUI and shared suite components.

**Status:** active development (0.5.0-dev). Image browsing, bounded PDF rendering and explicit Baby Dragon screen capture work; physical high-refresh and input testing continue.

![Baby Dragon Viewer displaying the Vesper Dusk wallpaper at fit-to-window scale](assets/screenshots/main.png)

*Actual application running in a private nested Wayland session, displaying a copy of Baby Dragon's public Vesper Dusk wallpaper as the fixture.*

## Try it

Use the [Baby Dragon checkout map](https://github.com/vesper-dynamics/baby-dragon) for compatible sibling checkouts of bd-gui and its dependencies. Build on Linux with the pinned Rust toolchain. PDF rendering uses the optional local Poppler utilities `pdfinfo` and `pdftoppm`; image viewing has no Poppler dependency.

```sh
cargo build --locked
./target/debug/bd-viewer
./target/debug/bd-viewer /path/to/image.png
./target/debug/bd-viewer /path/to/folder
```

## Features

- Open PNG, JPEG, WebP, GIF (bounded animation) and PDF.
- Open / Ctrl+O: choose a file using the native picker; Ctrl+L and Open path in the menu reveal a typed file/folder path without a picker or portal.
- Left/right: previous/next supported regular file in its folder.
- Page Up/Down: PDF page navigation.
- Wheel / +/-: continuous zoom, drag image to pan.
- Fit image into viewport with F; 1 selects pixel scale, and R/Shift+R rotates the display. Actual size and rotation are also in the menu.
- I or Show details in the menu: supported EXIF camera, lens, exposure and time fields.
- Live shared theme and real draggable native window chrome.

## Explicit screenshot capture

To take and preview one screenshot from a Baby Dragon compositor explicitly
started with `--screencopy on`:

```sh
bd-viewer --capture /path/to/new-screenshot.png
```

The current `WAYLAND_DISPLAY` must be an explicit `bd-dragon-1` … `bd-dragon-31`
socket, with a single output supporting wlr-screencopy. There is no host-display
fallback, automatic capture or overwrite. The new PNG is saved only to the
chosen destination and opens directly in Viewer.

This is deliberately a viewer, not an editor. Rotation never writes a file.
PDF pages are rasterized up to 3072px long edge; high zoom is not vector
re-rendering. GPS metadata is not displayed. Unsupported or very large files
fail with a message rather than an unbounded decode.

## Verify

Run `./scripts/check` for synthetic tests and headless rendering. The optional private `./scripts/visual-smoke` captures a generated image fixture; `BD_VIEWER_SMOKE_FORMAT=wallpaper ./scripts/visual-smoke` reproduces the screenshot fixture using Baby Dragon's checked-in public wallpaper from the sibling bd-desktop repository. No host display or personal images are used.

[Architecture](docs/architecture.md) · [Handoff](HANDOFF.md) · [Roadmap](ROADMAP.md) · [Repository mark](assets/repo-mark.svg)
