package dev.aether.probes.codec;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Context;
import android.content.res.AssetFileDescriptor;
import android.media.AudioFormat;
import android.media.MediaCodec;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/** Exercise the own bounded Ogg samples without rendering or opening an audio device. */
public final class CodecProbe extends Instrumentation {
    private static final String PACKAGE = "dev.aether.probes.codec";
    private static final String COMPONENT = "c2.android.vorbis.decoder";
    private static final String[] FILES = {
        "notes.ogg", "Effect_Tick.ogg", "KeypressDelete.ogg", "KeypressInvalid.ogg",
        "KeypressReturn.ogg", "KeypressSpacebar.ogg", "KeypressStandard.ogg"
    };
    private static final int PREFIX = 31, SUFFIX = 47, LIMIT = 1024 * 1024;

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        start();
    }

    private static void require(boolean condition, String label) {
        if (!condition) throw new IllegalStateException(label);
    }

    private static String hex(byte[] bytes) {
        StringBuilder result = new StringBuilder(64);
        for (byte value : bytes) result.append(String.format(Locale.ROOT, "%02x", value & 0xff));
        return result.toString();
    }

    private static String decode(MediaExtractor extractor, MediaCodec codec, int rate, int channels,
                                 FileOutputStream file) throws Exception {
        MessageDigest pcm = MessageDigest.getInstance("SHA-256");
        MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
        Set<Long> timestamps = new HashSet<>();
        boolean inputEos = false, outputEos = false;
        int packets = 0, bytes = 0;
        long first = -1, last = -1, inputTime = -1;
        long deadline = SystemClock.elapsedRealtime() + 8000;
        while (!outputEos) {
            require(SystemClock.elapsedRealtime() < deadline, "decoder deadline");
            if (!inputEos) {
                int index = codec.dequeueInputBuffer(10000);
                if (index >= 0) {
                    ByteBuffer input = codec.getInputBuffer(index);
                    require(input != null, "input buffer");
                    input.clear();
                    long size = extractor.getSampleSize();
                    if (size < 0) {
                        require(extractor.getSampleTrackIndex() == -1 && extractor.getSampleTime() == -1,
                                "extractor EOF");
                        codec.queueInputBuffer(index, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
                        inputEos = true;
                    } else {
                        require(size >= 4 && size <= input.capacity() && packets < 256
                                && extractor.getSampleTrackIndex() == 0, "bounded packet");
                        long stamp = extractor.getSampleTime();
                        require(stamp >= 0 && stamp >= inputTime && extractor.readSampleData(input, 0) == size,
                                "input packet/time");
                        timestamps.add(stamp);
                        inputTime = stamp;
                        codec.queueInputBuffer(index, 0, (int) size, stamp, 0);
                        packets++;
                        extractor.advance();
                    }
                }
            }
            int index = codec.dequeueOutputBuffer(info, 10000);
            if (index < 0) {
                require(index == MediaCodec.INFO_TRY_AGAIN_LATER || index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED
                        || index == MediaCodec.INFO_OUTPUT_BUFFERS_CHANGED, "unexpected output status");
                continue;
            }
            try {
                if (info.size > 0) {
                    MediaFormat format = codec.getOutputFormat(index);
                    require(format.getInteger(MediaFormat.KEY_SAMPLE_RATE) == rate
                            && format.getInteger(MediaFormat.KEY_CHANNEL_COUNT) == channels
                            && format.getInteger(MediaFormat.KEY_PCM_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
                            == AudioFormat.ENCODING_PCM_16BIT, "PCM format");
                    ByteBuffer output = codec.getOutputBuffer(index);
                    require(output != null && info.offset >= 0 && info.size <= LIMIT - bytes
                            && info.offset <= output.capacity() - info.size
                            && info.size % (channels * 2) == 0, "bounded PCM");
                    require(info.presentationTimeUs >= last && timestamps.contains(info.presentationTimeUs),
                            "PCM timestamp");
                    if (first < 0) first = info.presentationTimeUs;
                    last = info.presentationTimeUs;
                    ByteBuffer slice = output.duplicate();
                    slice.position(info.offset);
                    slice.limit(info.offset + info.size);
                    byte[] buffer = new byte[info.size];
                    slice.get(buffer);
                    pcm.update(buffer);
                    if (file != null) file.write(buffer);
                    bytes += info.size;
                }
                outputEos = (info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0;
            } finally {
                codec.releaseOutputBuffer(index, false);
            }
        }
        require(inputEos && packets > 0 && bytes > 0, "EOS and content");
        return rate + "|" + channels + "|2|" + packets + "|" + (bytes / (channels * 2)) + "|" + bytes
                + "|" + hex(pcm.digest()) + "|" + first + "|" + last + "|eos";
    }

    private void inspect(String name, StringBuilder report) throws Exception {
        try (AssetFileDescriptor asset = getTargetContext().getAssets().openFd(name + ".slice")) {
            long length = asset.getLength() - PREFIX - SUFFIX;
            require(length > 0 && length <= 65536, "asset extent");
            MediaExtractor extractor = new MediaExtractor();
            MediaCodec codec = null;
            boolean started = false;
            try {
                extractor.setDataSource(asset.getFileDescriptor(), asset.getStartOffset() + PREFIX, length);
                require(extractor.getTrackCount() == 1, "track count");
                MediaFormat format = extractor.getTrackFormat(0);
                require("audio/vorbis".equals(format.getString(MediaFormat.KEY_MIME)), "MIME");
                int rate = format.getInteger(MediaFormat.KEY_SAMPLE_RATE);
                int channels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT);
                require(rate > 0 && channels > 0 && channels <= 2, "track format");
                extractor.selectTrack(0);
                codec = MediaCodec.createByCodecName(COMPONENT);
                require(COMPONENT.equals(codec.getName()) && codec.getCodecInfo().isSoftwareOnly(), "codec identity");
                codec.configure(format, null, null, 0);
                codec.start();
                started = true;
                String first;
                try (FileOutputStream output = new FileOutputStream(new File(getTargetContext().getFilesDir(), name + ".pcm"))) {
                    first = decode(extractor, codec, rate, channels, output);
                }
                report.append("codec|").append(name).append("|0|").append(COMPONENT).append('|').append(first).append('\n');
                codec.flush();
                extractor.seekTo(0, MediaExtractor.SEEK_TO_PREVIOUS_SYNC);
                String second = decode(extractor, codec, rate, channels, null);
                report.append("codec|").append(name).append("|1|").append(COMPONENT).append('|').append(second).append('\n');
            } finally {
                try {
                    if (codec != null) {
                        try { if (started) codec.stop(); }
                        finally { codec.release(); }
                    }
                } finally {
                    extractor.release();
                }
            }
        }
    }

    @Override public void onStart() {
        Context context = getTargetContext();
        Bundle result = new Bundle();
        StringBuilder report = new StringBuilder();
        boolean passed = PACKAGE.equals(context.getPackageName()) && Process.myUid() == context.getApplicationInfo().uid;
        report.append("identity|").append(context.getPackageName()).append('|').append(Process.myPid())
                .append('|').append(Process.myUid()).append('|').append(context.getApplicationInfo().uid).append('\n');
        for (String name : FILES) {
            try { inspect(name, report); }
            catch (Exception error) {
                passed = false;
                report.append("failure|").append(name).append('|').append(error).append('\n');
            }
        }
        result.putString("codec", report.append("done|7").toString());
        finish(passed ? Activity.RESULT_OK : Activity.RESULT_CANCELED, result);
    }
}
