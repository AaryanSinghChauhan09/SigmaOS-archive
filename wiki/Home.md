# SigmaOS-archive

Archive engine — tar/tar.gz/zip create/list/extract with zip-slip-safe extraction

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-archive`
- **Depends on:** none declared
- **Test evidence:** `Inline unit tests in src/main.rs`
- **Next milestone:** Real implementation

## Modules

- `tar`
- `zip`

## Overview

Archive engine for SigmaOS — create/list/extract for tar, tar.gz/tgz, and zip with zip-slip-safe extraction

- **Category:** System
- **Engine:** component
- **Tier:** 1
- **Language:** Rust
- **Provides:** sigmaos-archive

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Contract

This component declares its interface in `COMPONENT.toml`:

- `provides` — capabilities other components may depend on
- `depends_on` — component names this component requires

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-archive)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
