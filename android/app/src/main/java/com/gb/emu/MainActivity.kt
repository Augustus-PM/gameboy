package com.gb.emu

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.media.AudioFormat
import android.media.AudioTrack
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.widget.Toast
import java.io.File
import java.util.zip.CRC32

private const val SAMPLE_RATE = 48000
private const val ROM = 0x100

object Core {
    init { System.loadLibrary("gb_android") }

    external fun create(rom: ByteArray, save: ByteArray, sampleRate: Int): Long // geçersiz ROM'da 0
    external fun runFrame(handle: Long, buttons: Int, pixels: IntArray, audio: ShortArray): Int // ses örneği sayısı
    external fun saveData(handle: Long): ByteArray
    external fun destroy(handle: Long)
}

class MainActivity : Activity() {
    private val track by lazy {
        val format = AudioFormat.Builder()
            .setSampleRate(SAMPLE_RATE)
            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
            .build()
        val min = AudioTrack.getMinBufferSize(
            SAMPLE_RATE, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT
        )
        AudioTrack.Builder()
            .setAudioFormat(format)
            .setBufferSizeInBytes(maxOf(min, SAMPLE_RATE * 4 * 60 / 1000))
            .build()
    }
    private lateinit var screen: ScreenView
    private lateinit var thread: Thread
    private var save = File("")
    private var handle = 0L
    @Volatile private var running = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        screen = ScreenView(this)
        screen.keepScreenOn = true
        setContentView(screen)
        window.insetsController?.hide(WindowInsets.Type.systemBars())
        // Android 11'in varsayılan davranışı, gizlenen çubukları ilk dokunuşta geri getirir.
        window.insetsController?.systemBarsBehavior =
            WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }

    override fun onResume() {
        super.onResume()
        running = handle != 0L
        track.play()
        thread = Thread {
            val audio = ShortArray(2048)
            while (running) {
                val count = Core.runFrame(handle, screen.buttons, screen.pixels, audio)
                screen.postInvalidate()
                track.write(audio, 0, count)
            }
        }
        thread.start()
    }

    override fun onPause() {
        super.onPause()
        running = false
        thread.join()
        track.pause()
        if (handle != 0L) save.writeBytes(Core.saveData(handle))
    }

    override fun onDestroy() {
        super.onDestroy()
        if (handle != 0L) Core.destroy(handle)
        track.release()
    }

    fun pickRom() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
        startActivityForResult(intent.setType("*/*"), 0)
    }

    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        val rom = contentResolver.openInputStream(data?.data ?: return)!!.use { it.readBytes() }
        save = File(filesDir, "%08x.sav".format(CRC32().apply { update(rom) }.value))
        if (handle != 0L) Core.destroy(handle)
        handle = Core.create(rom, if (save.exists()) save.readBytes() else ByteArray(0), SAMPLE_RATE)
        if (handle == 0L) Toast.makeText(this, "ROM açılamadı", Toast.LENGTH_SHORT).show()
    }
}

private class Key(val bit: Int, val label: String, val rect: RectF)

class ScreenView(private val activity: MainActivity) : View(activity) {
    val pixels = IntArray(160 * 144)
    @Volatile var buttons = 0
    private val bitmap = Bitmap.createBitmap(160, 144, Bitmap.Config.ARGB_8888)
    private val paint = Paint().apply { isFilterBitmap = false; textAlign = Paint.Align.CENTER }
    private val image = Rect()
    private var keys = listOf<Key>()

    override fun onSizeChanged(w: Int, h: Int, oldW: Int, oldH: Int) {
        val scale = minOf(w / 160, h / 288)
        val left = (w - 160 * scale) / 2
        val top = h * 8 / 100
        image.set(left, top, left + 160 * scale, top + 144 * scale)
        val u = w / 9f
        val pad = (image.bottom + h) / 2 - 2 * u
        val row = h - 1.6f * u
        fun key(bit: Int, label: String, x: Float, y: Float, width: Float, height: Float) =
            Key(bit, label, RectF(x * u, y, (x + width) * u, y + height * u))
        keys = listOf(
            key(0x04, "▲", 0.5f, pad, 3f, 1f),
            key(0x08, "▼", 0.5f, pad + 2 * u, 3f, 1f),
            key(0x02, "◀", 0.5f, pad, 1f, 3f),
            key(0x01, "▶", 2.5f, pad, 1f, 3f),
            key(0x10, "A", 6.8f, pad, 1.7f, 1.7f),
            key(0x20, "B", 4.8f, pad + 0.8f * u, 1.7f, 1.7f),
            key(0x40, "SELECT", 0.45f, row, 2.4f, 0.8f),
            key(0x80, "START", 3.3f, row, 2.4f, 0.8f),
            key(ROM, "ROM", 6.15f, row, 2.4f, 0.8f),
        )
        paint.textSize = u / 2
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(Color.BLACK)
        bitmap.setPixels(pixels, 0, 160, 0, 0, 160, 144)
        canvas.drawBitmap(bitmap, null, image, paint)
        for (key in keys) {
            paint.color = Color.DKGRAY
            canvas.drawRect(key.rect, paint)
            paint.color = Color.WHITE
            canvas.drawText(key.label, key.rect.centerX(), key.rect.centerY() + paint.textSize / 3, paint)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val action = event.actionMasked
        var mask = 0
        if (action != MotionEvent.ACTION_UP && action != MotionEvent.ACTION_CANCEL) {
            for (i in 0 until event.pointerCount) {
                if (action == MotionEvent.ACTION_POINTER_UP && i == event.actionIndex) continue
                for (key in keys) {
                    if (key.rect.contains(event.getX(i), event.getY(i))) mask = mask or key.bit
                }
            }
        }
        if (mask and ROM != 0 && buttons and ROM == 0) activity.pickRom()
        buttons = mask
        return true
    }
}
