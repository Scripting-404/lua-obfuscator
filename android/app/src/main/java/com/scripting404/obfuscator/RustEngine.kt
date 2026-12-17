package com.scripting404.obfuscator

object RustEngine {
    init {
        System.loadLibrary("rust_engine")
    }

    external fun obfuscate(source: String, level: String, verify: Boolean): String
    external fun deobfuscate(source: String): String
    external fun analyzeDex(base64Data: String): String
}
