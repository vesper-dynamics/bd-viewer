# Development checkpoint · 0.5.0-dev

## 2026-12-28 · Audit tightening

The catalog now rejects an explicitly selected symlink folder as well as a linked file; no traversal via a selected final symbolic link. The catalog regression test covers both.

Native read-only image and PDF viewer. Seven core tests cover bounded catalog
and symlink refusal, EXIF decoding/truncation, continuous viewport geometry,
pixel-exact rotation without changing the source, two-frame GIF animation and
real Poppler rendering of two distinct PDF pages with invalid-page rejection.
Strict format, Clippy, documentation and headless PNG/PDF render checks passed.
Both real private-nested Wayland windows mapped and screenshots were visually
inspected: correct image and PDF viewport, titlebar, path field, page buttons
and scale/status. Synthetic fixtures only; no actual documents, running
Plasma session, host settings or packages touched.

`bd-files` explicitly launches Viewer for its supported image/PDF types when
on PATH or in the sibling development build. The literal argv test and Files
headless check passed. An additional real disposable nested compositor test used the public
`bd-viewer --capture` CLI, explicitly enabled screencopy, produced a 1280×800
PNG, opened its own preview and refused to replace the file (hash unchanged).
Non-Baby-Dragon display refusal checked before connection.
Physical dragging/keyboard, file-picker portal and
high-refresh latency remain unverified. PDF is bounded raster view; animated GIF is capped; lossless rotation
is display-only (there is no file export or in-place edit).

## Content-first viewer

A unified 42px draggable header shows only Open, available folder/page
navigation, the filename at regular widths, and common zoom controls.
The hamburger reveals typed Open path, zoom, fit, actual size, rotate and
details; Ctrl+L shows the address field only while requested. Viewport
geometry follows the compact header and conditional address/status bars.
The picture and PDF canvas use the recovered space; floating window
corners match Edit and Files. Strict checks passed; real private Wayland
PNG, PDF, and public wallpaper fixtures opened, the menu opened/dismissed,
and typed path form opened/cancelled. Source fixture hashes stayed unchanged.
Physical pointer, keyboard and high-refresh runtime remain unverified.
