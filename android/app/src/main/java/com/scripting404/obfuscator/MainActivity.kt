package com.scripting404.obfuscator

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Base64
import android.view.WindowManager
import android.webkit.JavascriptInterface
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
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

    private fun enableFullScreen() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.hide(WindowInsetsCompat.Type.systemBars())
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) enableFullScreen()
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableFullScreen()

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

    private fun readStream(conn: HttpURLConnection, isError: Boolean = false): String {
        val stream = (if (isError) conn.errorStream else conn.inputStream) ?: return ""
        return stream.bufferedReader(Charsets.UTF_8).use { it.readText() }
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
        fun analyzeDexAsync(callbackId: String, base64Data: String) {
            executor.execute {
                val json = JSONObject()
                try {
                    if (base64Data.length > 90_000_000) {
                        json.put("error", "DEX file is too large (maximum approximately 64 MB).")
                    } else {
                        val raw = RustEngine.analyzeDex(base64Data)
                        if (raw.startsWith("OK:")) {
                            val result = raw.substring(3)
                            json.put("result", result)
                            json.put("size_bytes", result.toByteArray(Charsets.UTF_8).size)
                        } else if (raw.startsWith("ERR:")) {
                            json.put("error", raw.substring(4))
                        } else {
                            json.put("error", "Unexpected DEX engine response")
                        }
                    }
                } catch (e: Throwable) {
                    json.put("error", e.message ?: "DEX analysis failed")
                }
                deliverResult(callbackId, json)
            }
        }

        @JavascriptInterface
        fun deobfuscateAsync(callbackId: String, source: String) {
            executor.execute {
                val json = JSONObject()
                try {
                    val raw = RustEngine.deobfuscate(source)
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
                        setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.3")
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
        fun uploadCodeAsync(callbackId: String, configJson: String, filename: String, content: String) {
            executor.execute {
                val res = JSONObject()
                try {
                    val cfg = JSONObject(configJson)
                    val provider = cfg.optString("provider", "dpaste")
                    val safeName = if (filename.isBlank()) "script.lua" else filename.trim()

                    when (provider) {
                        "github" -> {
                            val token = cfg.optString("ghToken", "").trim()
                            val repo = cfg.optString("ghRepo", "").trim()
                            val branch = cfg.optString("ghBranch", "main").trim().ifEmpty { "main" }
                            val folder = cfg.optString("ghFolder", "").trim().trim('/')
                            val mode = cfg.optString("ghMode", "upsert")
                            if (token.isEmpty() || repo.isEmpty() || !repo.contains("/")) {
                                res.put("error", "GitHub Token and Target Repo (owner/repo) are required.")
                                deliverResult(callbackId, res)
                                return@execute
                            }
                            val targetPath = if (folder.isEmpty()) safeName else "$folder/$safeName"
                            val apiUrl = "https://api.github.com/repos/$repo/contents/$targetPath"

                            // Check if file exists to get sha for update
                            var existingSha: String? = null
                            if (mode == "upsert" || mode == "update") {
                                val checkConn = (URL("$apiUrl?ref=$branch").openConnection() as HttpURLConnection).apply {
                                    requestMethod = "GET"
                                    connectTimeout = 10_000
                                    readTimeout = 10_000
                                    setRequestProperty("Authorization", "Bearer $token")
                                    setRequestProperty("Accept", "application/vnd.github+json")
                                    setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.3")
                                }
                                if (checkConn.responseCode == 200) {
                                    val bodyObj = JSONObject(readStream(checkConn))
                                    existingSha = bodyObj.optString("sha", "")
                                } else if (mode == "update") {
                                    res.put("error", "File not found in repo to update (HTTP ${checkConn.responseCode}).")
                                    deliverResult(callbackId, res)
                                    return@execute
                                }
                            }

                            val payload = JSONObject().apply {
                                put("message", if (!existingSha.isNullOrEmpty()) "Update $targetPath via Scripting 404" else "Create $targetPath via Scripting 404")
                                put("content", Base64.encodeToString(content.toByteArray(Charsets.UTF_8), Base64.NO_WRAP))
                                put("branch", branch)
                                if (!existingSha.isNullOrEmpty()) put("sha", existingSha)
                            }

                            val putConn = (URL(apiUrl).openConnection() as HttpURLConnection).apply {
                                requestMethod = "PUT"
                                doOutput = true
                                connectTimeout = 15_000
                                readTimeout = 15_000
                                setRequestProperty("Authorization", "Bearer $token")
                                setRequestProperty("Accept", "application/vnd.github+json")
                                setRequestProperty("Content-Type", "application/json; charset=utf-8")
                                setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.3")
                            }
                            putConn.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
                            val code = putConn.responseCode
                            if (code in 200..299) {
                                val respJson = JSONObject(readStream(putConn))
                                val contentObj = respJson.optJSONObject("content")
                                val htmlUrl = contentObj?.optString("html_url", "") ?: ""
                                val rawUrl = "https://raw.githubusercontent.com/$repo/$branch/$targetPath"
                                res.put("url", htmlUrl.ifEmpty { rawUrl })
                                res.put("raw_url", rawUrl)
                                res.put("status", if (!existingSha.isNullOrEmpty()) "Updated" else "Created")
                            } else {
                                res.put("error", "GitHub HTTP $code: ${readStream(putConn, true)}")
                            }
                        }

                        "pastebin" -> {
                            val devKey = cfg.optString("pbDevKey", "").trim()
                            val userKey = cfg.optString("pbUserKey", "").trim()
                            val privacy = cfg.optString("pbPrivacy", "1")
                            val expire = cfg.optString("pbExpire", "N")
                            if (devKey.isEmpty()) {
                                res.put("error", "Pastebin API Dev Key is required.")
                                deliverResult(callbackId, res)
                                return@execute
                            }
                            val params = mutableListOf(
                                "api_dev_key=" + URLEncoder.encode(devKey, "UTF-8"),
                                "api_option=paste",
                                "api_paste_code=" + URLEncoder.encode(content, "UTF-8"),
                                "api_paste_name=" + URLEncoder.encode(safeName, "UTF-8"),
                                "api_paste_format=lua",
                                "api_paste_private=" + URLEncoder.encode(privacy, "UTF-8"),
                                "api_paste_expire_date=" + URLEncoder.encode(expire, "UTF-8")
                            )
                            if (userKey.isNotEmpty()) {
                                params.add("api_user_key=" + URLEncoder.encode(userKey, "UTF-8"))
                            }
                            val bodyStr = params.joinToString("&")
                            val conn = (URL("https://pastebin.com/api/api_post.php").openConnection() as HttpURLConnection).apply {
                                requestMethod = "POST"
                                doOutput = true
                                connectTimeout = 15_000
                                readTimeout = 15_000
                                setRequestProperty("Content-Type", "application/x-www-form-urlencoded")
                            }
                            conn.outputStream.use { it.write(bodyStr.toByteArray(Charsets.UTF_8)) }
                            val code = conn.responseCode
                            val text = readStream(conn, code !in 200..299).trim()
                            if (code in 200..299 && text.startsWith("http")) {
                                res.put("url", text)
                                res.put("status", "Uploaded")
                            } else {
                                res.put("error", "Pastebin error ($code): $text")
                            }
                        }

                        "dpaste" -> {
                            val form = "content=" + URLEncoder.encode(content, "UTF-8") +
                                "&lexer=lua&format=json&expires=2592000"
                            val conn = (URL("https://dpaste.org/api/").openConnection() as HttpURLConnection).apply {
                                requestMethod = "POST"
                                doOutput = true
                                connectTimeout = 15_000
                                readTimeout = 15_000
                                setRequestProperty("Content-Type", "application/x-www-form-urlencoded")
                                setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.3")
                            }
                            conn.outputStream.use { it.write(form.toByteArray(Charsets.UTF_8)) }
                            val code = conn.responseCode
                            val text = readStream(conn, code !in 200..299).trim()
                            if (code in 200..299) {
                                val obj = JSONObject(text)
                                val url = obj.optString("url", text)
                                res.put("url", url)
                                res.put("raw_url", if (url.endsWith("/")) "${url}raw" else "$url/raw")
                                res.put("status", "Uploaded")
                            } else {
                                res.put("error", "dpaste HTTP $code: $text")
                            }
                        }

                        "pasteblox", "custom" -> {
                            val endpoint = if (provider == "pasteblox") {
                                cfg.optString("pbxUrl", "https://pasteblox.com/api/paste").trim()
                            } else {
                                cfg.optString("customUrl", "").trim()
                            }
                            if (!endpoint.startsWith("http://") && !endpoint.startsWith("https://")) {
                                res.put("error", "Valid endpoint URL (http/https) is required.")
                                deliverResult(callbackId, res)
                                return@execute
                            }
                            val method = if (provider == "custom") cfg.optString("customMethod", "POST") else "POST"
                            val headersStr = if (provider == "pasteblox") {
                                val k = cfg.optString("pbxKey", "").trim()
                                if (k.isNotEmpty()) "{\"Authorization\":\"Bearer $k\"}" else "{}"
                            } else {
                                cfg.optString("customHeaders", "{}").trim().ifEmpty { "{}" }
                            }
                            val bodyTemplate = if (provider == "pasteblox") {
                                "{\"title\":{{name_json}},\"content\":{{code_json}},\"language\":\"lua\"}"
                            } else {
                                cfg.optString("customBody", "{\"filename\":{{name_json}},\"content\":{{code_json}}}")
                            }
                            val finalBody = bodyTemplate
                                .replace("{{code_json}}", JSONObject.quote(content))
                                .replace("{{name_json}}", JSONObject.quote(safeName))
                                .replace("{{code}}", content)
                                .replace("{{name}}", safeName)

                            val conn = (URL(endpoint).openConnection() as HttpURLConnection).apply {
                                requestMethod = method
                                doOutput = true
                                connectTimeout = 15_000
                                readTimeout = 15_000
                                setRequestProperty("Content-Type", "application/json; charset=utf-8")
                                setRequestProperty("User-Agent", "Scripting404-Obfuscator/4.3")
                            }
                            val hdrObj = JSONObject(headersStr)
                            val keys = hdrObj.keys()
                            while (keys.hasNext()) {
                                val k = keys.next()
                                conn.setRequestProperty(k, hdrObj.optString(k, ""))
                            }
                            conn.outputStream.use { it.write(finalBody.toByteArray(Charsets.UTF_8)) }
                            val code = conn.responseCode
                            val text = readStream(conn, code !in 200..299).trim()
                            if (code in 200..299) {
                                var foundUrl = text
                                try {
                                    val j = JSONObject(text)
                                    foundUrl = j.optString("url")
                                        .ifEmpty { j.optString("raw_url") }
                                        .ifEmpty { j.optString("link") }
                                        .ifEmpty { j.optJSONObject("paste")?.optString("raw_url") ?: "" }
                                        .ifEmpty { text }
                                } catch (_: Exception) {}
                                res.put("url", foundUrl)
                                res.put("status", "Uploaded")
                            } else {
                                res.put("error", "HTTP $code: $text")
                            }
                        }

                        else -> res.put("error", "Unknown upload provider: $provider")
                    }
                } catch (e: Exception) {
                    res.put("error", "Upload failed: ${e.message}")
                }
                deliverResult(callbackId, res)
            }
        }

        @JavascriptInterface
        fun saveTextFile(filename: String, content: String) {
            pendingSaveContent = content
            val safeName = filename.substringAfterLast('/').ifBlank { "dex-analysis.txt" }
                .let { if (it.lowercase().endsWith(".txt")) it else "$it.txt" }
            runOnUiThread {
                createFileLauncher.launch(safeName)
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

        @JavascriptInterface
        fun saveStorage(key: String, value: String) {
            getSharedPreferences("s404_vault", Context.MODE_PRIVATE)
                .edit()
                .putString(key, value)
                .apply()
        }

        @JavascriptInterface
        fun loadStorage(key: String): String {
            return getSharedPreferences("s404_vault", Context.MODE_PRIVATE)
                .getString(key, "") ?: ""
        }
    }
}
