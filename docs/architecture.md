# Ownership

- `catalog.rs`: immediate-folder discovery (bounded, no recursive scans).
- `decode.rs`: read bounded regular files without following final symlinks;
  bounded raster dimensions and total GIF frame allocation; convert once to
  GPUI's BGRA format. Rotation is an exact in-memory quarter-turn.
- `pdf.rs`: Poppler subprocesses with private copy of designated input and
  temporary output, sanitized environment, separate timeouts; never executes
  PDF actions or shell commands. Requires trusted local Poppler; not a
  sandbox for malicious PDF parser exploits.
- `exif.rs`: byte-checked subset of TIFF/EXIF tags (no recursive IFDs, embedded
  thumbnail or GPS).
- `capture.rs`: opt-in wlr-screencopy of one explicitly selected named Baby
  Dragon display, bounded SHM dimensions/memory and per-phase event deadlines;
  supports y-inverted buffers, new PNG via atomic no-clobber temporary file.
  Display-name guard is cooperative, not compositor cryptographic attestation.
- `geometry.rs`: pure fit, pan and continuous zoom math.
- `view.rs`: background decode and generation-aware current document;
  `view/render.rs`: GPU image, controls, live theme and shared window chrome.

Encoded file input <=64 MiB; raster edge <=8192 and pixel count <=32 MP;
GIF <=128 frames and <=32 MP summed frames, with visible capped-animation
indicator. PDF rendering is raster-only with maximum 3072px edge.
No source-file mutation, implicit sidecars, file replacement or background scanning. Explicit capture creates a new filename only.
No actual user documents used for tests. No dependency on a specific DE.
