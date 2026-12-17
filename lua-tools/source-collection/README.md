# Lua/Luau Deobfuscator Source Collection

This directory contains source files collected from the supplied `dex_files.zip`
under its `deobfuscators/` directory.

## Important
- This is a **source archive/catalog**, not a claim that every engine is integrated
  into the Android application.
- The engines have different runtimes (Node.js, Python, Luau and native tools),
  dependency requirements, input formats and output quality.
- The Android app's existing Rust engine remains the primary native engine.
- Engines should be connected through an explicit adapter only after their
  dependencies, licenses, input handling and output behavior have been reviewed.
- Only analyze scripts and bytecode you own or are authorized to inspect.
- Treat all input files as untrusted. Do not execute uploaded scripts as part of
  static analysis.

## Exclusions
The source archive also contained environment-loggers, process-inspection helpers,
diagnostic dumps, executable binaries, server/environment files, credential files,
and bot/runtime data. Those were not copied into this repository. In particular,
no credentials, `.env` files, account/session data, server backups, or diagnostic
process dumps are included.

See `manifest.json` for the included file list, SHA-256 hashes and exclusions.
Review each upstream tool's license before redistributing it in a public repository.
