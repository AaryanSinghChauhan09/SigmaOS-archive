# SigmaOS-archive

Archive utilities component for SigmaOS — tar/zip/compression packaging and extraction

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

GPL-3.0-or-later — see [LICENSE](LICENSE).
