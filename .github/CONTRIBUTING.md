# Contributing to Uplech

Bug reports, feature requests, translations, documentation, and code contributions are welcome. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md) when participating.

## Report a bug or suggest a feature

1. Check [existing issues](https://github.com/lechixy/Uplech/issues) for related work.
2. Choose the relevant [issue template](https://github.com/lechixy/Uplech/issues/new/choose). Never attach `client_secret.json` or `state.json`.
3. Use the [Security Policy](SECURITY.md) for suspected vulnerabilities.

## Open a pull request

1. Discuss larger changes in an issue before starting. Fork the repository and make your change on a branch based on `main`.
2. Follow the [build instructions](../README.md#build-from-source).
3. Run `cargo test` for code changes.
4. Write interface text in English and Turkish through `l(...)` or `t!(...)` from `src/i18n.rs`. Check UI changes in both themes. When shared documentation changes, update both READMEs.
5. Open a [pull request](https://github.com/lechixy/Uplech/pulls) against `main`. Keep it focused, explain the change, link related issues, and describe how you verified it.
