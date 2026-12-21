// AET-153. Offline macOS diagnostics on the fixed M4 corpus. No output unit.
#include <AudioToolbox/AudioToolbox.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

// Keep the failing operation and native status. All owned references are
// local to one file and released in reverse order at the common exit.
#define CHECK(expr) do { OSStatus status = (expr); if (status) { \
    printf("error=%s status=%d\n", #expr, status); goto done; } } while (0)

static bool midi(CFURLRef url) {
    MusicSequence sequence = NULL;
    MusicEventIterator events = NULL;
    bool ok = false;
    CHECK(NewMusicSequence(&sequence));
    CHECK(MusicSequenceFileLoad(sequence, url, kMusicSequenceFile_MIDIType, 0));
    UInt32 count;
    CHECK(MusicSequenceGetTrackCount(sequence, &count));
    printf("tracks=%u\n", count);
    if (count != 1) goto done;
    MusicTrack track;
    CHECK(MusicSequenceGetIndTrack(sequence, 0, &track));
    CHECK(NewMusicEventIterator(track, &events));
    const UInt8 notes[] = {69, 72, 76, 81};
    size_t i = 0;
    for (;;) {
        Boolean more;
        CHECK(MusicEventIteratorHasCurrentEvent(events, &more));
        if (!more) break;
        MusicTimeStamp start;
        MusicEventType type;
        const void *bytes;
        UInt32 size;
        CHECK(MusicEventIteratorGetEventInfo(events, &start, &type, &bytes, &size));
        if (type == kMusicEventType_MIDINoteMessage) {
            if (!bytes || size != sizeof(MIDINoteMessage) || i >= sizeof notes) goto done;
            // Iterator owns the event bytes up to the next advance.
            MIDINoteMessage note;
            memcpy(&note, bytes, size);
            Float64 seconds, end;
            MusicTimeStamp beat;
            CHECK(MusicSequenceGetSecondsForBeats(sequence, start, &seconds));
            CHECK(MusicSequenceGetSecondsForBeats(sequence, start + note.duration, &end));
            CHECK(MusicSequenceGetBeatsForSeconds(sequence, i * 0.5, &beat));
            printf("note=%u beat=%.5f time=%.5f end=%.5f\n", note.note, start, seconds, end);
            if (note.channel || note.note != notes[i] || note.velocity != 64 ||
                !(fabs(seconds - 0.5 * i) < 1e-6 && fabs(end - seconds - 0.5) < 1e-6 &&
                  fabs(beat - start) < 1e-6)) goto done;
            i++;
        }
        CHECK(MusicEventIteratorNextEvent(events));
    }
    ok = i == sizeof notes;
done:
    if (events && DisposeMusicEventIterator(events)) ok = false;
    if (sequence && DisposeMusicSequence(sequence)) ok = false;
    return ok;
}

static bool audio(CFURLRef url) {
    ExtAudioFileRef file = NULL;
    bool ok = false;
    CHECK(ExtAudioFileOpenURL(url, &file));
    AudioStreamBasicDescription source;
    UInt32 size = sizeof source;
    CHECK(ExtAudioFileGetProperty(file, kExtAudioFileProperty_FileDataFormat, &size, &source));
    printf("rate=%.0f channels=%u format=%08x\n", source.mSampleRate,
           source.mChannelsPerFrame, source.mFormatID);
    if (source.mSampleRate != 48000 || source.mChannelsPerFrame != 2) goto done;
    // Match the file rate. Seek and tell operate on source frames.
    AudioStreamBasicDescription pcm = {
        .mSampleRate = source.mSampleRate, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagsNativeFloatPacked, .mBytesPerPacket = 8,
        .mFramesPerPacket = 1, .mBytesPerFrame = 8, .mChannelsPerFrame = 2,
        .mBitsPerChannel = 32
    };
    CHECK(ExtAudioFileSetProperty(file, kExtAudioFileProperty_ClientDataFormat, sizeof pcm, &pcm));
    enum { window = 6000 };
    Float32 frames[window][2];
    AudioBufferList list = {1, {{2, sizeof frames, frames}}};
    UInt32 total = 0;
    while (total < 144000) {
        UInt32 n = window;
        list.mBuffers[0].mDataByteSize = sizeof frames;
        CHECK(ExtAudioFileRead(file, &n, &list));
        if (n == 0) break;
        total += n;
    }
    printf("frames=%u\n", total);
    if (total < 91200 || total > 100800) goto done;

    const int order[] = {2, 0, 3, 1};
    const double pitches[] = {440, 523.25, 659.26, 880};
    for (int i = 0; i < 4; i++) {
        SInt64 target = order[i] * 24000 + window;
        SInt64 before, after;
        CHECK(ExtAudioFileSeek(file, target));
        CHECK(ExtAudioFileTell(file, &before));
        UInt32 n = window;
        list.mBuffers[0].mDataByteSize = sizeof frames;
        CHECK(ExtAudioFileRead(file, &n, &list));
        CHECK(ExtAudioFileTell(file, &after));
        if (n != window) goto done;
        int crossings = 0;
        for (UInt32 f = 1; f < n; f++)
            if (frames[f - 1][0] < 0 && frames[f][0] >= 0) crossings++;
        double pitch = crossings * source.mSampleRate / n;
        printf("seek=%lld before=%lld after=%lld hz=%.0f\n", target, before, after, pitch);
        if (before != target || after != target + n || fabs(pitch - pitches[order[i]]) > 20) goto done;
    }
    ok = true;
done:
    if (file && ExtAudioFileDispose(file)) ok = false;
    return ok;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const char *ext = strrchr(argv[1], '.');
    if (!ext) return 2;
    CFURLRef url = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8 *)argv[1],
                                                           strlen(argv[1]), false);
    if (!url) return 2;
    bool ok = strcmp(ext, ".mid") == 0 ? midi(url) : audio(url);
    CFRelease(url);
    return ok ? 0 : 1;
}
