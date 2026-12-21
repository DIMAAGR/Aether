/* Offline bounded-FD AudioFile packet capability probe. No output APIs. */
#include <AudioToolbox/AudioToolbox.h>
#include <CommonCrypto/CommonDigest.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define MAX_INPUT_BYTES (16u * 1024u * 1024u)
#define MAX_PACKETS 65536u

typedef struct {
    int fd;
    int64_t origin;
    int64_t length;
    uint64_t calls;
    uint64_t bytes;
    uint64_t max_end;
    uint64_t clamped;
    uint64_t invalid;
} BoundedFile;

static OSStatus bounded_read(void *context, SInt64 position, UInt32 count,
                             void *buffer, UInt32 *actual) {
    BoundedFile *source = context;
    *actual = 0;
    source->calls++;
    if (position < 0 || position > source->length) {
        source->invalid++;
        return kAudioFilePositionError;
    }
    int64_t remaining = source->length - position;
    if (remaining < (int64_t)count) {
        count = (UInt32)remaining;
        source->clamped++;
    }
    while (*actual < count) {
        ssize_t n = pread(source->fd, (uint8_t *)buffer + *actual,
                          count - *actual, source->origin + position + *actual);
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) return kAudioFileUnspecifiedError;
        if (n == 0) break;
        *actual += (UInt32)n;
        source->bytes += (uint64_t)n;
        uint64_t end = (uint64_t)(position + *actual);
        if (end > source->max_end) source->max_end = end;
    }
    return noErr;
}

static SInt64 bounded_size(void *context) {
    return ((BoundedFile *)context)->length;
}

static bool parse_nonnegative(const char *text, int64_t *value) {
    if (text[0] == '-') return false;
    char *end;
    errno = 0;
    unsigned long long number = strtoull(text, &end, 10);
    if (errno || end == text || *end || number > INT64_MAX) return false;
    *value = (int64_t)number;
    return true;
}

static void print_hex(const uint8_t *bytes, size_t size) {
    for (size_t i = 0; i < size; i++) printf("%02x", bytes[i]);
}

static void fourcc(uint32_t value, char name[5]) {
    name[0] = (char)(value >> 24);
    name[1] = (char)(value >> 16);
    name[2] = (char)(value >> 8);
    name[3] = (char)value;
    name[4] = 0;
}

typedef struct {
    OSStatus status;
    UInt32 bytes;
    UInt32 packets;
    AudioStreamPacketDescription description;
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
} Packet;

static Packet read_packet(AudioFileID audio, SInt64 index,
                          uint8_t *buffer, UInt32 capacity) {
    Packet packet = {.bytes = capacity, .packets = 1};
    packet.status = AudioFileReadPacketData(audio, false, &packet.bytes,
        &packet.description, index, &packet.packets, buffer);
    if (packet.packets == 1 && packet.bytes <= capacity &&
        packet.description.mStartOffset >= 0 &&
        (uint64_t)packet.description.mStartOffset + packet.description.mDataByteSize <= packet.bytes) {
        CC_SHA256(buffer + packet.description.mStartOffset,
                  packet.description.mDataByteSize, packet.digest);
    }
    return packet;
}

static bool usable(Packet packet, UInt32 capacity) {
    return (packet.status == noErr || packet.status == kAudioFileEndOfFileError) &&
        packet.packets == 1 && packet.bytes <= capacity &&
        packet.description.mStartOffset >= 0 && packet.description.mDataByteSize > 0 &&
        (uint64_t)packet.description.mStartOffset + packet.description.mDataByteSize <= packet.bytes;
}

static void print_packet(AudioFileID audio, SInt64 index, Packet packet, const char *kind) {
    AudioFramePacketTranslation translation = {.mPacket = index};
    UInt32 size = sizeof(translation);
    OSStatus status = AudioFileGetProperty(audio, kAudioFilePropertyPacketToFrame, &size, &translation);
    printf("%s index=%lld status=%d packets=%u bytes=%u offset=%lld packet_bytes=%u frames=%u packet_to_frame_status=%d frame=%lld sha256=",
           kind, (long long)index, (int)packet.status, (unsigned)packet.packets,
           (unsigned)packet.bytes, (long long)packet.description.mStartOffset,
           (unsigned)packet.description.mDataByteSize, (unsigned)packet.description.mVariableFramesInPacket,
           (int)status, (long long)translation.mFrame);
    print_hex(packet.digest, sizeof(packet.digest));
    putchar('\n');
}

typedef struct {
    AudioFileID audio;
    uint8_t *buffer;
    UInt32 capacity;
    UInt32 channels;
    UInt64 count;
    UInt64 next;
    AudioStreamPacketDescription description;
} ConverterInput;

static OSStatus converter_packet(AudioConverterRef converter, UInt32 *packets,
                                 AudioBufferList *data,
                                 AudioStreamPacketDescription **description,
                                 void *context) {
    (void)converter;
    ConverterInput *input = context;
    if (*packets == 0 || input->next == input->count) {
        *packets = 0;
        data->mNumberBuffers = 1;
        data->mBuffers[0].mDataByteSize = 0;
        data->mBuffers[0].mData = NULL;
        return noErr;
    }
    Packet packet = read_packet(input->audio, (SInt64)input->next, input->buffer, input->capacity);
    if (!usable(packet, input->capacity)) {
        *packets = 0;
        return kAudioConverterErr_InvalidInputSize;
    }
    input->next++;
    input->description = packet.description;
    input->description.mStartOffset = 0;
    *packets = 1;
    data->mNumberBuffers = 1;
    data->mBuffers[0].mNumberChannels = input->channels;
    data->mBuffers[0].mDataByteSize = packet.description.mDataByteSize;
    data->mBuffers[0].mData = input->buffer + packet.description.mStartOffset;
    if (description) *description = &input->description;
    return noErr;
}

typedef struct {
    UInt64 frames;
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
} DecodeResult;

static bool decode_stream(AudioConverterRef converter, ConverterInput *input,
                          FILE *output, DecodeResult *result) {
    enum { chunk = 1024, max_frames = 1 << 20 };
    int16_t pcm[chunk * 2];
    UInt32 bytes_per_frame = input->channels * sizeof(int16_t);
    CC_SHA256_CTX hash;
    CC_SHA256_Init(&hash);
    input->next = 0;
    result->frames = 0;
    for (UInt32 call = 0; call < MAX_PACKETS + max_frames / chunk; call++) {
        UInt32 frames = chunk;
        AudioBufferList list = {1, {{input->channels, chunk * bytes_per_frame, pcm}}};
        OSStatus status = AudioConverterFillComplexBuffer(converter, converter_packet, input,
                                                           &frames, &list, NULL);
        if (status != noErr) {
            printf("decoder_fill_status=%d packets=%llu frames=%llu\n", (int)status,
                   (unsigned long long)input->next, (unsigned long long)result->frames);
            return false;
        }
        if (frames > chunk || list.mBuffers[0].mDataByteSize != frames * bytes_per_frame ||
            result->frames + frames > max_frames) return false;
        if (frames == 0) {
            CC_SHA256_Final(result->digest, &hash);
            return input->next == input->count && result->frames != 0;
        }
        UInt32 bytes = frames * bytes_per_frame;
        CC_SHA256_Update(&hash, pcm, bytes);
        if (output && fwrite(pcm, 1, bytes, output) != bytes) return false;
        result->frames += frames;
    }
    return false;
}

static bool decode_packets(AudioStreamBasicDescription format, ConverterInput *input,
                           const uint8_t *cookie, UInt32 cookie_size, const char *destination) {
    // AudioFile reports 'vorb'; this SDK has no named public Vorbis constant.
    if (format.mFormatID != 0x766f7262 || !cookie || !cookie_size ||
        format.mChannelsPerFrame < 1 || format.mChannelsPerFrame > 2) return false;
    UInt32 frame_bytes = format.mChannelsPerFrame * sizeof(int16_t);
    AudioStreamBasicDescription pcm = {
        .mSampleRate = format.mSampleRate, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        .mBytesPerPacket = frame_bytes, .mFramesPerPacket = 1, .mBytesPerFrame = frame_bytes,
        .mChannelsPerFrame = format.mChannelsPerFrame, .mBitsPerChannel = 16,
    };
    AudioConverterRef converter = NULL;
    FILE *output = NULL;
    bool ok = false;
    OSStatus status = AudioConverterNew(&format, &pcm, &converter);
    printf("decoder_create_status=%d\n", (int)status);
    if (status != noErr || !converter) goto done;
    status = AudioConverterSetProperty(converter, kAudioConverterDecompressionMagicCookie,
                                       cookie_size, cookie);
    printf("decoder_cookie_status=%d\n", (int)status);
    if (status != noErr) goto done;
    AudioConverterPrimeInfo prime = {0};
    UInt32 size = sizeof(prime);
    status = AudioConverterGetProperty(converter, kAudioConverterPrimeInfo, &size, &prime);
    printf("decoder_prime_status=%d leading=%u trailing=%u\n", (int)status,
           (unsigned)prime.leadingFrames, (unsigned)prime.trailingFrames);
    int fd = open(destination, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC | O_NOFOLLOW, 0600);
    if (fd < 0) goto done;
    output = fdopen(fd, "wb");
    if (!output) { close(fd); goto done; }
    DecodeResult first, second;
    if (!decode_stream(converter, input, output, &first)) goto done;
    printf("decoder_frames=%llu packets=%llu sha256=", (unsigned long long)first.frames,
           (unsigned long long)input->next);
    print_hex(first.digest, sizeof(first.digest));
    putchar('\n');
    status = AudioConverterReset(converter);
    printf("decoder_reset_status=%d\n", (int)status);
    if (status != noErr || !decode_stream(converter, input, NULL, &second)) goto done;
    printf("decoder_reset_frames=%llu packets=%llu sha256=", (unsigned long long)second.frames,
           (unsigned long long)input->next);
    print_hex(second.digest, sizeof(second.digest));
    putchar('\n');
    ok = first.frames == second.frames && !memcmp(first.digest, second.digest, sizeof(first.digest));
done:
    if (output && fclose(output)) ok = false;
    if (converter) {
        status = AudioConverterDispose(converter);
        printf("decoder_dispose_status=%d\n", (int)status);
        if (status != noErr) ok = false;
    }
    return ok;
}

int main(int argc, char **argv) {
    int result = 1;
    AudioFileID audio = NULL;
    uint8_t *buffer = NULL;
    uint8_t *cookie = NULL;
    UInt32 cookie_size = 0;
    int64_t hint = 0;
    BoundedFile source = {.fd = -1};
    if ((argc != 5 && argc != 6) || !parse_nonnegative(argv[2], &source.origin) ||
        !parse_nonnegative(argv[3], &source.length) ||
        !parse_nonnegative(argv[4], &hint) || hint > UINT32_MAX) {
        fprintf(stderr, "invalid arguments\n");
        return result;
    }
    source.fd = open(argv[1], O_RDONLY | O_CLOEXEC | O_NOFOLLOW);
    if (source.fd < 0) { perror("open"); return result; }
    struct stat metadata;
    if (fstat(source.fd, &metadata) || !S_ISREG(metadata.st_mode) ||
        source.origin > metadata.st_size || source.length > metadata.st_size - source.origin ||
        source.length == 0 || source.length > MAX_INPUT_BYTES) {
        fprintf(stderr, "invalid admitted interval\n");
        goto cleanup;
    }

    OSStatus status = AudioFileOpenWithCallbacks(&source, bounded_read, NULL,
        bounded_size, NULL, (AudioFileTypeID)hint, &audio);
    printf("open_status=%d origin=%lld length=%lld hint=%lld\n", (int)status,
           (long long)source.origin, (long long)source.length, (long long)hint);
    if (status != noErr || !audio) goto cleanup;
    AudioFileTypeID type = 0;
    UInt32 size = sizeof(type);
    status = AudioFileGetProperty(audio, kAudioFilePropertyFileFormat, &size, &type);
    char type_name[5]; fourcc(type, type_name);
    printf("file_format_status=%d type=%s type_id=%u\n", (int)status, type_name, (unsigned)type);
    AudioStreamBasicDescription format = {0};
    size = sizeof(format);
    status = AudioFileGetProperty(audio, kAudioFilePropertyDataFormat, &size, &format);
    char format_name[5]; fourcc(format.mFormatID, format_name);
    printf("data_format_status=%d format=%s rate=%.0f channels=%u frames_per_packet=%u bytes_per_packet=%u\n",
           (int)status, format_name, format.mSampleRate, (unsigned)format.mChannelsPerFrame,
           (unsigned)format.mFramesPerPacket, (unsigned)format.mBytesPerPacket);
    if (status != noErr || !format.mSampleRate || !format.mChannelsPerFrame) goto cleanup;

    size = 0;
    status = AudioFileGetPropertyInfo(audio, kAudioFilePropertyMagicCookieData, &size, NULL);
    printf("cookie_info_status=%d size=%u\n", (int)status, (unsigned)size);
    if (status == noErr && size && size <= MAX_INPUT_BYTES) {
        UInt32 cookie_capacity = size;
        cookie = malloc(cookie_capacity);
        if (!cookie) goto cleanup;
        status = AudioFileGetProperty(audio, kAudioFilePropertyMagicCookieData, &size, cookie);
        printf("cookie_status=%d size=%u hex=", (int)status, (unsigned)size);
        if (status == noErr && size <= cookie_capacity) print_hex(cookie, size);
        putchar('\n');
        if (size > cookie_capacity) goto cleanup;
        if (status == noErr) cookie_size = size;
    }
    UInt64 count = 0;
    size = sizeof(count);
    status = AudioFileGetProperty(audio, kAudioFilePropertyAudioDataPacketCount, &size, &count);
    printf("packet_count_status=%d count=%llu\n", (int)status, (unsigned long long)count);
    if (status != noErr || count == 0 || count > MAX_PACKETS) goto cleanup;
    AudioFilePacketTableInfo table = {0};
    size = sizeof(table);
    status = AudioFileGetProperty(audio, kAudioFilePropertyPacketTableInfo, &size, &table);
    printf("packet_table_status=%d valid=%lld priming=%d remainder=%d\n", (int)status,
           (long long)table.mNumberValidFrames, (int)table.mPrimingFrames, (int)table.mRemainderFrames);
    AudioFramePacketTranslation middle = {.mFrame = table.mNumberValidFrames / 2};
    size = sizeof(middle);
    status = AudioFileGetProperty(audio, kAudioFilePropertyFrameToPacket, &size, &middle);
    printf("frame_to_packet_status=%d frame=%lld packet=%lld in_packet=%u\n", (int)status,
           (long long)middle.mFrame, (long long)middle.mPacket, (unsigned)middle.mFrameOffsetInPacket);
    UInt32 capacity = (UInt32)source.length;
    buffer = malloc(capacity);
    if (!buffer) goto cleanup;
    Packet first = {0}, last = {0};
    for (UInt64 index = 0; index < count; index++) {
        Packet packet = read_packet(audio, (SInt64)index, buffer, capacity);
        print_packet(audio, (SInt64)index, packet, "packet");
        if (!usable(packet, capacity)) goto cleanup;
        if (index == 0) first = packet;
        last = packet;
    }
    Packet tail = read_packet(audio, (SInt64)count - 1, buffer, capacity);
    print_packet(audio, (SInt64)count - 1, tail, "seek_last");
    Packet head = read_packet(audio, 0, buffer, capacity);
    print_packet(audio, 0, head, "seek_first");
    if (!usable(tail, capacity) || !usable(head, capacity) ||
        memcmp(tail.digest, last.digest, sizeof(last.digest)) ||
        memcmp(head.digest, first.digest, sizeof(first.digest))) goto cleanup;
    Packet end = read_packet(audio, (SInt64)count, buffer, capacity);
    printf("eof_status=%d packets=%u bytes=%u\n", (int)end.status,
           (unsigned)end.packets, (unsigned)end.bytes);
    if (end.packets != 0) goto cleanup;
    if (argc == 6) {
        ConverterInput input = {.audio = audio, .buffer = buffer, .capacity = capacity,
            .channels = format.mChannelsPerFrame, .count = count};
        if (!decode_packets(format, &input, cookie, cookie_size, argv[5])) goto cleanup;
    }
    result = 0;
cleanup:
    if (audio) {
        OSStatus close_status = AudioFileClose(audio);
        printf("audio_close_status=%d\n", (int)close_status);
        if (close_status != noErr) result = 1;
    }
    free(cookie);
    free(buffer);
    printf("bounded_calls=%" PRIu64 " bytes=%" PRIu64 " max_end=%" PRIu64
           " clamped=%" PRIu64 " invalid=%" PRIu64 "\n",
           source.calls, source.bytes, source.max_end, source.clamped, source.invalid);
    int close_result = close(source.fd);
    printf("fd_close_status=%d\n", close_result);
    if (close_result || source.max_end > (uint64_t)source.length || source.invalid) result = 1;
    return result;
}
