# rustyAC (next release): notes collected so far

Rename to `vX.Y.Z.md` and finish it at the release.

## Known gaps

- **AI traffic on CSP servers keeps its skin's colours** ([docs/csp/assettoserver.md](../csp/assettoserver.md), NH-3):
  with `--csp`, rustyAC reads AssettoServer's colour changes and CSP's paint filters as CSP does, but
  doesn't repaint the cars yet. The repaint comes with the CSP visual work (phase 4).
