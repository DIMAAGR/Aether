package dev.aether.probes.extractor;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.res.AssetFileDescriptor;
import android.media.MediaExtractor;
import android.media.MediaFormat;
import android.os.Bundle;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.security.MessageDigest;

/** Read the own, bounded Vorbis assets through the SDK without a decoder. */
public final class ExtractorProbe extends Instrumentation {
    private static final String[] FILES = {
        "notes.ogg", "Effect_Tick.ogg", "KeypressDelete.ogg", "KeypressInvalid.ogg",
        "KeypressReturn.ogg", "KeypressSpacebar.ogg", "KeypressStandard.ogg"
    };
    private static final int PREFIX = 31;
    private static final int SUFFIX = 47;

    @Override public void onCreate(Bundle arguments) {
        start();
    }

    private static String hash(byte[] bytes, int size) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        digest.update(bytes, 0, size);
        StringBuilder result = new StringBuilder(64);
        for (byte value : digest.digest()) {
            result.append(String.format(java.util.Locale.ROOT, "%02x", value & 0xff));
        }
        return result.toString();
    }

    private static String csd(MediaFormat format, String key) throws Exception {
        ByteBuffer buffer = format.getByteBuffer(key).duplicate();
        byte[] bytes = new byte[buffer.remaining()];
        buffer.get(bytes);
        return bytes.length + "|" + hash(bytes, bytes.length);
    }

    private static String sample(MediaExtractor extractor, ByteBuffer buffer) throws Exception {
        long size = extractor.getSampleSize();
        long time = extractor.getSampleTime();
        int flags = extractor.getSampleFlags();
        if (size < 4 || size > buffer.capacity() || extractor.getSampleTrackIndex() != 0) {
            throw new IllegalStateException("sample outside fixed fixture");
        }
        buffer.clear();
        if (extractor.readSampleData(buffer, 0) != size) {
            throw new IllegalStateException("sample length changed");
        }
        buffer.position(0);
        byte[] bytes = new byte[(int) size];
        buffer.get(bytes);
        int rawSize = bytes.length - Integer.BYTES;
        int valid = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).getInt(rawSize);
        return rawSize + "|" + time + "|" + flags + "|" + valid + "|" + hash(bytes, rawSize);
    }

    private void inspect(String name, StringBuilder report) throws Exception {
        try (AssetFileDescriptor asset = getTargetContext().getAssets().openFd(name + ".slice")) {
            long length = asset.getLength() - PREFIX - SUFFIX;
            if (length <= 0 || length > 65536) {
                throw new IllegalStateException("unexpected fixture extent");
            }
            long start = asset.getStartOffset() + PREFIX;
            MediaExtractor extractor = new MediaExtractor();
            try {
                extractor.setDataSource(asset.getFileDescriptor(), start, length);
                if (extractor.getTrackCount() != 1) {
                    throw new IllegalStateException("unexpected track count");
                }
                MediaFormat format = extractor.getTrackFormat(0);
                long duration = format.getLong(MediaFormat.KEY_DURATION);
                report.append("file|").append(name).append('|').append(length).append('|')
                        .append(format.getString(MediaFormat.KEY_MIME)).append('|')
                        .append(format.getInteger(MediaFormat.KEY_SAMPLE_RATE)).append('|')
                        .append(format.getInteger(MediaFormat.KEY_CHANNEL_COUNT)).append('|')
                        .append(duration).append('|').append(csd(format, "csd-0")).append('|')
                        .append(csd(format, "csd-1")).append('\n');
                extractor.selectTrack(0);
                ByteBuffer buffer = ByteBuffer.allocateDirect(65536);
                int index = 0;
                while (extractor.getSampleTrackIndex() >= 0) {
                    if (index >= 256) {
                        throw new IllegalStateException("sample count exceeds fixture bound");
                    }
                    report.append("packet|").append(name).append('|').append(index++).append('|')
                            .append(sample(extractor, buffer)).append('\n');
                    extractor.advance();
                }
                buffer.clear();
                report.append("eof|").append(name).append('|').append(extractor.getSampleSize())
                        .append('|').append(extractor.getSampleTime()).append('|')
                        .append(extractor.getSampleTrackIndex()).append('|')
                        .append(extractor.readSampleData(buffer, 0)).append('\n');
                for (long requested : new long[]{0, duration / 2, duration - 1}) {
                    extractor.seekTo(requested, MediaExtractor.SEEK_TO_PREVIOUS_SYNC);
                    report.append("seek|").append(name).append('|').append(requested).append('|')
                            .append(sample(extractor, buffer)).append('\n');
                }
            } finally {
                extractor.release();
            }
            MediaExtractor truncated = new MediaExtractor();
            try {
                truncated.setDataSource(asset.getFileDescriptor(), start, 4);
                report.append("short|").append(name).append('|').append(truncated.getTrackCount())
                        .append('|').append(truncated.getSampleTrackIndex()).append('|')
                        .append(truncated.getSampleSize()).append('\n');
            } finally {
                truncated.release();
            }
            MediaExtractor noMagic = new MediaExtractor();
            try {
                noMagic.setDataSource(asset.getFileDescriptor(), start, 3);
                throw new IllegalStateException("three-byte Ogg opened");
            } catch (IOException expected) {
                report.append("noMagic|").append(name).append("|IOException\n");
            } finally {
                noMagic.release();
            }
        }
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        StringBuilder report = new StringBuilder();
        boolean passed = true;
        for (String name : FILES) {
            try {
                inspect(name, report);
            } catch (Exception failure) {
                passed = false;
                report.append("failure|").append(name).append('|').append(failure).append('\n');
            }
        }
        result.putString("extractor", report.append("done|7").toString());
        finish(passed ? Activity.RESULT_OK : Activity.RESULT_CANCELED, result);
    }
}
