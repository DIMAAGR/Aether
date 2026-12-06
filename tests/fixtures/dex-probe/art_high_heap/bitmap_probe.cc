// Prova da origem dos bitmaps do LOS na arena real de heap alto.
// Usa SpaceBitmap, MemMap e o codec do ART pinado com os patches da série.
#include <cstdint>
#include <cstdio>
#include <sys/mman.h>

#include "base/aether_heap_arena.h"
#include "base/mem_map.h"
#include "gc/accounting/space_bitmap-inl.h"

namespace {

using art::gc::accounting::LargeObjectBitmap;
using art::mirror::Object;

constexpr uintptr_t kSpan = art::kAetherHeapSpan;
constexpr size_t kPage = art::kAetherHeapPageSize;
constexpr size_t kBitmapBytes = 128 * 1024;
constexpr size_t kBitmapWords = kBitmapBytes / sizeof(uintptr_t);
// Primeira página útil, início do sweep observado no ART e última página útil.
constexpr uintptr_t kOffsets[] = {kPage, 0x24004000, kSpan - 2 * kPage};
// Intervalo de LOS varrido pelo ART em SweepWalk, relativo à arena.
constexpr uintptr_t kSweepBegin = 0x24004000;
constexpr uintptr_t kSweepEnd = 0x34004000;

// Mesma expressão do CHECK_LT de SpaceBitmap::SweepWalk.
bool SweepEndFits(const LargeObjectBitmap& bitmap, uintptr_t sweep_end) {
  return LargeObjectBitmap::OffsetToIndex(sweep_end - bitmap.HeapBegin() - 1) <
         bitmap.Size() / sizeof(intptr_t);
}

Object* At(uintptr_t base, uintptr_t offset) {
  return reinterpret_cast<Object*>(base + offset);
}

// Geometria e codec, com as funções estáticas do ART.
int CheckGeometry(uintptr_t base) {
  if (base < kSpan || base % kSpan != 0 || art::DecodeAetherHeapReference(0) != 0) {
    return 2;
  }
  for (uintptr_t offset : kOffsets) {
    const uintptr_t native = base + offset;
    const uint32_t reference = art::EncodeAetherHeapReference(native);
    const uintptr_t decoded = art::DecodeAetherHeapReference(reference);
    const size_t index = LargeObjectBitmap::OffsetToIndex(decoded - base);
    if (reference != offset || decoded != native || index >= kBitmapWords ||
        LargeObjectBitmap::OffsetToIndex(decoded) < kBitmapWords ||
        LargeObjectBitmap::OffsetToIndex(kSpan) != kBitmapWords ||
        (LargeObjectBitmap::IndexToOffset<uintptr_t>(index) +
         LargeObjectBitmap::OffsetBitIndex(offset) * art::kMinPageSize) != offset) {
      return 3;
    }
  }
  return 0;
}

// Consumidores do GC: HasAddress e Set de HeapBitmap e MarkAllocStack, Test,
// AtomicTestAndSet, Clear, Walk, VisitMarkedRange, CopyFrom e o limite de SweepWalk.
int CheckConsumers(uintptr_t base) {
  auto* begin = reinterpret_cast<uint8_t*>(base);
  LargeObjectBitmap live = LargeObjectBitmap::Create("large live objects", begin, kSpan);
  LargeObjectBitmap mark = LargeObjectBitmap::Create("large marked objects", begin, kSpan);
  // Geometria herdada, usada só em consultas sem escrita.
  LargeObjectBitmap low = LargeObjectBitmap::Create("low origin", nullptr, UINT32_MAX);
  if (!live.IsValid() || !mark.IsValid() || !low.IsValid() || live.Size() != kBitmapBytes ||
      low.Size() != kBitmapBytes || live.HeapBegin() != base || live.HeapLimit() != base + kSpan) {
    return 10;
  }
  // Os limites continuam valendo fora da arena.
  if (live.HasAddress(begin - kPage) || live.HasAddress(begin + kSpan) ||
      !SweepEndFits(live, base + kSweepEnd) || SweepEndFits(low, base + kSweepEnd)) {
    return 11;
  }
  for (uintptr_t offset : kOffsets) {
    Object* object = At(base, offset);
    if (!live.HasAddress(object) || low.HasAddress(object) || live.Set(object) ||
        !live.Test(object) || !live.AtomicTestAndSet(object) || mark.Test(object)) {
      return 12;
    }
  }
  size_t walked = 0;
  bool ordered = true;
  live.Walk([&](Object* object) {
    ordered = ordered && walked < 3 && object == At(base, kOffsets[walked]);
    ++walked;
  });
  if (!ordered || walked != 3) {
    return 13;
  }
  // Marca só o objeto do sweep. Os outros dois seriam lixo para SweepWalk.
  if (mark.Set(At(base, kSweepBegin))) {
    return 14;
  }
  size_t garbage = 0;
  live.VisitMarkedRange(base, base + kSpan, [&](Object* object) {
    garbage += mark.Test(object) ? 0 : 1;
  });
  mark.CopyFrom(&live);
  for (uintptr_t offset : kOffsets) {
    if (!mark.Test(At(base, offset)) || !live.Clear(At(base, offset)) ||
        live.Test(At(base, offset))) {
      return 15;
    }
  }
  size_t remaining = 0;
  live.VisitMarkedRange(base, base + kSpan, [&](Object*) { ++remaining; });
  return garbage == 2 && remaining == 0 ? 0 : 16;
}

}  // namespace

int main() {
  if (LargeObjectBitmap::ComputeBitmapSize(kSpan) != kBitmapBytes ||
      LargeObjectBitmap::ComputeBitmapSize(UINT32_MAX) != kBitmapBytes) {
    return 1;
  }
  // MemMap::Init reserva a arena e MemMap::Shutdown a libera, como no runtime.
  art::MemMap::Init();
  const uintptr_t base = art::gAetherHeapBase;
  if (base == 0) {
    return 1;
  }
  void* pages[std::size(kOffsets)] = {};
  for (size_t i = 0; i < std::size(kOffsets); ++i) {
    void* wanted = reinterpret_cast<void*>(base + kOffsets[i]);
    pages[i] = art::MapAetherHeap(wanted, kPage, PROT_READ | PROT_WRITE,
                                  MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (pages[i] != wanted) {
      return 4;
    }
  }
  int status = CheckGeometry(base);
  if (status == 0) {
    status = CheckConsumers(base);
  }
  for (void* page : pages) {
    if (art::ReclaimAetherHeap(page, kPage) != 0) {
      return 5;
    }
  }
  if (status != 0) {
    return status;
  }
  art::MemMap::Shutdown();
  if (art::gAetherHeapBase != 0) {
    return 6;
  }
  puts("ART LOS bitmap: base alta, offsets reversíveis e 16384 palavras");
  puts("ART LOS consumers: Set, Test, Walk, CopyFrom, Clear e limite de SweepWalk");
}
