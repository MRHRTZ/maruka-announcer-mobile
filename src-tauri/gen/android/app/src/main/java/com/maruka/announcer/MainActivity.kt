package com.maruka.announcer

import android.os.Bundle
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
    connectPlayback(webView)
  }

  /** The page reports what is on air through `MarukaNative`, and gets media buttons back. */
  private fun connectPlayback(webView: WebView) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    // Only our own page: the embedded YouTube player never sees this object.
    WebViewCompat.addWebMessageListener(webView, "MarukaNative", setOf("https://tauri.localhost")) {
        _, message, _, _, reply ->
      val state = JSONObject(message.data ?: return@addWebMessageListener)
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
    PlaybackService.onAction = null
    PlaybackService.stop()
    super.onDestroy()
  }

  override fun onPause() {
    super.onPause()
    // The base class pauses the page here, which would cut off an announcement as soon as
    // the operator glances at another app. Let it keep playing.
    webView?.onResume()
  }
}
