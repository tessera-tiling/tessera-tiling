# Contributing to Tessera

Thank you for helping. Read `AGENTS.md` first: it holds the architecture, test and commit rules
that every change follows.

## Commits

- Branch from `beta` and open the pull request against `beta`, not against `main`.
- Conventional Commits, signed (`git commit -S`), staged by explicit path.
- Every Rust test runs with `cargo nextest run --locked`.
- Every new source file starts with its SPDX line. `.github/scripts/spdx-headers.py` adds any
  missing one.

## Licence

Tessera core is licensed under the GNU General Public License, version 3 or later (`LICENSE`),
with the additional permission in `LICENSE-EXCEPTION.md`. The GNOME Shell extension and the KWin
script are GPL-2.0-or-later. The folder `crates/tessera-pro/` is licensed under the Elastic License 2.0
(`crates/tessera-pro/LICENSE`). That license forbids changes to the licence key functionality. The
copyright holder permits you to make such a change for a contribution to this repository, from the
start of your work on it, and for nothing else.

## Contributor Licence Agreement

A pull request is merged only after its author accepts this agreement. You accept it by adding
this line to the pull request description:

    I accept the Tessera Contributor Licence Agreement.

1. **Definitions.** "You" are the author of the contribution. "The Maintainer" is Fábio Luciano
   Nogueira de Góis, the copyright holder of Tessera, and any successor to whom the Maintainer
   assigns the project. A "Contribution" is any work you submit to the `tessera-tiling` repository:
   to the core, or to the folder `crates/tessera-pro/`. Split a change to both parts into two
   commits, one for each part.
2. **Copyright licence.** You grant the Maintainer a perpetual, worldwide, non-exclusive,
   royalty-free, irrevocable licence to use, copy, modify, publish, distribute, sublicense and
   relicense your Contribution and derivative works of it, under any licence, including the GNU
   General Public License and the proprietary Tessera End User License Agreement. This lets the
   Maintainer link the GPL core into the official Tessera build and Tessera Pro.
3. **Patent licence.** You grant the Maintainer and every recipient of software that contains
   your Contribution a perpetual, worldwide, non-exclusive, royalty-free, irrevocable patent
   licence for the claims you can license that your Contribution alone, or its combination with
   Tessera, infringes.
4. **Your rights.** You keep the copyright in your Contribution. You may use it in any way you
   like. The Maintainer will also make your Contribution to the core available under the GNU
   General Public License, version 3 or later, for as long as the core is published. A Contribution
   to `crates/tessera-pro/` is published under the Elastic License 2.0 and not under the GPL, and it
   gives you no licence key.
5. **Your promise.** The Contribution is your own work, or you have the right to submit it under
   this agreement. If your employer has rights in it, you have the employer's permission. You
   name any third-party code in it and its licence.
6. **No warranty.** You provide your Contribution "as is". You are not obliged to support it.
