package com.scripting404.obfuscator

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

class MainActivity : AppCompatActivity() {

    private lateinit var webView: WebView
    private val executor = Executors.newCachedThreadPool()

    private var fileChooserCallback: ValueCallback<Array<Uri>>? = null
    private var pendingSaveContent: String = ""

    private val openFileLauncher = registerForActivityResult(
        ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        fileChooserCallback?.onReceiveValue(uris.toTypedArray())
        fileChooserCallback = null
    }

    private val createFileLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("text/plain")
    ) { uri ->
        if (uri != null) {
            executor.execute {
                try {
                    contentResolver.openOutputStream(uri)?.use { os ->
                        os.write(pendingSaveContent.toByteArray(Charsets.UTF_8))
                    }
                    runOnUiThread {
                        Toast.makeText(this, "File saved!", Toast.LENGTH_SHORT).show()
                    }
                } catch (e: Exception) {
                    runOnUiThread {
                        Toast.makeText(this, "Save failed: ${e.message}", Toast.LENGTH_LONG).show()
                    }
                }
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        webView = WebView(this).apply {
            setBackgroundColor(0xFF06090D.toInt())
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = true
            settings.cacheMode = WebSettings.LOAD_NO_CACHE
            webViewClient = WebViewClient()
            webChromeClient = object : WebChromeClient() {
                override fun onShowFileChooser(
                    view: WebView?,
                    callback: ValueCallback<Array<Uri>>?,
                    params: FileChooserParams?
                ): Boolean {
                    fileChooserCallback?.onReceiveValue(null)
                    fileChooserCallback = callback
                    openFileLauncher.launch(arrayOf("*/*"))
                    return true
                }
            }
            addJavascriptInterface(AndroidBridge(), "AndroidBridge")
            loadUrl("file:///android_asset/index.html")
        }

        setContentView(webView)
    }

    override fun onBackPressed() {
        if (this::webView.isInitialized && webView.canGoBack()) {
            webView.goBack()
        } else {
            super.onBackPressed()
        }
    }

    override fun onDestroy() {
        executor.shutdownNow()
        super.onDestroy()
    }

    private fun deliverResult(callbackId: String, payload: JSONObject) {
        val jsonLiteral = JSONObject.quote(payload.toString())
        val idLiteral = JSONObject.quote(callbackId)
        runOnUiThread {
            webView.evaluateJavascript(
                "window.__onAndroidResult && window.__onAndroidResult($idLiteral, $jsonLiteral);",
                null
            )
        }
    }

    inner class AndroidBridge {

        @JavascriptInterface
        fun obfuscateAsync(callbackId: String, source: String, level: String) {
            executor.execute {
                val json = JSONObject()
                try {
                    val raw = RustEngine.obfuscate(source, level, false)
                    if (raw.startsWith("OK:")) {
                        val result = raw.substring(3)
                        json.put("result", result)
                        json.put("size_bytes", result.toByteArray(Charsets.UTF_8).size)
                    } else if (raw.startsWith("ERR:")) {
                        json.put("error", raw.substring(4))
                    } else {
                        json.put("error", "Unexpected engine response")
                    }
                } catch (e: Throwable) {
                    json.put("error", e.message ?: "Rust engine error")
                }
                deliverResult(callbackId, json)
            }
        }

        @JavascriptInterface
        fun fetchRawAsync(callbackId: String, urlStr: String) {
            executor.execute {
                val json = JSONObject()
                val trimmed = urlStr.trim()
                if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
                    json.put("error", "URL must start with http:// or https://")
                    deliverResult(callbackId, json)
                    return@execute
                }
                try {
                    val conn = (URL(trimmed).openConnection() as HttpURLConnection).apply {
                        requestMethod = "GET"
                        connectTimeout = 10_000
                        readTimeout = 10_000
                        setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.2")
                    }
                    val code = conn.responseCode
                    if (code !in 200..299) {
                        json.put("error", "Server returned HTTP $code.")
                        deliverResult(callbackId, json)
                        return@execute
                    }
                    val maxBytes = 2 * 1024 * 1024
                    val buf = ByteArrayOutputStream()
                    val chunk = ByteArray(8192)
                    conn.inputStream.use { input ->
                        var total = 0
                        while (true) {
                            val read = input.read(chunk)
                            if (read <= 0) break
                            total += read
                            if (total > maxBytes) {
                                json.put("error", "File is larger than the 2 MB fetch limit.")
                                deliverResult(callbackId, json)
                                return@execute
                            }
                            buf.write(chunk, 0, read)
                        }
                    }
                    json.put("source", buf.toString(Charsets.UTF_8.name()))
                } catch (e: Exception) {
                    json.put("error", "Fetch failed: ${e.message}")
                }
                deliverResult(callbackId, json)
            }
        }

        @JavascriptInterface
        fun saveLuaFile(filename: String, content: String) {
            pendingSaveContent = content
            val safeName = if (filename.lowercase().endsWith(".lua")) filename else "$filename.lua"
            runOnUiThread {
                createFileLauncher.launch(safeName)
            }
        }

        @JavascriptInterface
        fun copyToClipboard(text: String): Boolean {
            return try {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                cm.setPrimaryClip(ClipData.newPlainText("Obfuscated Lua", text))
                true
            } catch (_: Exception) {
                false
            }
        }
    }
}
