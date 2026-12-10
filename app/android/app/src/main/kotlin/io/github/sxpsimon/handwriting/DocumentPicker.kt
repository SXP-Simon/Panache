package io.github.sxpsimon.handwriting

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/** Explicit fallback for a provider that file_picker could not cache. */
internal class DocumentPicker(private val activity: Activity, messenger: BinaryMessenger) {
    private class Request(val result: MethodChannel.Result, val code: Int) {
        val cancellation = CancellationSignal()
        val stream = AtomicReference<java.io.InputStream?>(null)
        var reading = false
    }

    private val channel = MethodChannel(messenger, "io.github.sxpsimon.panache/documents")
    private val worker = Executors.newSingleThreadExecutor()
    private val ui = Handler(Looper.getMainLooper())
    private var pending: Request? = null
    private var closed = false

    init {
        channel.setMethodCallHandler { call, result ->
            if (call.method == "pick") pick(result) else result.notImplemented()
        }
    }

    private fun pick(result: MethodChannel.Result) {
        if (closed) {
            result.error("document_picker_unavailable", "Activity detached", null)
            return
        }
        if (pending != null) {
            result.error("document_picker_busy", "A document request is already open", null)
            return
        }
        val request = Request(result, NEXT_CODE.getAndIncrement() and 0xffff)
        pending = request
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(Intent.EXTRA_MIME_TYPES, MIME_EXTENSIONS.keys.toTypedArray())
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, false)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        try {
            @Suppress("DEPRECATION")
            activity.startActivityForResult(intent, request.code)
        } catch (_: Exception) {
            fail(request, "document_picker_unavailable")
        }
    }

    fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        val request = pending ?: return false
        if (request.code != requestCode) return false
        if (request.reading) return true
        if (resultCode == Activity.RESULT_CANCELED) {
            pending = null
            request.result.success(null)
            return true
        }
        val uri = data?.data
        if (resultCode != Activity.RESULT_OK || uri == null || uri.scheme != "content") {
            fail(request, "document_unreadable")
            return true
        }
        request.reading = true
        worker.execute {
            try {
                val file = read(uri, request)
                ui.post {
                    if (pending === request && !closed) {
                        pending = null
                        request.result.success(file)
                    }
                }
            } catch (_: DocumentBytes.TooLarge) {
                ui.post { fail(request, "document_too_large") }
            } catch (_: UnsupportedDocument) {
                ui.post { fail(request, "document_type_unsupported") }
            } catch (_: Exception) {
                ui.post { fail(request, "document_unreadable") }
            }
        }
        return true
    }

    private fun read(uri: Uri, request: Request): Map<String, Any> {
        val cancellation = request.cancellation
        val resolver = activity.applicationContext.contentResolver
        var name: String? = null
        var size = -1L
        try {
            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null, null, null, cancellation)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (nameIndex >= 0 && !cursor.isNull(nameIndex)) name = cursor.getString(nameIndex)
                    if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) size = cursor.getLong(sizeIndex)
                }
            }
        } catch (_: IllegalArgumentException) {
            // Some providers support a stream but not the requested metadata columns.
        } catch (_: UnsupportedOperationException) {
            // MIME fallback and the actual byte limit still apply without a query.
        }
        if (size > DocumentBytes.MAX_BYTES) throw DocumentBytes.TooLarge()
        // A provider display name is a label, never a local filesystem path.
        var safeName = name?.substringAfterLast('/')?.substringAfterLast('\\')
            ?.filter { !it.isISOControl() }?.trim().orEmpty()
        val extension = safeName.substringAfterLast('.', "").lowercase(Locale.ROOT)
        if (extension !in MIME_EXTENSIONS.values) {
            val mimeExtension = MIME_EXTENSIONS[resolver.getType(uri)]
                ?: throw UnsupportedDocument()
            safeName = "${safeName.ifEmpty { "document" }}.$mimeExtension"
        }
        cancellation.throwIfCanceled()
        val bytes = resolver.openAssetFileDescriptor(uri, "r", cancellation)?.use { descriptor ->
            descriptor.createInputStream().use { stream ->
                request.stream.set(stream)
                try {
                    cancellation.throwIfCanceled()
                    DocumentBytes.read(stream, size)
                } finally {
                    request.stream.compareAndSet(stream, null)
                }
            }
        } ?: throw java.io.IOException("Provider returned no document stream")
        cancellation.throwIfCanceled()
        return mapOf("name" to safeName, "bytes" to bytes)
    }

    private fun fail(request: Request, code: String) {
        if (pending !== request || closed) return
        pending = null
        request.result.error(code, "Unable to open selected document", null)
    }

    fun close() {
        if (closed) return
        closed = true
        channel.setMethodCallHandler(null)
        val request = pending
        pending = null
        request?.result?.error("document_picker_unavailable", "Activity detached", null)
        worker.shutdownNow()
        // Provider cancellation can involve binder I/O; do not block the UI thread.
        if (request != null) Thread {
            try {
                request.cancellation.cancel()
            } finally {
                try { request.stream.getAndSet(null)?.close() } catch (_: Exception) {}
            }
        }.start()
    }

    private class UnsupportedDocument : Exception()

    companion object {
        private val NEXT_CODE = AtomicInteger(23000)
        private val MIME_EXTENSIONS = linkedMapOf(
            "text/plain" to "txt",
            "application/pdf" to "pdf",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" to "docx",
            "application/msword" to "doc",
            "application/rtf" to "rtf",
            "text/rtf" to "rtf",
        )
    }
}
