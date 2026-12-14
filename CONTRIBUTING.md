# Contributing to rustyAC

Pull requests are welcome. These rules keep the project in one piece.

## Before a big change

Say what you want to add first, in a GitHub issue or on the [Discord](https://discord.gg/trvtVNWzaf). A small fix can go straight to a pull request.

## License

Your contribution is under the license of the files it changes ([LICENSING.md](LICENSING.md)): GPL-3.0-or-later for the game, MIT OR Apache-2.0 for the small libraries and tools, BSD-3-Clause for the ODE port. You keep your copyright. Opening a pull request means you agree to that.

## Say where the code comes from

In the pull request, say how you made it.

- **Fine:** your own work (AI help is fine; say so), or code under a license that fits the file's license, with its source named.
- **A port of the original game:** made the way this project makes them, from your own copy of the game, with the function's address in a comment.
- **Custom Shaders Patch:** ask first. Nothing copied or extracted from CSP's files, its shaders included, goes into a pull request unless the maintainer has cleared it.
- **Never:** game files, mod files, keys, or decrypted content of any kind.

## It has to be checked

- **Vanilla is bit-exact.** A change to it keeps its proofs identical, or comes with a new proof case ([how the proofs work](tools/proofs/README.md)). A change that alters what the original game draws or computes does not go into Vanilla.
- **CSP and Enhanced code** with no proof yet is marked `unproven:` and stays behind its switch.
- **CI passes:** the build, the tests and clippy with warnings as errors, the browser (wasm32) build included.

## Commits and credit

One-line commit messages in the style of the history (`fix(render): ...`, `feat(csp): ...`). People whose work is merged are listed in [CONTRIBUTORS.md](CONTRIBUTORS.md), after being asked.
