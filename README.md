# bd-viewer

<img align="right" src="assets/repo-mark.svg" width="96" height="96" alt="Baby Dragon Viewer mark">

**Native, read-only image and PDF viewer for Baby Dragon.** Open PNG, JPEG,
WebP, GIF (bounded animation), and PDF. Move through adjacent files, fit
images, zoom without re-decoding, drag to pan and rotate displayed pixels
without recompressing or changing the source.

[Architecture](docs/architecture.md) · [Verification](HANDOFF.md) · [Roadmap](ROADMAP.md)

## Run

Use the [Baby Dragon sibling checkout map](https://github.com/vesper-dynamics/baby-dragon).
PDF rendering uses the locally installed Poppler `pdfinfo` and `pdftoppm`
utilities, optional for images. No network or package installation is performed.

```sh
cargo build --locked
./target/debug/bd-viewer
./target/debug/bd-viewer /path/to/image.png
./target/debug/bd-viewer /path/to/folder
```

- Open / Ctrl+O: choose a file using the native picker; Ctrl+L and Open path support typed file/folder paths without a picker or portal.
- Left/right: previous/next supported regular file in its folder.
- Page Up/Down: PDF page navigation.
- Wheel / +/-: continuous zoom, drag image to pan.
- F: fit image into viewport; 1: pixel scale; R/Shift+R: rotate display.
- I: details including supported EXIF camera, lens, exposure and time fields.
- Live shared theme and real draggable native window chrome.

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
