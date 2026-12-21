# Third-party notices

The FUTR project code is licensed under the **PolyForm Noncommercial License 1.0.0** (SPDX: `PolyForm-Noncommercial-1.0.0`). See [LICENSE](LICENSE) and [docs/LICENSING.md](docs/LICENSING.md).

This project license applies only to material that the relevant FUTR copyright holder(s) are entitled to license. It does not replace or override licenses for third-party software, APIs, assets, fonts, textures, shaders, trademarks, or other materials.

Libraries, Gradle plugins, game APIs, runtime components, and assets may have separate licenses and terms. Before bundling or redistributing a third-party dependency or asset, check its original license, attribution, notice, and redistribution requirements.

The project uses Gradle and Fabric tooling as build dependencies. Their licenses remain separate from FUTR's license. A dependency's license must not be changed merely because it is included in a FUTR build.

## Dependencies added for the text subsystem\n\n- `harfrust` 0.16.2 — MIT. Its published crate includes Unicode data under the Unicode License V3; retain the upstream notice when redistributing binaries. Upstream: https://github.com/harfbuzz/harfrust\n- `unicode-bidi` 0.3.18 — dual licensed MIT OR Apache-2.0. Upstream: https://github.com/servo/unicode-bidi\n\nCargo resolves these crates from crates.io; their source files are not copied into this repository. - `wasmi` 2.0.1 — dual licensed MIT OR Apache-2.0. Upstream: https://github.com/wasmi-labs/wasmi\n- `sha2` 0.10.9 — dual licensed MIT OR Apache-2.0. Upstream: https://github.com/RustCrypto/hashes\n- `wat` (test-only dependency; version selected by Cargo) — MIT OR Apache-2.0. Upstream: https://github.com/bytecodealliance/wasm-tools\n\nThis list records the text and plugin subsystem dependencies only. It is not a complete software bill of materials or a substitute for checking the resolved dependency tree before a release.
