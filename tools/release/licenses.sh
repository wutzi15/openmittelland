#!/usr/bin/env bash
# Writes THIRD-PARTY-LICENSES.txt for the release archives: where the source of this release is, the MMPX notice
# (ported into crates/mad-app/src/gfx.rs) and the licence texts of every crate in the binary (cargo-about with
# tools/release/about.toml and about.hbs). Needs cargo-about (`cargo install cargo-about --locked --features cli`).
#   licenses.sh VERSION OUT
set -euo pipefail
V=${1:?version}; OUT=${2:?output file}
R=$(cd "$(dirname "$0")/../.." && pwd)
{
  cat <<EOF
OpenMittelland $V: third-party licences

OpenMittelland is free software under the GNU General Public License, version 3 or later (see LICENSE).
The complete source code of this release is at
  https://github.com/wutzi15/openmittelland/tree/v$V
  (archive: https://github.com/wutzi15/openmittelland/archive/refs/tags/v$V.tar.gz)

The program contains the Rust crates listed below, each under the licence it is listed with. The source code of
every crate, including the MPL-2.0 crates (Symphonia, attohttpc), is available at the crates.io address given with it and in
its repository.

================================================================================
MMPX

The picture scaler of Extras "Bild" is a port of MMPX by Morgan McGuire and Mara Gagiu.

Copyright 2020 Morgan McGuire & Mara Gagiu

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of
the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

EOF
  cargo about generate --locked --fail -m "$R/crates/mad-app/Cargo.toml" -c "$R/tools/release/about.toml" "$R/tools/release/about.hbs"
} > "$OUT"
