# Lua Engine Detection & Selection

The Lua DEX workspace now has static signature analysis and an engine selector.

## What is implemented
- Auto-detection for recognizable Scripting404 v4.2, Luraph, MoonSec, IronBrew2, Clyde, LuaSt, and LuaObf/77fuscator markers.
- Confidence is a heuristic match score, not a guarantee or version identification.
- Auto mode routes to Rust JNI only when the Scripting404 v4.2 signature is detected.
- Manual selection is available and reports when the selected adapter is not installed instead of returning fake output.
- Input is inspected as text; the detector does not execute the supplied Lua.

## Runtime limitation
The source collection under `lua-tools/source-collection/` is a catalog of independent Node.js, Python, Luau and native projects. The current Android app embeds only `rust-engine` through JNI. The external engines are therefore visible in the selector but are not yet runnable inside the APK. To activate one, its license, dependencies, Android-compatible runtime, adapter API, input/output contract, and sandboxing must be integrated and tested separately.

The Rust JNI deobfuscator is format-specific; it is not a universal Lua deobfuscator. Unknown or unsupported scripts will fail with a clear message rather than being treated as successfully deobfuscated.
