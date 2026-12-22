package com.maruka.announcer

import java.util.concurrent.TimeUnit
import okhttp3.OkHttpClient
import okhttp3.RequestBody.Companion.toRequestBody
import org.schabi.newpipe.extractor.downloader.Downloader
import org.schabi.newpipe.extractor.downloader.Request
import org.schabi.newpipe.extractor.downloader.Response
import org.schabi.newpipe.extractor.exceptions.ReCaptchaException

/** The network access NewPipe's extractor asks for. */
class AppDownloader : Downloader() {
  private val client = OkHttpClient.Builder()
    .readTimeout(30, TimeUnit.SECONDS)
    .connectTimeout(15, TimeUnit.SECONDS)
    .build()

  override fun execute(request: Request): Response {
    val method = request.httpMethod()
    var body = request.dataToSend()?.toRequestBody()
    if (body == null && method.equals("POST", ignoreCase = true)) body = ByteArray(0).toRequestBody()

    val builder = okhttp3.Request.Builder().method(method, body).url(request.url())
    builder.header("User-Agent", USER_AGENT)
    for ((name, values) in request.headers()) {
      builder.removeHeader(name)
      for (value in values) builder.addHeader(name, value)
    }

    client.newCall(builder.build()).execute().use { response ->
      if (response.code == 429) throw ReCaptchaException("YouTube asked for a captcha", request.url())
      return Response(
        response.code,
        response.message,
        response.headers.toMultimap(),
        response.body?.string(),
        response.request.url.toString()
      )
    }
  }

  companion object {
    const val USER_AGENT = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0"
  }
}
