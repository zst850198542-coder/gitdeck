# Third-party licenses

## IntelliJ Platform icons and components

UI icons under `src/ui/expui/` and portions of the Git workflow design originate from the
[IntelliJ Platform](https://github.com/JetBrains/intellij-community), licensed under the
Apache License 2.0. Copyright 2000-2026 JetBrains s.r.o. and contributors.

## OpenIDEA

GitDeck is derived from [OpenIDEA](https://github.com/l0ng-ai/openidea) (Apache License 2.0,
Copyright 2026 OpenIDEA contributors). Non-Git IDE crates, language servers, database/HTTP
clients, terminal, and coding agent modules have been stripped from this standalone project.

## Powerline signs of JetBrains Mono

`src/styles/jetbrains-mono-powerline.woff2` holds the glyphs U+E0A0–E0A2 and U+E0B0–E0B3 of
[JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) 2.304 Regular (Copyright 2020 The
JetBrains Mono Project Authors), licensed under the
[SIL Open Font License 1.1](https://github.com/JetBrains/JetBrainsMono/blob/master/OFL.txt).

## Microsoft ConPTY

`crates/ide-core/resources/conpty/` contains the unmodified Microsoft Windows Console
ConPTY runtime 1.25.260930003, embedded in Windows builds. Copyright (c) Microsoft
Corporation. Licensed under MIT; see its [license](crates/ide-core/resources/conpty/LICENSE)
and [package provenance](crates/ide-core/resources/conpty/README.md).
