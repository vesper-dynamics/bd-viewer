# Work on bd-viewer

Read [architecture](docs/architecture.md), [HANDOFF.md](HANDOFF.md). Keep modules
focused and decoding bounded; never change a source document implicitly.
No unsafe, no real private documents in fixtures, no host desktop mutation.
Run ./scripts/check and optional isolated ./scripts/visual-smoke. Review
staged changes; commit with Agent and Requested-by trailers.
