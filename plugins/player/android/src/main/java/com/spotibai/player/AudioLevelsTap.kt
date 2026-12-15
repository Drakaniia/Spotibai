package com.spotibai.player

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.audio.TeeAudioProcessor
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.log10
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Audio sink tapped into Media3's TeeAudioProcessor. Extracts 12 un-tilted log-spaced
 * band levels (dBFS) and RMS per 1024-frame slice, stamped with the song position.
 * Only analyzes PCM while takeSlices() has been polled within the last 1.2 seconds.
 */
@OptIn(UnstableApi::class)
internal object AudioLevelsTap : TeeAudioProcessor.AudioBufferSink {
    private const val SLICE_FRAMES = 1024
    private const val FFT_MAIN = 1024
    private const val FFT_BASS = 4096
    private const val BANDS = 12
    private const val MAX_SLICES = 256
    private const val ACTIVE_TTL_NS = 1_200_000_000L

    private val EDGES = floatArrayOf(
        35f, 58f, 97f, 162f, 270f, 450f, 750f, 1250f, 2080f, 3470f, 5780f, 9630f, 16000f
    )

    data class Slice(
        val startMs: Long,
        val rate: Int,
        val rms: Float,
        val db: FloatArray,
    )

    private val activeUntilNs = AtomicLong(0L)
    private val queueLock = Any()
    private val queue = ArrayDeque<Slice>(MAX_SLICES)

    @Volatile
    private var pendingPositionMs: Long? = null

    @Volatile
    private var pendingAtNs = 0L

    private var rate = 0
    private var channels = 0
    private var encoding = C.ENCODING_INVALID
    private var sliceStartUs = 0.0
    private var awaitingAnchor = true
    private var skippedUs = 0.0

    private val sliceBuf = FloatArray(SLICE_FRAMES)
    private val ring = FloatArray(FFT_BASS)
    private var ringPos = 0
    private var ringFill = 0
    private var sum = 0.0
    private var count = 0

    private val fftMain = Fft(FFT_MAIN)
    private val fftBass = Fft(FFT_BASS)
    private val mainBins = IntArray(BANDS * 2)
    private val bassBins = IntArray(BANDS * 2)

    fun notePosition(positionMs: Long) {
        pendingPositionMs = positionMs.coerceAtLeast(0L)
        pendingAtNs = System.nanoTime()
    }

    fun takeSlices(): List<Slice> {
        activeUntilNs.set(System.nanoTime() + ACTIVE_TTL_NS)
        synchronized(queueLock) {
            if (queue.isEmpty()) return emptyList()
            val out = ArrayList<Slice>(queue.size)
            while (queue.isNotEmpty()) {
                out.add(queue.removeFirst())
            }
            return out
        }
    }

    private fun isActive(): Boolean = System.nanoTime() <= activeUntilNs.get()

    override fun flush(sampleRateHz: Int, channelCount: Int, encoding: Int) {
        if (sampleRateHz <= 0 || channelCount <= 0) return
        if (sampleRateHz != rate) {
            rate = sampleRateHz
            buildBins(FFT_MAIN, mainBins)
            buildBins(FFT_BASS, bassBins)
        }
        channels = channelCount
        this.encoding = encoding
        sum = 0.0
        count = 0
        ringPos = 0
        ringFill = 0
        sliceStartUs = 0.0
        skippedUs = 0.0
        awaitingAnchor = true
        synchronized(queueLock) {
            queue.clear()
        }

        val pending = pendingPositionMs
        pendingPositionMs = null
        if (pending != null && System.nanoTime() - pendingAtNs <= 2_000_000_000L) {
            sliceStartUs = pending * 1_000.0
            awaitingAnchor = false
        }
    }

    private fun bytesPerSample(enc: Int): Int = when (enc) {
        C.ENCODING_PCM_8BIT -> 1
        C.ENCODING_PCM_16BIT -> 2
        C.ENCODING_PCM_24BIT -> 3
        C.ENCODING_PCM_32BIT, C.ENCODING_PCM_FLOAT -> 4
        else -> 0
    }

    override fun handleBuffer(buffer: ByteBuffer) {
        if (rate <= 0 || channels <= 0) return
        val sampleBytes = bytesPerSample(encoding)
        if (sampleBytes == 0) return
        val view = buffer.duplicate().order(ByteOrder.LITTLE_ENDIAN)
        val ch = channels
        val frames = view.remaining() / (sampleBytes * ch)
        if (frames <= 0) return

        // Only anchor once after flush so late main-thread callbacks cannot push sliceStartUs backwards.
        if (awaitingAnchor) {
            val pending = pendingPositionMs
            if (pending != null) {
                pendingPositionMs = null
                if (System.nanoTime() - pendingAtNs <= 2_000_000_000L) {
                    sliceStartUs = pending * 1_000.0 + skippedUs
                    awaitingAnchor = false
                }
            } else if (skippedUs > 300_000.0) {
                sliceStartUs = skippedUs
                awaitingAnchor = false
            }
        }

        val bufUs = frames * 1_000_000.0 / rate
        if (awaitingAnchor) {
            // Wait for the anchor note rather than stamping buffers against a stale position.
            skippedUs += bufUs
            return
        }
        if (!isActive()) {
            // Keep sliceStartUs advancing while idle so resuming polling stays aligned with playback.
            sliceStartUs += bufUs
            sum = 0.0
            count = 0
            ringFill = 0
            ringPos = 0
            return
        }

        when (encoding) {
            C.ENCODING_PCM_16BIT -> {
                val frameBytes = 2 * ch
                val frames = view.remaining() / frameBytes
                for (f in 0 until frames) {
                    var mono = 0f
                    for (c in 0 until ch) {
                        mono += view.getShort() / 32768f
                    }
                    add(mono / ch)
                }
            }
            C.ENCODING_PCM_FLOAT -> {
                val frameBytes = 4 * ch
                val frames = view.remaining() / frameBytes
                for (f in 0 until frames) {
                    var mono = 0f
                    for (c in 0 until ch) {
                        mono += view.getFloat()
                    }
                    add(mono / ch)
                }
            }
            C.ENCODING_PCM_24BIT -> {
                val frameBytes = 3 * ch
                val frames = view.remaining() / frameBytes
                for (f in 0 until frames) {
                    var mono = 0f
                    for (c in 0 until ch) {
                        val b0 = view.get().toInt() and 0xFF
                        val b1 = view.get().toInt() and 0xFF
                        val b2 = view.get().toInt()
                        val sample = (b2 shl 16) or (b1 shl 8) or b0
                        mono += sample / 8_388_608f
                    }
                    add(mono / ch)
                }
            }
            C.ENCODING_PCM_32BIT -> {
                val frameBytes = 4 * ch
                val frames = view.remaining() / frameBytes
                for (f in 0 until frames) {
                    var mono = 0f
                    for (c in 0 until ch) {
                        mono += (view.getInt() / 2_147_483_648.0).toFloat()
                    }
                    add(mono / ch)
                }
            }
            C.ENCODING_PCM_8BIT -> {
                val frames = view.remaining() / ch
                for (f in 0 until frames) {
                    var mono = 0f
                    for (c in 0 until ch) {
                        val u = view.get().toInt() and 0xFF
                        mono += (u - 128) / 128f
                    }
                    add(mono / ch)
                }
            }
        }
    }

    private fun buildBins(nfft: Int, out: IntArray) {
        val binHz = rate.toFloat() / nfft
        val maxBin = nfft / 2
        for (b in 0 until BANDS) {
            val lo = Math.round(EDGES[b] / binHz).coerceIn(1, maxBin)
            val hi = Math.round(EDGES[b + 1] / binHz).coerceIn(lo, maxBin)
            out[b * 2] = lo
            out[b * 2 + 1] = hi
        }
    }

    private fun add(mono: Float) {
        sliceBuf[count] = mono
        ring[ringPos] = mono
        ringPos = (ringPos + 1) % FFT_BASS
        if (ringFill < FFT_BASS) ringFill++
        sum += mono * mono
        count++
        if (count >= SLICE_FRAMES) {
            pushSlice(
                startMs = (sliceStartUs / 1_000.0).toLong(),
                rms = sqrt(sum / count).toFloat(),
            )
            sliceStartUs += count * 1_000_000.0 / rate
            sum = 0.0
            count = 0
        }
    }

    private fun bandMean(mags: FloatArray, bins: IntArray, b: Int): Float {
        val lo = bins[b * 2]
        val hi = bins[b * 2 + 1]
        var s = 0f
        for (k in lo..hi) s += mags[k]
        return s / (hi - lo + 1)
    }

    private fun pushSlice(startMs: Long, rms: Float) {
        fftMain.run(sliceBuf, 0)
        val haveBass = ringFill >= FFT_BASS
        if (haveBass) fftBass.run(ring, ringPos)

        val db = FloatArray(BANDS)
        for (b in 0 until BANDS) {
            val main = bandMean(fftMain.mags, mainBins, b) * (4f / FFT_MAIN)
            val m = when {
                b <= 2 && haveBass -> bandMean(fftBass.mags, bassBins, b) * (4f / FFT_BASS)
                b == 3 && haveBass -> maxOf(main, bandMean(fftBass.mags, bassBins, b) * (4f / FFT_BASS))
                else -> main
            }
            db[b] = 20f * log10(m + 1e-7f)
        }

        val slice = Slice(startMs = startMs, rate = rate, rms = rms, db = db)
        synchronized(queueLock) {
            while (queue.size >= MAX_SLICES) {
                queue.removeFirst()
            }
            queue.addLast(slice)
        }
    }
}

private class Fft(private val size: Int) {
    private val rev = IntArray(size)
    private val win = FloatArray(size)
    private val re = FloatArray(size)
    private val im = FloatArray(size)
    private val cosT = FloatArray(size / 2)
    private val sinT = FloatArray(size / 2)
    val mags = FloatArray(size / 2 + 1)

    init {
        var bits = 0
        var n = size
        while (n > 1) {
            n = n shr 1
            bits++
        }
        for (i in 0 until size) {
            var r = 0
            var x = i
            repeat(bits) {
                r = (r shl 1) or (x and 1)
                x = x shr 1
            }
            rev[i] = r
            win[i] = (0.5 - 0.5 * cos(2.0 * PI * i / (size - 1))).toFloat()
        }
        for (i in 0 until size / 2) {
            val a = -2.0 * PI * i / size
            cosT[i] = cos(a).toFloat()
            sinT[i] = sin(a).toFloat()
        }
    }

    fun run(src: FloatArray, start: Int) {
        for (i in 0 until size) {
            val j = rev[i]
            re[j] = src[(start + i) % size] * win[i]
            im[j] = 0f
        }
        var len = 2
        while (len <= size) {
            val half = len / 2
            val step = size / len
            var base = 0
            while (base < size) {
                var j = 0
                while (j < half) {
                    val wr = cosT[j * step]
                    val wi = sinT[j * step]
                    val a = base + j
                    val b = a + half
                    val xr = re[b] * wr - im[b] * wi
                    val xi = re[b] * wi + im[b] * wr
                    re[b] = re[a] - xr
                    im[b] = im[a] - xi
                    re[a] += xr
                    im[a] += xi
                    j++
                }
                base += len
            }
            len = len shl 1
        }
        for (k in 0..size / 2) mags[k] = sqrt(re[k] * re[k] + im[k] * im[k])
    }
}
