package com.maruka.announcer

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.provider.Settings
import android.view.View
import android.view.WindowManager
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject

class MainActivity : TauriActivity() {
  private var webView: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // This is an operator's console: the steps must be reachable without unlocking the phone.
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

    // Android 13+ hides the media notification (and its buttons) until this is granted.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
      checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
    ) requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)

    // Without this, the battery saver may freeze the app a few minutes after the screen turns off.
    val power = getSystemService(PowerManager::class.java)
    if (!power.isIgnoringBatteryOptimizations(packageName)) {
      try {
        startActivity(
          Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
        )
      } catch (e: Exception) {
        // Some phones have no such screen; the foreground service still helps.
      }
    }

    // Keep the page clear of the system bars, and above the keyboard while typing.
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { view, insets ->
      val i = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
      )
      view.setPadding(i.left, i.top, i.right, i.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    this.webView = webView
    keepPlayerAwake()
    connectPlayback(webView)
  }

  /**
   * Like Brave's background play: the YouTube player pauses itself when its page reports
   * `hidden`. Make every YouTube frame believe it is always on screen. The player lives in
   * a cross-origin iframe, so only a document-start script with an origin rule can reach it.
   */
  private fun keepPlayerAwake() {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) return
    WebViewCompat.addDocumentStartJavaScript(
      webView ?: return,
      """
      (() => {
        const def = (name, value) => {
          try { Object.defineProperty(document, name, { get: () => value, configurable: true }); } catch (e) {}
        };
        def('hidden', false);
        def('webkitHidden', false);
        def('visibilityState', 'visible');
        def('webkitVisibilityState', 'visible');
        for (const type of ['visibilitychange', 'webkitvisibilitychange']) {
          document.addEventListener(type, (e) => e.stopImmediatePropagation(), true);
        }
      })();
      """.trimIndent(),
      setOf("https://www.youtube.com", "https://www.youtube-nocookie.com")
    )
  }

  /** The page reports what is on air through `MarukaNative`, and gets media buttons back. */
  private fun connectPlayback(webView: WebView) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    // Only our own page: the embedded YouTube player never sees this object.
    WebViewCompat.addWebMessageListener(webView, "MarukaNative", setOf("https://tauri.localhost")) {
        _, message, _, _, reply ->
      val state = JSONObject(message.data ?: return@addWebMessageListener)
      // Commands for the native player: the page's own song player, see NativeAudio.kt.
      if (state.has("cmd")) {
        NativeAudio.send = { reply.postMessage(it) }
        NativeAudio.handle(this, state)
        return@addWebMessageListener
      }
      PlaybackService.onAction = { reply.postMessage(it) }
      PlaybackService.update(
        this,
        NowPlaying(
          title = state.optString("title"),
          artist = state.optString("artist"),
          playing = state.optBoolean("playing"),
          active = state.optBoolean("active"),
        )
      )
    }
  }

  override fun onDestroy() {
    leaving = false
    handler.removeCallbacksAndMessages(null)
    PlaybackService.onAction = null
    NativeAudio.release()
    PlaybackService.stop()
    super.onDestroy()
  }

  private val handler = Handler(Looper.getMainLooper())
  private var leaving = false

  /**
   * Android tells the WebView its window is gone as the activity leaves the screen, and Chromium
   * then pauses any video, which silences the YouTube player. Tell it again that the window is
   * visible: in a quick burst at the start, so the pause is as short as possible, then regularly.
   */
  private val keepVisible = object : Runnable {
    override fun run() {
      if (!leaving) return
      webView?.let {
        it.onResume()
        it.dispatchWindowVisibilityChanged(View.VISIBLE)
      }
    }
  }
  private val keepVisibleLoop = object : Runnable {
    override fun run() {
      if (!leaving) return
      keepVisible.run()
      handler.postDelayed(this, 500)
    }
  }

  override fun onStart() {
    super.onStart()
    leaving = false
    handler.removeCallbacksAndMessages(null)
  }

  override fun onStop() {
    super.onStop()
    leaving = true
    handler.removeCallbacksAndMessages(null)
    for (wait in longArrayOf(0, 20, 50, 100, 200, 400)) handler.postDelayed(keepVisible, wait)
    handler.postDelayed(keepVisibleLoop, 600)
  }

  override fun onResume() {
    super.onResume()
    // Back on screen (or only a dialog came and went): nothing to hold up any more.
    leaving = false
    handler.removeCallbacksAndMessages(null)
  }

  override fun onPause() {
    super.onPause()
    // The window is about to be hidden: get ahead of it.
    leaving = true
    keepVisible.run()
    // The base class pauses the page here, which would cut off an announcement as soon as
    // the operator glances at another app. Let it keep playing.
    webView?.onResume()
  }
}
